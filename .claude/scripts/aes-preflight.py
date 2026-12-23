#!/usr/bin/env python3
"""Run the project's AES checks on an isolated snapshot of a proposed push."""
import argparse
from contextlib import contextmanager
import re
import time
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid


def git(*args, cwd=None):
    env = os.environ.copy()
    if cwd:
        for key in git('rev-parse', '--local-env-vars').splitlines():
            env.pop(key, None)
    return subprocess.check_output(['git', *args], cwd=cwd, env=env, text=True).strip()


def setting(name, default=''):
    result = subprocess.run(['git', 'config', '--local', '--get', 'aes.' + name],
                            capture_output=True, text=True)
    if result.returncode not in (0, 1):
        raise RuntimeError(result.stderr)
    return result.stdout.strip() or default


def workflow(path, job):
    import yaml
    # Keep the project's conditions, env, stack action and run blocks together.
    data = yaml.safe_load(path.read_text())
    if 'ocr' in data['jobs']:
        raise RuntimeError('Legacy OCR job in aes.yml. Merge the updated AES workflow before pushing.')
    checks = data['jobs']['checks']
    if checks.get('runs-on') != 'ubuntu-latest':
        raise RuntimeError('Expected the AES ubuntu-latest checks job')
    steps = []
    for step in checks['steps']:
        if ('GH_TOKEN' in step.get('env', {}) or step.get('uses', '').startswith('actions/upload-artifact@')
                or step.get('name', '').startswith('Verifier PASS approved')):
            print('GitHub only:', step.get('name'), file=sys.stderr)
            if step.get('id') == 'approvals':
                steps.append({'id': 'approvals', 'name': 'Local guard assumes no approvals',
                              'run': 'for key in deps markers budget; do echo "$key=0" >> "$GITHUB_OUTPUT"; done'})
            continue
        if step.get('run', '').startswith('bash "$AES_CI/aes-guard.sh"'):
            step['run'] = step['run'].replace('aes-guard.sh"', 'aes-guard.sh" --preflight', 1)
        steps.append(step)
    checks['steps'] = steps
    # Keep compiler outputs and package stores outside the checked-out tree.
    checks.setdefault('env', {}).update({
        'PIPX_BIN_DIR': '/usr/local/bin',
        'CARGO_TARGET_DIR': '/aes-cache/target', 'CARGO_HOME': '/aes-cache/cargo',
        'npm_config_cache': '/aes-cache/npm', 'PIP_CACHE_DIR': '/aes-cache/pip',
        'GOCACHE': '/aes-cache/go-build', 'GOMODCACHE': '/aes-cache/go-mod',
        'NUGET_PACKAGES': '/aes-cache/nuget', 'CCACHE_DIR': '/aes-cache/ccache',
        'GRADLE_USER_HOME': '/aes-cache/gradle', 'PLAYWRIGHT_BROWSERS_PATH': '/aes-cache/playwright',
    })
    # PyYAML 1.1 parses the unquoted key "on" as True.
    return {'name': job, 'on': ['push', 'pull_request'], 'env': data.get('env', {}),
            'jobs': {job: checks}}


def restore_times(sandbox, manifest):
    # A clean checkout otherwise makes every local workspace crate look newer than its build.
    # Track only the last snapshot so reverting a change also invalidates its cached output.
    try:
        previous = json.loads(manifest.read_text()) if manifest.exists() else {}
        if not isinstance(previous, dict):
            raise ValueError('expected a path map')
    except ValueError as error:
        print(f'Ignoring invalid timestamp cache: {error}', file=sys.stderr)
        previous = {}
    current = {}
    entries = git('ls-files', '--stage', '-z', cwd=sandbox)
    for entry in entries.split('\0'):
        if not entry:
            continue
        identity, name = entry.split('\t', 1)
        path = sandbox / name
        if not identity.startswith('100') or path.is_symlink():
            continue
        stamp = path.stat().st_mtime_ns
        old = previous.get(name)
        if (isinstance(old, list) and len(old) == 2 and old[0] == identity
                and type(old[1]) is int and 0 < old[1] <= stamp):
            stamp = old[1]
            os.utime(path, ns=(stamp, stamp))
        current[name] = [identity, stamp]
    temporary = manifest.with_suffix('.tmp')
    temporary.write_text(json.dumps(current))
    temporary.replace(manifest)


def snapshot(sandbox, branch, sha, target, push):
    root = git('rev-parse', '--show-toplevel')
    git('init', '-q', str(sandbox), cwd=sandbox.parent)

    def local(*args):
        return git(*args, cwd=sandbox)

    # Fetch just the proposed commit and protected refs. Never copy local config,
    # dirty files, hooks, credentials or the original .git directory.
    refs = [sha]
    for name in ('dev', 'main'):
        remote = 'refs/remotes/origin/' + name
        if git('for-each-ref', '--format=%(objectname)', remote):
            refs.append(remote + ':' + remote)
    # Git exports repository-specific variables in hooks. Do not point sandbox commands at the caller.
    local('fetch', '-q', '--no-tags', root, *refs)
    local('remote', 'add', 'origin', 'https://github.com/aes/preflight.git')
    local('checkout', '-q', '--detach', sha)
    payload = {'ref': 'refs/heads/' + branch, 'after': sha}
    if not push:
        base = local('rev-parse', '--verify', 'origin/' + target)
        local('checkout', '-q', '--detach', base)
        try:
            local('-c', 'user.name=AES', '-c', 'user.email=local@example.org',
                  '-c', 'commit.gpgSign=false', 'merge', '-q', '--no-ff', '--no-edit', sha)
        except subprocess.CalledProcessError as error:
            raise RuntimeError(f'Cannot merge {branch} into {target}: {error.output.strip()}. '
                               f'Run aes-sync.sh {branch} {target} --prepare before retrying.') from error
        payload = {'number': 1, 'pull_request': {'number': 1,
                   'head': {'ref': branch, 'sha': sha}, 'base': {'ref': target, 'sha': base}}}
    return payload


@contextmanager
def local_network(job, sandbox):
    """A declared database shares loopback with the runner, never the host."""
    path = sandbox / 'ci/preflight-postgres.json'
    db = job + '-pg'
    config = json.loads(path.read_text()) if path.exists() else None
    if config is not None:
        port = config['port']
        if type(port) is not int or not 1024 <= port <= 65535:
            raise RuntimeError('Invalid PostgreSQL port')
        if not re.fullmatch(r'[a-z_][a-z0-9_]{0,62}', config['user']):
            raise RuntimeError('Invalid PostgreSQL user')
        if not re.fullmatch(r'(?:public[.]ecr[.]aws/docker/library/)?postgres:[a-z0-9.-]+', config['image']):
            raise RuntimeError('Expected an official PostgreSQL image')
    docker = subprocess.run
    docker(['docker', 'network', 'create', job], check=True, stdout=subprocess.DEVNULL)
    try:
        if config is None:
            yield job
            return
        docker(['docker', 'run', '-d', '--name', db, '--network', job,
                '-e', 'POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256',
                '-e', 'POSTGRES_USER=' + config['user'], '-e', 'POSTGRES_PASSWORD=' + config['password'],
                config['image'], '-p', str(port), '-c', 'listen_addresses=127.0.0.1'],
               stdout=subprocess.DEVNULL, check=True)
        deadline = time.monotonic() + 45
        while docker(['docker', 'exec', db, 'pg_isready', '-h', '127.0.0.1', '-p', str(port),
                      '-U', config['user']], stdout=subprocess.DEVNULL, timeout=5).returncode:
            if time.monotonic() >= deadline:
                raise RuntimeError('PostgreSQL readiness timed out')
            time.sleep(0.25)
        yield 'container:' + db
    finally:
        if config is not None:
            docker(['docker', 'rm', '-fv', db], stdout=subprocess.DEVNULL)
        docker(['docker', 'network', 'rm', job], stdout=subprocess.DEVNULL)


@contextmanager
def verification_docker(job, sandbox, cmd):
    """A disposable rootless engine for Docker-based verification commands."""
    needs_engine = any(not f.is_symlink() and f.is_file() and
                       re.search(rb'\bdocker\s+(build|buildx|run|compose|inspect|image)\b', f.read_bytes())
                       for f in (sandbox / 'specs').glob('*/*.verify'))
    if not needs_engine:
        yield
        return
    name = job + '-engine'
    volume = job + '-socket'
    image = 'public.ecr.aws/docker/library/docker@sha256:7c3e797187e43738220462658f4586572cbd3bf009f728b21e34d9c5c06ce431'
    subprocess.run(['docker', 'volume', 'create', volume], check=True, stdout=subprocess.DEVNULL)
    try:
        # Only the pinned rootless sidecar gets these namespace permissions.
        # Its API listens exclusively on a per-job Unix socket.
        subprocess.run(['docker', 'run', '-d', '--name', name, '--network', job,
                        '--device', '/dev/net/tun', '--security-opt', 'seccomp=unconfined',
                        '--security-opt', 'apparmor=unconfined', '--security-opt', 'systempaths=unconfined',
                        '-v', volume + ':/certs/client', image, 'dockerd',
                        '--host=unix:///certs/client/docker.sock', '--storage-driver=vfs', '--iptables=false'],
                       check=True, stdout=subprocess.DEVNULL)
        deadline = time.monotonic() + 45
        while subprocess.run(['docker', 'exec', name, 'docker', '-H', 'unix:///certs/client/docker.sock',
                              'info'], capture_output=True, timeout=5).returncode:
            if time.monotonic() >= deadline:
                subprocess.run(['docker', 'logs', '--tail', '12', name])
                raise RuntimeError('Rootless verification Docker failed to start')
            time.sleep(0.5)
        cmd[cmd.index('--container-options') + 1] += ' --volume=' + volume + ':/aes-engine:ro'
        cmd.extend(['--env', 'DOCKER_HOST=unix:///aes-engine/docker.sock'])
        yield
    finally:
        subprocess.run(['docker', 'rm', '-fv', name], stdout=subprocess.DEVNULL)
        subprocess.run(['docker', 'volume', 'rm', volume], stdout=subprocess.DEVNULL)


@contextmanager
def measure_build(common, volume, branch, sha, event, peers):
    # Volume availability is observable. Actual compiler cache hits are tool-specific.
    existing = subprocess.run(['docker', 'volume', 'inspect', volume],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0
    started = time.monotonic()
    ok = False
    try:
        yield
        ok = True
    finally:
        row = dict(branch=branch, sha=sha, event=event, existing=existing, ok=ok, peers=peers,
                   ms=round((time.monotonic() - started) * 1000))
        try:
            folder = Path(common) / 'aes-build-metrics'
            folder.mkdir(exist_ok=True)
            with (folder / (volume + '.jsonl')).open('a') as log:
                log.write(json.dumps(row) + '\n')
        except OSError as error:
            print('Cannot save build metrics:', error, file=sys.stderr)


def integrate(sandbox, peers, spec):
    # Only locally committed snapshots enter this second sandbox. Keep the
    # original workflow and scope checks separate from combined stack tests.
    root = git('rev-parse', '--show-toplevel')
    for peer in peers:
        git('fetch', '-q', '--no-tags', root, peer, cwd=sandbox)
        try:
            git('-c', 'user.name=AES', '-c', 'user.email=local@example.org',
                '-c', 'commit.gpgSign=false', 'merge', '-q', '--no-ff', '--no-edit', peer, cwd=sandbox)
        except subprocess.CalledProcessError as error:
            raise RuntimeError(f'Combined merge conflict at {peer}. Sync the affected tasks.') from error
    job = next(iter(spec['jobs'].values()))
    steps = [step for step in job['steps'] if step.get('id') == 'stack'
             or step.get('uses', '').startswith('actions/checkout@')
             or step.get('run', '').strip() == 'bash ci/stack.sh validate']
    if not any(step.get('run', '').strip() == 'bash ci/stack.sh validate' for step in steps):
        raise RuntimeError('Combined integration needs the AES stack validation step')
    job['steps'] = steps


def run(branch, sha, target, image, plan, peers=()):
    import yaml
    push = branch in ('dev', 'main') and not target
    target = target or (branch if push else 'dev')
    if target not in ('dev', 'main'):
        raise RuntimeError('Expected target dev or main')
    event = 'push' if push else 'pull_request'
    job = 'aes' + uuid.uuid4().hex[:16]
    with tempfile.TemporaryDirectory(prefix='aes-preflight-') as tmp:
        sandbox = Path(tmp) / 'repo'
        payload = snapshot(sandbox, branch, sha, target, push)
        print(f'{event}: {branch}@{sha[:10]} → {target} ({job})', file=sys.stderr, flush=True)
        spec = workflow(sandbox / '.github/workflows/aes.yml', job)
        if peers:
            print('Combined stack validation:', *peers, flush=True)
            integrate(sandbox, peers, spec)
        flow = Path(tmp) / 'local.yml'
        flow.write_text(yaml.safe_dump(spec, sort_keys=False))
        event_file = Path(tmp) / 'event.json'
        event_file.write_text(json.dumps(payload))
        if plan:
            print(flow.read_text())
            return
        common = git('rev-parse', '--path-format=absolute', '--git-common-dir')
        identity = [common, branch, target, image, git('ls-tree', 'HEAD', '--',
                    '.github/actions/aes-stack', 'ci/stack.sh', 'rust-toolchain.toml', 'rust-toolchain', cwd=sandbox)]
        volume = 'aes-build-' + hashlib.sha256(json.dumps(identity).encode()).hexdigest()[:32]
        print('Build cache:', volume, flush=True)
        empty = Path(tmp) / 'empty'
        empty.touch()
        cmd = ['act', event, '-C', str(sandbox), '-W', str(flow), '-e', str(event_file),
               '-j', job, '-P', 'ubuntu-latest=' + image, '--pull=false', '--rm',
               '--container-options', '--volume=' + volume + ':/aes-cache',
               '--network', job, '--container-daemon-socket', '-', '--no-cache-server',
               '--action-cache-path', str(Path(tmp) / 'actions'), '--use-gitignore=false']
        for option in ('secret', 'env', 'input', 'var'):
            cmd.extend(['--' + option + '-file', str(empty)])
        for key in ('AES_SAST', 'AES_SAST_CONFIG', 'AES_UI_DETECT', 'AES_REVIEW_LIMIT',
                    'AES_INLINE_TESTS_RE', 'AES_MINOR_LIMIT', 'AES_RED_EXPECT_TIMEOUT'):
            value = setting('preflight.' + key.replace('_', '-'))
            if value:
                cmd.extend(['--var', key + '=' + value])
        env = {k: v for k, v in os.environ.items() if k in
               ('PATH', 'DOCKER_HOST', 'XDG_RUNTIME_DIR', 'TMPDIR', 'LANG')}
        env['HOME'] = tmp
        lock = open(Path(common) / (volume + '.lock'), 'a+b')
        if os.name == 'nt':
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        restore_times(sandbox, Path(common) / (volume + '.json'))
        with lock, measure_build(common, volume, branch, sha, event, peers), local_network(job, sandbox) as network:
            if network != job:
                cmd[cmd.index('--container-options') + 1] += ' --network=' + network
            with verification_docker(job, sandbox, cmd):
                subprocess.run(cmd, cwd=tmp, env=env, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--install', action='store_true')
    parser.add_argument('--check-hook', action='store_true')
    parser.add_argument('--hook', metavar='REMOTE')
    parser.add_argument('--target', choices=['dev', 'main'])
    parser.add_argument('--plan', action='store_true')
    args = parser.parse_args()
    if args.install or args.check_hook:
        hook = Path(git('rev-parse', '--path-format=absolute', '--git-path', 'hooks/pre-push'))
        if subprocess.run(['git', 'config', '--get', 'core.hooksPath'], stdout=subprocess.DEVNULL).returncode == 0:
            raise RuntimeError('Custom hooksPath: integrate --hook "$1" into the existing hook instead')
        body = """#!/bin/sh
# AES local CI
exec python3 "$(git rev-parse --show-toplevel)/.claude/scripts/aes-preflight.py" --hook "$1"
"""
        if hook.is_symlink() or (hook.exists() and hook.read_text() != body):
            raise RuntimeError('Existing pre-push hook preserved. Chain AES manually with a copy of stdin.')
        if args.check_hook:
            if Path('.github/workflows/aes.yml').exists() and '  ocr:' in Path('.github/workflows/aes.yml').read_text().splitlines():
                raise RuntimeError('Legacy remote OCR job detected. Reconcile aes.yml with the current seed.')
            if not os.access(hook, os.X_OK):
                raise RuntimeError('Missing AES pre-push hook. Run aes-machine.sh setup.')
            return
        hook.parent.mkdir(parents=True, exist_ok=True)
        with hook.open('w', newline='\n') as stream:
            stream.write(body)
        hook.chmod(0o755)
        # Git opens SSH before pre-push starts. Preserve custom transports.
        if (not os.getenv('GIT_SSH') and not os.getenv('GIT_SSH_COMMAND')
                and subprocess.run(['git', 'config', '--get', 'core.sshCommand'],
                                   stdout=subprocess.DEVNULL).returncode == 1
                and subprocess.run(['git', 'config', '--get', 'ssh.variant'],
                                   stdout=subprocess.DEVNULL).returncode == 1
                and git('remote') and 'origin' in git('remote').splitlines()
                and re.match(r'^(ssh://|git@)', git('remote', 'get-url', '--push', 'origin'))):
            git('config', '--local', 'core.sshCommand', 'ssh -o ServerAliveInterval=30')
        print('Enabled AES pre-push checks for this clone and its worktrees')
        return
    if args.hook:
        if args.hook != 'origin':
            return
        pending = []
        for line in sys.stdin:
            source, sha, dest, _ = line.split()
            if source != '(delete)' and dest.startswith('refs/heads/'):
                pending.append((dest[len('refs/heads/'):], sha))
    else:
        pending = [(git('symbolic-ref', '--short', 'HEAD'), git('rev-parse', 'HEAD'))]
    image = setting('preflightImage', 'catthehacker/ubuntu:act-latest')
    remote_heads = None
    if pending and args.hook and not args.plan:
        remote = git('ls-remote', '--heads', 'origin', 'dev', 'main')
        refs = [line.split()[1] for line in remote.splitlines()]
        remote_heads = {ref.split('/')[-1] for ref in refs}
        if refs:
            git('fetch', '-q', '--no-tags', '--no-write-fetch-head', 'origin',
                *['+' + ref + ':refs/remotes/origin/' + ref.split('/')[-1] for ref in refs])
    for branch, sha in pending:
        target = args.target or setting('preflightTarget.' + branch + '.base')
        if not target and branch not in ('dev', 'main'):
            recorded = git('for-each-ref', '--format=%(refname:short)', 'refs/remotes/origin/main')
            if recorded and branch.startswith(('task/BUG-', 'qa/BUG-', 'spec/BUG-')):
                item = branch.split('/')[1].removesuffix('-close')
                if not git('ls-tree', 'origin/dev', '--', 'specs/' + item) and git('ls-tree', 'origin/main', '--', 'specs/' + item):
                    target = 'main'
        if remote_heads is not None and (target or branch not in ('dev', 'main')):
            if (target or 'dev') not in remote_heads:
                raise RuntimeError(f"Missing remote base origin/{target or 'dev'} for {branch}")
        peers = []
        if branch.startswith('task/') and not args.plan:
            preview = subprocess.run([sys.executable, str(Path(__file__).with_name('aes-parallel.py')),
                                      branch, sha, 'origin/' + (target or 'dev'), '--push'], stdout=subprocess.PIPE, text=True)
            if preview.returncode == 75:
                sys.exit('AES WAIT: integrate the earlier conflicting task, then sync and retry this task only.')
            preview.check_returncode()
            rows = json.loads(preview.stdout or '[]')
            peers = sorted({r['sha'] for r in rows if r['live'] and r['status'] == 'compatible'})
        run(branch, sha, target, image, args.plan)
        if peers:
            run(branch, sha, target, image, False, peers)


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, KeyError, subprocess.CalledProcessError, ImportError) as error:
        sys.exit('AES preflight failed: ' + str(error))

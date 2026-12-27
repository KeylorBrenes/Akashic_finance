#!/usr/bin/env python3
"""Check a proposed push on a disposable snapshot, already merged into its target.

quick (the default): what CI refuses in its first seconds. The merge itself, the route, the stack's declarations,
the surface and the budget, byte order marks and the stack's quick checks. No container. CI builds and tests.
full: the whole `checks` job of aes.yml in containers (act), for a repository whose CI minutes cost money.
AES_PREFLIGHT in .claude/aes.env chooses for the project; git config aes.preflightMode, for one machine.
"""
import argparse
from contextlib import contextmanager
import re
import time
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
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


def mode():
    value = setting('preflightMode')
    if not value:
        file = Path(git('rev-parse', '--show-toplevel'), '.claude/aes.env')
        found = re.search(r'^AES_PREFLIGHT="?([^"\s#]*)', file.read_text(encoding='utf-8'), re.M) if file.exists() else None
        value = found and found[1] or 'quick'
    if value not in ('quick', 'full'):
        raise RuntimeError(f'Unknown pre-push mode "{value}": quick or full (AES_PREFLIGHT, aes.preflightMode)')
    return value


def workflow(path, job):
    import yaml
    # Keep the project's conditions, env, stack action and run blocks together.
    data = yaml.safe_load(path.read_text())
    if 'ocr' in data['jobs']:
        raise RuntimeError('Legacy OCR job in aes.yml. Merge the updated AES workflow before pushing.')
    checks = data['jobs']['checks']
    if checks.get('runs-on') != 'ubuntu-latest':
        raise RuntimeError('Expected the AES ubuntu-latest checks job')
    for key in ('needs', 'if'):   # the job seen is GitHub's: here nothing has run yet (2.26.0)
        checks.pop(key, None)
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


def stacked_on(branch, target):
    """The unmerged task this one starts from (aes-wt.sh open <branch> <task>), or None. Only this local check
    believes it: on GitHub the surface is always compared with the target, so CI waits for that task's merge."""
    base = subprocess.run(['git', 'config', '--get', 'branch.' + branch + '.aesbase'],
                          capture_output=True, text=True).stdout.strip()
    if not base.removeprefix('origin/').startswith('task/'):
        return None
    found = subprocess.run(['git', 'rev-parse', '-q', '--verify', base + '^{commit}'], capture_output=True, text=True)
    if found.returncode or not subprocess.run(['git', 'merge-base', '--is-ancestor', found.stdout.strip(),
                                               'origin/' + target], stderr=subprocess.DEVNULL).returncode:
        return None
    return base, found.stdout.strip()


def snapshot(sandbox, branch, sha, target, push, parent=None):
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
        def merge(name, commit):
            try:
                local('-c', 'user.name=AES', '-c', 'user.email=local@example.org',
                      '-c', 'commit.gpgSign=false', 'merge', '-q', '--no-ff', '--no-edit', commit)
            except subprocess.CalledProcessError as error:
                raise RuntimeError(f'Cannot merge {name} into {target}: {error.output.strip()}. '
                                   f'Run aes-sync.sh {name} {target} --prepare before retrying.') from error

        base = local('rev-parse', '--verify', 'origin/' + target)
        local('checkout', '-q', '--detach', base)
        if parent:
            # The target as it will be when the other task is merged: this one answers only for its own changes.
            local('fetch', '-q', '--no-tags', root, parent[1])
            merge(parent[0], parent[1])
            base = local('rev-parse', 'HEAD')
            local('update-ref', 'refs/remotes/origin/' + target, base)
        merge(branch, sha)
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
def measure_build(volume, branch, sha, event, peers):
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
        record(volume, row)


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


CLOSE_CHECKS = {'aes-lessons.mjs': "the item's lessons are complete (docs/records)",
                'aes-features.mjs': 'the feature cards are true (docs/features)'}


def quick(branch, sha, target, parent):
    push = branch in ('dev', 'main') and not target
    target = target or (branch if push else 'dev')
    started = time.monotonic()
    clean = {k: v for k, v in os.environ.items() if k not in git('rev-parse', '--local-env-vars').splitlines()}
    for key in ('AES_REVIEW_LIMIT', 'AES_INLINE_TESTS_RE', 'AES_MINOR_LIMIT'):
        if setting('preflight.' + key.replace('_', '-')):
            clean[key] = setting('preflight.' + key.replace('_', '-'))
    failures = []

    def check(name, *cmd, cwd, **env):
        result = subprocess.run(cmd, cwd=cwd, env={**clean, **env}, text=True, encoding='utf-8', errors='replace',
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        print('✓' if not result.returncode else '✗', name, flush=True)
        shown = result.stdout.splitlines()
        if not result.returncode:
            shown = [line for line in shown if line.startswith(('PENDING', 'WARN'))]
        else:
            failures.append(name)
        print(*('    ' + line for line in shown[-40:]), sep='\n', end='\n' if shown else '', flush=True)
        return result.stdout

    with tempfile.TemporaryDirectory(prefix='aes-preflight-') as tmp:
        sandbox = Path(tmp) / 'repo'
        print(f'Quick checks: {branch}@{sha[:10]} → {target}. CI builds and tests.', flush=True)
        snapshot(sandbox, branch, sha, target, push, parent)
        if parent:
            print(f'Stacked on {parent[0]}, not merged yet: write "Depends on: #<its PR>" in this PR. '
                  'Its CI turns green after that merge.', flush=True)
        # The scripts of the protected branch, as in CI.
        base = 'HEAD' if push else 'origin/' + target
        origin = 'origin/dev' if (branch, target) == ('dev', 'main') else base
        scripts = Path(tmp) / 'aes'
        scripts.mkdir()
        for name in ('aes-ctx.sh', 'aes-guard.sh', 'aes-bom.sh', 'defect-gate.sh', 'stack-check.sh', 'ecosystems.tsv'):
            for ref in (origin, 'HEAD'):
                if git('ls-tree', ref, '--', 'ci/' + name, cwd=sandbox):
                    (scripts / name).write_text(git('show', ref + ':ci/' + name, cwd=sandbox) + '\n', encoding='utf-8')
                    break
        has = lambda name: (scripts / name).exists()
        bash = lambda name, script, *args, **env: check(name, 'bash', str(scripts / script), *args, cwd=sandbox, **env)
        ctx = {}
        if has('aes-ctx.sh'):
            output = subprocess.run(['bash', str(scripts / 'aes-ctx.sh')], cwd=sandbox, text=True, check=True,
                                    stdout=subprocess.PIPE, env={**clean, 'EVENT': 'push' if push else 'pull_request',
                                    'HEAD_BRANCH': '' if push else branch, 'TARGET': target, 'BASE': base}).stdout
            ctx = dict(line.split('=', 1) for line in output.splitlines() if '=' in line)
        if ctx.get('route_error'):
            raise RuntimeError(ctx['route_error'])
        if has('stack-check.sh') and has('ecosystems.tsv'):
            bash('the stack declares every language and ecosystem', 'stack-check.sh')
        kind, item = ctx.get('kind'), ctx.get('item', '')
        phase = {'qa': 'start', 'task': 'work', 'release': 'release'}.get(kind)
        if phase and has('defect-gate.sh'):
            bash('the stabilization gate', 'defect-gate.sh', phase, '' if kind == 'release' else item,
                 BASE='HEAD' if kind == 'release' else base)
        if not push and has('aes-bom.sh'):
            bash('no byte order marks', 'aes-bom.sh', base)
        if kind == 'task' and ctx.get('scopes') and has('aes-guard.sh'):
            bash('the surface, the budget and the markers (guard)', 'aes-guard.sh', '--preflight',
                 BASE_REF=base, TASK_SCOPE_FILE=ctx['scopes'])
        elif kind == 'qa' and has('aes-guard.sh'):
            bash('the test helpers, ports and waits', 'aes-guard.sh', '--helpers', BASE_REF=base, GITHUB_ACTIONS='true')
        elif kind == 'close' and item and shutil.which('node'):
            for name, what in CLOSE_CHECKS.items():
                path = '.claude/scripts/' + name
                if git('ls-tree', origin, '--', path, cwd=sandbox):
                    (scripts / name).write_text(git('show', origin + ':' + path, cwd=sandbox) + '\n', encoding='utf-8')
                    check(what, 'node', str(scripts / name), 'check', item, cwd=sandbox)
        path = '.claude/scripts/aes-learn.mjs'
        own = [f for f in git('diff', '--name-only', base + '...HEAD', '--', '.claude/skills', cwd=sandbox).splitlines()
               if not f.startswith('.claude/skills/aes-')]  # an update of AES is not stopped by an old skill of the project
        if (own and shutil.which('node')
                and git('ls-tree', origin, '--', path, cwd=sandbox)):
            (scripts / 'aes-learn.mjs').write_text(git('show', origin + ':' + path, cwd=sandbox) + '\n', encoding='utf-8')
            check("the project's own skills were tried and are true", 'node', str(scripts / 'aes-learn.mjs'), 'check', cwd=sandbox)
        path = '.claude/scripts/aes-agree.mjs'
        if (shutil.which('node') and git('ls-tree', 'HEAD', '--', path, cwd=sandbox)
                and git('diff', '--name-only', base + '...HEAD', '--', '.claude', 'CLAUDE.md', 'AGENTS.md', 'opencode.json',
                        'docs/aes', cwd=sandbox)):
            check('the hooks let through what the instructions ask for', 'node', path, cwd=sandbox)
        checkout, why = stack_checkout(sha)
        if checkout:
            check('stack_quick', 'bash', 'ci/aes-each-commit.sh', '--now', cwd=checkout)
        else:
            print('- stack_quick is left to CI:', why, flush=True)
    seconds = time.monotonic() - started
    record('quick', dict(branch=branch, sha=sha, mode='quick', ok=not failures, ms=round(seconds * 1000)))
    if failures:
        raise RuntimeError(f'{branch}: ' + '; '.join(failures) + '. Fix it and push again')
    print(f'Quick checks passed ({seconds:.0f} s).', flush=True)


def stack_checkout(sha):
    """Where the stack's quick checks can run on this very commit with its packages installed, or why not."""
    if not git('ls-tree', sha, '--', 'ci/aes-each-commit.sh'):
        return None, 'this commit has no ci/aes-each-commit.sh'
    why = 'this commit is in no checkout'
    for block in git('worktree', 'list', '--porcelain', '-z').split('\0\0'):
        fields = dict(line.split(' ', 1) for line in block.split('\0') if ' ' in line)
        path = Path(fields.get('worktree', '/nonexistent'))
        if fields.get('HEAD') != sha or not path.is_dir():
            continue
        if git('status', '--porcelain', '--untracked-files=no', cwd=path):
            why = f'{path} has uncommitted changes'
            continue
        missing = missing_packages(path)
        if missing:
            why = f'{path} has no node_modules for {missing}'
            continue
        return path, ''
    return None, why


def record(name, row):
    try:
        folder = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir')) / 'aes-build-metrics'
        folder.mkdir(exist_ok=True)
        with (folder / (name + '.jsonl')).open('a') as log:
            log.write(json.dumps(row) + '\n')
    except OSError as error:
        print('Cannot save build metrics:', error, file=sys.stderr)


def try_lock(file):
    """Take the file's lock without waiting: True if no process holds it. Never on Windows (nothing is removed)."""
    try:
        import fcntl
        fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except (ImportError, BlockingIOError):
        return False


def remove_job(job):
    """The containers, networks and volumes of one run, by its unique name."""
    if not re.fullmatch('aes[0-9a-f]{16}', job):
        return
    quiet = dict(stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    ids = subprocess.run(['docker', 'ps', '-aq', '--filter', 'name=' + job], capture_output=True, text=True).stdout.split()
    if ids:
        subprocess.run(['docker', 'rm', '-fv', *ids], **quiet)
    subprocess.run(['docker', 'network', 'rm', job], **quiet)
    volumes = subprocess.run(['docker', 'volume', 'ls', '-q', '--filter', 'name=' + job], capture_output=True, text=True)
    for volume in volumes.stdout.split():
        subprocess.run(['docker', 'volume', 'rm', volume], **quiet)


@contextmanager
def job_folder(common, job):
    """A temporary folder and a lock that tell a later run whether this one is still alive."""
    folder = Path(common) / 'aes-preflight-jobs'
    folder.mkdir(exist_ok=True)
    note = folder / job
    with note.open('w') as held, tempfile.TemporaryDirectory(prefix='aes-preflight-') as tmp:
        try_lock(held)
        held.write(tmp)
        held.flush()
        try:
            yield tmp
        finally:
            remove_job(job)
            note.unlink(missing_ok=True)


def clean_up(common):
    """What killed runs left, and the build caches of branches that no longer exist here or on origin."""
    if not shutil.which('docker'):
        return
    for note in (Path(common) / 'aes-preflight-jobs').glob('aes*'):
        with note.open() as held:
            if try_lock(held):
                tmp = Path(held.read() or '/nonexistent')
                remove_job(note.name)
                if tmp.name.startswith('aes-preflight-') and tmp.parent == Path(tempfile.gettempdir()):
                    shutil.rmtree(tmp, ignore_errors=True)
                note.unlink(missing_ok=True)
    volumes = subprocess.run(['docker', 'volume', 'ls', '-q', '--filter', 'name=aes-build-'], capture_output=True, text=True)
    refs = git('for-each-ref', '--format=%(refname)', 'refs/heads/', 'refs/remotes/origin/').splitlines()
    alive = {re.sub('^refs/(heads|remotes/origin)/', '', ref) for ref in refs}
    removed = 0
    for volume in volumes.stdout.split():
        rows = Path(common) / 'aes-build-metrics' / (volume + '.jsonl')  # only this clone's own caches have one
        if not rows.exists() or json.loads(rows.read_text().splitlines()[-1])['branch'] in alive:
            continue
        with (Path(common) / (volume + '.lock')).open('a+b') as lock:
            if not try_lock(lock) or subprocess.run(['docker', 'volume', 'rm', volume], capture_output=True).returncode:
                continue
        for suffix in ('.lock', '.json'):
            (Path(common) / (volume + suffix)).unlink(missing_ok=True)
        removed += 1
    if removed:
        print(f'Removed {removed} build caches of branches that no longer exist.', flush=True)


def run(branch, sha, target, image, plan, peers=(), parent=None):
    import yaml
    push = branch in ('dev', 'main') and not target
    target = target or (branch if push else 'dev')
    if target not in ('dev', 'main'):
        raise RuntimeError('Expected target dev or main')
    event = 'push' if push else 'pull_request'
    job = 'aes' + uuid.uuid4().hex[:16]
    common = git('rev-parse', '--path-format=absolute', '--git-common-dir')
    with job_folder(common, job) as tmp:
        sandbox = Path(tmp) / 'repo'
        payload = snapshot(sandbox, branch, sha, target, push, parent)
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
        with lock, measure_build(volume, branch, sha, event, peers), local_network(job, sandbox) as network:
            if network != job:
                cmd[cmd.index('--container-options') + 1] += ' --network=' + network
            with verification_docker(job, sandbox, cmd):
                subprocess.run(cmd, cwd=tmp, env=env, check=True)


def ended(number, _):
    signal.signal(number, signal.SIG_IGN)
    sys.exit(128 + number)


COMMIT_MARK = '# AES: each commit of a task'


def commit_hook(hook, quiet=False):
    """Every commit of a task reaches dev, so each passes the quick checks. The contract asked for it before each commit
    and nothing required it: 4 of 6 commits of a branch did not (Akashic_salud EN-005). A project's own pre-commit stays."""
    body = f"""#!/bin/sh
{COMMIT_MARK} passes the stack's quick checks
exec python3 "$(git rev-parse --show-toplevel)/.claude/scripts/aes-preflight.py" --commit
"""
    if hook.is_symlink() or (hook.exists() and COMMIT_MARK not in hook.read_text()):
        if not quiet:
            print('The project has its own pre-commit hook: it stays. Add to it: '
                  'python3 .claude/scripts/aes-preflight.py --commit')
        return
    if not hook.exists() or hook.read_text() != body:
        with hook.open('w', newline='\n') as stream:
            stream.write(body)
        hook.chmod(0o755)


def missing_packages(path):
    """A lock file whose packages are not installed in this checkout: the stack's checks cannot run in it."""
    for name in git('ls-files', cwd=path).splitlines():
        if (name.rsplit('/', 1)[-1] == 'package-lock.json' and not name.startswith(('.claude/', '.opencode/'))
                and not (Path(path) / name).parent.joinpath('node_modules').is_dir()):
            return name
    return None


def before_commit():
    """The pre-commit of a task's or a T0's branch. It looks at the working tree: a file that is committed only in part is
    seen whole, and `ci/aes-each-commit.sh` before the report checks each commit as it is."""
    branch = subprocess.run(['git', 'symbolic-ref', '-q', '--short', 'HEAD'], text=True, capture_output=True).stdout.strip()
    if not branch.startswith(('task/', 'chore/')) or not Path('ci/aes-each-commit.sh').exists():
        return 0
    if Path(git('rev-parse', '--git-path', 'MERGE_HEAD')).exists():
        return 0  # a merge brings what others committed
    code = [n for n in git('diff', '--cached', '--name-only').splitlines()
            if not re.match(r'(docs|specs|ci|tests/acceptance|\.[a-z]+)/|.*\.md$|opencode\.json$', n)]
    if not code:
        return 0
    missing = missing_packages('.')
    if missing:
        print(f'AES: this checkout has no packages for {missing}, so CI makes the quick checks of this commit.')
        return 0
    result = subprocess.run(['bash', 'ci/aes-each-commit.sh', '--now'], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode:
        print(result.stdout)
    return result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--install', action='store_true')
    parser.add_argument('--check-hook', action='store_true')
    parser.add_argument('--hook', metavar='REMOTE')
    parser.add_argument('--commit', action='store_true', help='what the pre-commit hook runs')
    parser.add_argument('--target', choices=['dev', 'main'])
    parser.add_argument('--plan', action='store_true')
    parser.add_argument('--mode', action='store_true', help='print the mode in force: quick or full')
    parser.add_argument('--full', action='store_true', help='this once, the whole CI job in containers')
    args = parser.parse_args()
    for name in ('SIGTERM', 'SIGHUP'):  # ended from outside (a timeout, a closed terminal): clean up too
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), ended)
    if args.mode:
        print(mode())
        return
    if args.commit:
        sys.exit(before_commit())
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
            commit_hook(hook.with_name('pre-commit'), quiet=True)  # a clone from before 2.26.0
            return
        hook.parent.mkdir(parents=True, exist_ok=True)
        with hook.open('w', newline='\n') as stream:
            stream.write(body)
        hook.chmod(0o755)
        commit_hook(hook.with_name('pre-commit'))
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
    full = args.full or args.plan or mode() == 'full'
    if pending and not args.plan:
        try:
            clean_up(git('rev-parse', '--path-format=absolute', '--git-common-dir'))
        except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
            print('Cannot clean up earlier runs:', error, file=sys.stderr)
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
        parent = stacked_on(branch, target or 'dev')
        peers = []
        if branch.startswith('task/') and not args.plan:
            preview = subprocess.run([sys.executable, str(Path(__file__).with_name('aes-parallel.py')),
                                      branch, sha, 'origin/' + (target or 'dev'), '--push'], stdout=subprocess.PIPE, text=True)
            if preview.returncode == 75:
                sys.exit('AES WAIT: integrate the earlier conflicting task, then sync and retry this task only.')
            preview.check_returncode()
            rows = json.loads(preview.stdout or '[]')
            peers = sorted({r['sha'] for r in rows if r['live'] and r['status'] == 'compatible'})
        if not full:
            quick(branch, sha, target, parent)
            if peers:
                print('Other live tasks change the same files without a conflict. CI tests them together when the '
                      'first one merges and this branch is brought up to date.', flush=True)
            continue
        run(branch, sha, target, image, args.plan, parent=parent)
        if peers:
            run(branch, sha, target, image, False, peers, parent)


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, KeyError, subprocess.CalledProcessError, ImportError) as error:
        sys.exit('AES preflight failed: ' + str(error))

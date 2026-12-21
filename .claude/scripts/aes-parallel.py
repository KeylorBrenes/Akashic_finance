"""Preview task conflicts without updating a checkout, branch or index."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

TASK = re.compile(r'task/([A-Z]+-\d+)/TASK-\d+(?:\+TASK-\d+)*$')


def git(*args, cwd=None, env=None):
    return subprocess.check_output(['git', *args], cwd=cwd, env=env, text=True).rstrip('\n')


def worktrees():
    for block in git('worktree', 'list', '--porcelain', '-z').split('\0\0'):
        fields = dict(line.split(' ', 1) for line in block.split('\0') if ' ' in line)
        if 'branch' in fields and Path(fields['worktree']).is_dir():
            yield fields['branch'].removeprefix('refs/heads/'), fields['worktree']


def names(*args, cwd=None):
    return set(git(*args, cwd=cwd).split('\0')) - {''}


def preview(branch, sha, base):
    common = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir'))
    active = dict(worktrees())
    refs = git('for-each-ref', '--format=%(refname:short)', 'refs/heads/task/', 'refs/remotes/origin/task/').splitlines()
    published = {r.removeprefix('origin/') for r in refs if r.startswith('origin/')}
    refs = {ref.removeprefix('origin/'): ref for ref in sorted(refs)}
    item = TASK.fullmatch(branch)[1]
    mine = names('diff', '--name-only', '-z', base + '...' + sha)
    dirty = set()
    if branch in active:
        dirty = names('diff', '--name-only', '-z', 'HEAD', cwd=active[branch])
        dirty |= names('ls-files', '--others', '--exclude-standard', '-z', cwd=active[branch])
    if not mine and not dirty:
        return []
    result = []
    for peer, ref in refs.items():
        match = TASK.fullmatch(peer)
        if not match or match[1] == item:
            continue
        # Merged / abandoned local branches are never dependencies.
        live = peer in active or (common.parent / '.aes/locks' / ('item-' + match[1])).is_dir()
        if not live and peer not in published:
            continue
        # Keep hotfixes on main separate from dev and respect explicit base overrides.
        configured = subprocess.run(['git', 'config', '--get', 'aes.preflightTarget.' + peer + '.base'],
                                    capture_output=True, text=True).stdout.strip()
        target = configured or 'dev'
        if not configured and match[1].startswith('BUG-') and git('for-each-ref', 'refs/remotes/origin/main'):
            spec = 'specs/' + match[1]
            if not git('ls-tree', 'origin/dev', '--', spec) and git('ls-tree', 'origin/main', '--', spec):
                target = 'main'
        if base in ('origin/main', 'origin/dev') and base != 'origin/' + target:
            continue
        peer_sha = git('rev-parse', ref)
        files = names('diff', '--name-only', '-z', base + '...' + peer_sha)
        pending = set()
        if peer in active:
            pending = names('diff', '--name-only', '-z', 'HEAD', cwd=active[peer])
            pending |= names('ls-files', '--others', '--exclude-standard', '-z', cwd=active[peer])
        paths = (mine | dirty) & (files | pending)
        if not paths:
            continue
        status = 'pending'
        conflicts = []
        shared = mine & files
        if shared:
            # A stacked branch includes its parent's edits. Compare only the
            # independent changes since their fork, never the inherited patch.
            fork = git('merge-base', sha, peer_sha)
            shared &= names('diff', '--name-only', '-z', fork, sha)
            shared &= names('diff', '--name-only', '-z', fork, peer_sha)
            paths = shared | (paths & (dirty | pending))
            if not paths:
                continue
        if shared:
            # merge-tree writes objects; keep speculative trees out of the project's object store.
            with tempfile.TemporaryDirectory() as tmp:
                env = dict(os.environ, GIT_OBJECT_DIRECTORY=tmp,
                           GIT_ALTERNATE_OBJECT_DIRECTORIES=str(common / 'objects'))
                run = subprocess.run(['git', 'merge-tree', '--write-tree', '--name-only', '-z', sha, peer_sha],
                                     capture_output=True, text=True, env=env)
                if run.returncode not in (0, 1):
                    raise RuntimeError(run.stderr)
                status = 'compatible'
                if run.returncode:
                    conflicts = run.stdout.partition('\0\0')[0].split('\0')[1:]
                    # A strict total order prevents a circular wait across three or more tasks.
                    status = 'wait' if live and peer < branch else 'conflict'
        result.append(dict(peer=peer, sha=peer_sha, status=status, live=live, paths=sorted(paths),
                           dirty=sorted(paths & (dirty | pending)), conflicts=conflicts))
    return result


def main():
    branch, sha, base = sys.argv[1:4]
    if not TASK.fullmatch(branch):
        return
    for key in git('rev-parse', '--local-env-vars').splitlines():
        os.environ.pop(key, None)
    rows = preview(branch, sha, base)
    if '--push' in sys.argv:
        print(json.dumps(rows))
        try:
            folder = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir')) / 'aes-coordination'
            folder.mkdir(exist_ok=True)
            file = folder / (hashlib.sha256(branch.encode()).hexdigest() + '.jsonl')
            event = dict(branch=branch, sha=sha, ms=round(time.time() * 1000),
                         waiting=any(r['status'] == 'wait' for r in rows),
                         compatible=sum(r['status'] == 'compatible' for r in rows))
            with file.open('a') as stream:
                stream.write(json.dumps(event) + '\n')
        except OSError as error:
            print('Cannot save coordination metrics:', error, file=sys.stderr)
    for row in rows:
        print(json.dumps(row), file=sys.stderr)
    if any(row['status'] == 'wait' for row in rows):
        sys.exit(75)


if __name__ == '__main__':
    main()

"""Short transactions for local worktree ownership across all linked checkouts."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()

def transaction(action, owner, branch='', path=''):
    common = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir'))
    file = common / 'aes-leases.json'
    with file.with_suffix('.lock').open('a+b') as lock:
        if os.name == 'nt':
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        rows = json.loads(file.read_text()) if file.exists() else {}
        if action == 'list':
            print(json.dumps(rows))
            return
        if action == 'available':
            if branch in rows and rows[branch]['owner'] != owner:
                sys.exit('AES: worktree reserved by another execution: ' + branch)
            return
        if action == 'finish' and not owner:
            return  # a plain terminal reserves nothing
        if not re.fullmatch('[a-zA-Z0-9_.:-]+', owner):
            sys.exit('Missing AES session. Restart Claude Code or export AES_SESSION_ID.')
        mine = [b for b, row in rows.items() if row['owner'] == owner]
        if action in ('prepare', 'run'):
            waiting = [b for b in mine if rows[b]['state'] == 'pending'] if action == 'prepare' else []
            busy = branch if branch in rows else waiting[0] if waiting else ''
            if busy and busy not in mine:
                sys.exit(f'AES: {busy} is reserved by another session ({rows[busy]["owner"]}). Wait for it, '
                         'or work on another branch. Only if a person confirmed that session has ended: '
                         f'AES_RUN_ID={rows[busy]["owner"]} python3 .claude/scripts/aes-lease.py release {busy}')
            if busy:
                state = ('was delegated and no subagent has started on it: start it' if rows[busy]['state'] == 'pending'
                         else 'has a role working on it: wait for it')
                sys.exit(f'AES: {busy} {state}. Only if that role was cancelled or interrupted, free it: '
                         f'python3 .claude/scripts/aes-lease.py release {busy}')
            rows[branch] = dict(owner=owner, state='pending' if action == 'prepare' else 'active')
        elif action == 'take':
            pending = [b for b in mine if rows[b]['state'] == 'pending']
            if len(pending) != 1:
                sys.exit('AES: no unique pending delegation in this session')
            branch = pending[0]
            rows[branch]['state'] = 'active'
            print(branch)
        elif action == 'gate':
            # Native hooks can report the orchestrator cwd. Never guess between workers.
            active = [b for b in mine if rows[b]['state'] == 'active']
            if branch in active:
                print(branch)
            elif branch and branch not in rows and not active and Path(path).resolve() != common.parent.resolve():
                # A role resumed after it finished: its reservation ended, its own worktree still says who it is.
                print(branch)
            elif len(active) == 1 and Path(path).resolve() == common.parent.resolve():
                print(active[0])
            else:
                sys.exit(f'AES: this session has no single active reservation that matches {branch or path}, so its role '
                         'cannot be checked. End with BLOCKED and quote this message; the orchestrator delegates the '
                         'branch again (aes-wt.sh delegate) instead of resuming the role.')
            return
        elif action == 'release' and branch in mine:
            del rows[branch]
        elif action == 'finish':
            # The role on this branch ended, or its worktree was closed. Nothing to do when it was already free.
            if branch not in mine or rows[branch]['state'] != 'active':
                return
            del rows[branch]
        else:
            sys.exit('AES: unknown action or wrong worktree owner')
        tmp = file.with_suffix('.tmp')
        tmp.write_text(json.dumps(rows))
        os.replace(tmp, file)

if __name__ == '__main__':
    transaction(sys.argv[1], os.getenv('AES_RUN_ID') or os.getenv('AES_SESSION_ID', ''), *sys.argv[2:])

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
        if not re.fullmatch('[a-zA-Z0-9_.:-]+', owner):
            sys.exit('Missing AES session. Restart Claude Code or export AES_SESSION_ID.')
        mine = [b for b, row in rows.items() if row['owner'] == owner]
        if action in ('prepare', 'run'):
            if branch in rows or (action == 'prepare' and any(rows[b]['state'] == 'pending' for b in mine)):
                sys.exit('AES: busy branch or pending delegation. Check aes-lease.py list.')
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
            elif len(active) == 1 and Path(path).resolve() == common.parent.resolve():
                print(active[0])
            else:
                sys.exit('AES: missing or ambiguous worktree identity')
            return
        elif action == 'release' and branch in mine:
            del rows[branch]
        else:
            sys.exit('AES: unknown action or wrong worktree owner')
        tmp = file.with_suffix('.tmp')
        tmp.write_text(json.dumps(rows))
        os.replace(tmp, file)

if __name__ == '__main__':
    transaction(sys.argv[1], os.getenv('AES_RUN_ID') or os.getenv('AES_SESSION_ID', ''), *sys.argv[2:])

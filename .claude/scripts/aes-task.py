#!/usr/bin/env python3
"""Check delegation inputs and count incidents once per task and evidence ID."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

KINDS = ('code', 'infrastructure', 'method', 'requirements', 'permissions', 'false-positive', 'approval')


def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()


def check(branch, item, tasks):
    base = subprocess.check_output(['bash', '.claude/scripts/aes-base.sh', branch], text=True).strip()
    if subprocess.call(['git', 'diff', '--quiet', branch, base, '--', 'specs/' + item]):
        raise ValueError(f'{branch} does not have the specs/{item} of {base}. Bring it in first: '
                         f'bash .claude/scripts/aes-sync.sh {branch}')
    names = set(git('ls-tree', '-r', '--name-only', base, '--', 'specs/' + item).splitlines())
    for task in tasks.split('+'):
        prefix = f'specs/{item}/{task}'
        for suffix in ('.md', '.scope'):
            path = prefix + suffix
            if path not in names or not any(line.split('#')[0].strip() for line in git('show', base + ':' + path).splitlines()):
                raise ValueError('Missing or empty ' + path)
        criteria = prefix + '.criteria'
        if criteria in names:
            tags = [l.split('#')[0].strip() for l in git('show', base + ':' + criteria).splitlines()]
            tags = [t for t in tags if t]
            if not tags or (tags != ['none'] and not all(re.fullmatch(r'(AC|BUG)-[0-9]+', t) for t in tags)):
                raise ValueError('Invalid or mixed criteria in ' + criteria)
        if item.startswith('SP-') and prefix + '.checks' not in names:
            raise ValueError('Spike requires focused checks in ' + prefix + '.checks')
    if subprocess.call(['git', 'diff', '--quiet', branch + '...' + base, '--', '.github/workflows']):
        raise ValueError(f'.github/workflows changed on {base} after {branch} was created, and the agents\' app may not push that. '
                         f'Bring it in first: bash .claude/scripts/aes-sync.sh {branch}')
    preview = subprocess.run([sys.executable, str(Path(__file__).with_name('aes-parallel.py')),
                              branch, git('rev-parse', branch), base])
    if preview.returncode == 75:
        print(f'{branch} waits: it touches what another branch in progress touches (above, which one). Delegate a task '
              'that does not, or delegate this one when that branch is in.', file=sys.stderr)
        sys.exit(75)
    preview.check_returncode()
    preflight = [sys.executable, '.claude/scripts/aes-preflight.py']
    full = subprocess.check_output([*preflight, '--mode'], text=True).strip() == 'full'
    for tool in ('opencode', 'node') + (('act', 'docker') if full else ()):
        if not shutil.which(tool):
            raise ValueError('Missing tool: ' + tool)
    if full:
        subprocess.run(['docker', 'info'], stdout=subprocess.DEVNULL, timeout=15, check=True)
        subprocess.run([sys.executable, '-c', 'import yaml'], check=True)
    subprocess.run([*preflight, '--check-hook'], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['check', 'record', 'status'])
    parser.add_argument('branch')
    parser.add_argument('kind', nargs='?', choices=KINDS)
    parser.add_argument('evidence', nargs='?')
    args = parser.parse_args()
    match = re.fullmatch(r'task/([A-Z]+-[0-9]+)/(TASK-[0-9]+(?:[+]TASK-[0-9]+)*)', args.branch)
    if not match:
        parser.error('Expected task/<item>/TASK-NNN')
    folder = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir')) / 'aes-incidents'
    file = folder / (args.branch.replace('/', '_') + '.json')
    folder.mkdir(exist_ok=True)
    with file.with_suffix('.lock').open('a+b') as lock:
        if os.name == 'nt':
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        incidents(args, file)
    if args.action == 'check':
        check(args.branch, *match.groups())


def incidents(args, file):
    records = json.loads(file.read_text()) if file.exists() else {}
    if args.action == 'record':
        if not args.kind or not args.evidence:
            parser.error('record requires a cause and stable attempt ID')
        if records.setdefault(args.evidence, args.kind) != args.kind:
            raise ValueError('Conflicting classification of the same attempt')
        temporary = file.with_suffix('.tmp')
        temporary.write_text(json.dumps(records, indent=2))
        os.replace(temporary, file)
    # A human may resume after recording the decision against this exact incident count.
    key = 'aes.resume.' + args.branch + '.through'
    decision = subprocess.run(['git', 'config', '--local', '--get', key], capture_output=True, text=True)
    offset = int(decision.stdout.strip() or 0)
    if not 0 <= offset <= len(records):
        raise ValueError('Invalid resume decision')
    current = list(records.values())[offset:]
    counts = {k: current.count(k) for k in KINDS}
    print(json.dumps(counts), file=sys.stderr)
    if counts['code'] >= 3 or len(current) - counts['approval'] >= 5:
        sys.exit(f'Stop automatic retries. Human decision required at incident {len(records)} ({key}).')


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit('AES task: ' + str(error))

#!/usr/bin/env python3
"""AES - Before and after, on the same machine (2.26.0): the base commit against HEAD, each in its own disposable copy.

    python3 .claude/scripts/aes-measure.py time --setup 'cargo build --release -p api' --expect '^rows: 50000$' \\
        -- target/release/api export --count
    python3 .claude/scripts/aes-measure.py same -- cargo run -q -p cli -- report --month 2026-11

  time   is it faster? Runs both sides in turns (A B A B…) and gives the median, the range and a verdict:
         FASTER, SLOWER, NO DIFFERENCE or INCONCLUSIVE.
           --expect <regex>   what the output says when the work was really done. Without it the verdict is INCONCLUSIVE:
                              a run that failed, or did nothing, is fast.
           --value <regex>    measure the number in its first group instead of the wall time (a p95 the load tool prints).
                              Less is better.
           --runs <n>         per side (default 5, from 5 to 10).
           --limit <text>     what bounds the result now (CPU of one core, a query, the disk), from a profile.
  same   did the behaviour stay? Runs both sides and compares the output and the exit code: SAME or DIFFERENT, with the
         diff. The base runs twice first: an output that changes by itself proves nothing.
           --ignore <regex>   blanks what is different on every run (a time, a port).

  --base <ref>     the commit to compare with (default: where this branch left its base).
  --setup <cmd>    run once in each copy before anything is measured (a release build, the packages).
  --seconds <n>    the most the measured runs may take in all (default 300).

The copies are made from commits, outside the repository, and removed at the end: uncommitted work is not in them.
No shell reads the command: for a pipe or a server, give it a script of the repository.
Exit code: 0 FASTER, NO DIFFERENCE or SAME · 1 SLOWER or DIFFERENT · 2 INCONCLUSIVE or an error.
"""
import argparse
import difflib
from importlib.util import module_from_spec, spec_from_file_location
from itertools import combinations
import os
from pathlib import Path
import re
import shlex
import shutil
from statistics import median
import subprocess
import sys
import tempfile
import threading
import time

_spec = spec_from_file_location('aes_mutate', Path(__file__).with_name('aes-mutate.py'))
mutate = module_from_spec(_spec)
_spec.loader.exec_module(mutate)
Problem = mutate.Problem


class Side:
    """A disposable copy of one commit, with its own build directory."""

    def __init__(self, repo, ref, scratch, builds):
        self.sha = mutate.git(repo, 'rev-parse', '--verify', f'{ref}^{{commit}}')
        scratch.mkdir()
        self.copy = mutate.Copy(repo, self.sha, {}, scratch)
        if any(name.rsplit('/', 1)[-1] == 'Cargo.toml' for name in self.copy.tracked):
            build = builds / scratch.name
            build.mkdir(parents=True)
            # Where "cargo build" leaves the binaries, so that target/release/x works in the copy too.
            target = self.copy.path / 'target'
            if not target.exists():
                target.symlink_to(build, True)
            self.copy.env['CARGO_TARGET_DIR'] = str(build)

    def run(self, command, limit):
        out = self.copy.log
        with out.open('wb') as log:
            start = time.perf_counter()
            try:
                process = subprocess.Popen(command, cwd=self.copy.path, env=self.copy.env, stdin=subprocess.DEVNULL,
                                           stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            except OSError as error:
                raise Problem(f'the command does not start in {self.sha[:10]}: {error}')
            # Not process.wait(limit): it looks every 50 ms, and that would be the precision of the measurement.
            late = threading.Event()
            timer = threading.Timer(limit, lambda: (late.set(), mutate.stop(process)))
            timer.start()
            try:
                code = process.wait()
                took = time.perf_counter() - start
            finally:
                timer.cancel()
                mutate.stop(process)
            if late.is_set():
                code = None
        text = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', out.read_text(encoding='utf-8', errors='replace'))
        return code, took, text


def tail(text):
    return '\n    '.join([''] + text.strip().splitlines()[-12:])


def chance(a, b):
    """How often two equal sides would come out this far apart (exact rank-sum test, two sides)."""
    both = sorted(a + b)
    rank = {v: both.index(v) + (both.count(v) + 1) / 2 for v in both}
    ranks, middle = [rank[v] for v in a + b], len(a) * (len(both) + 1) / 2
    far = abs(sum(ranks[:len(a)]) - middle)
    sums = [abs(sum(c) - middle) for c in combinations(ranks, len(a))]
    return sum(s >= far - 1e-9 for s in sums) / len(sums)


def measure(sides, args):
    values, spent = {'before': [], 'after': []}, 0.0
    for turn in range(args.runs):
        for name in (('before', 'after') if turn % 2 == 0 else ('after', 'before')):
            code, took, text = sides[name].run(args.command, max(1, args.seconds - spent))
            spent += took
            if code != 0:
                raise Problem(f'INCONCLUSIVE: a run of "{name}" failed ({"no end in time" if code is None else f"exit {code}"}).{tail(text)}')
            if args.expect and not re.search(args.expect, text, re.M):
                raise Problem(f'INCONCLUSIVE: a run of "{name}" does not say "{args.expect}": the work was not done.{tail(text)}')
            if args.value:
                found = re.search(args.value, text, re.M)
                if not found or not found.groups():
                    raise Problem(f'INCONCLUSIVE: "{args.value}" finds no number in the output of "{name}".{tail(text)}')
                took = float(found[1])
            values[name].append(took)
            if spent > args.seconds and len(values['after']) < args.runs:
                raise Problem(f'INCONCLUSIVE: {args.seconds} s went by before {args.runs} runs per side. Measure a smaller piece, or raise --seconds.')
    unit = '' if args.value else ' ms'
    scale = 1 if args.value else 1000
    show = lambda v: f'{v * scale:.4g}{unit}'
    for name in values:
        v = values[name]
        print(f'{name:<7}{sides[name].sha[:10]}  median {show(median(v))}  range {show(min(v))} to {show(max(v))}  ({len(v)} runs)')
    old, new = median(values['before']), median(values['after'])
    change = (new - old) / old * 100 if old else 0
    p = chance(values['before'], values['after'])
    if not args.expect:
        verdict, code = 'INCONCLUSIVE: nothing shows the work was done; add --expect', 2
    elif p >= 0.05:
        verdict, code = 'NO DIFFERENCE beyond the variation between runs', 0
    elif new < old:
        verdict, code = 'FASTER', 0
    else:
        verdict, code = 'SLOWER', 1
    print(f'{verdict} ({change:+.1f} %, chance {p:.3f}). Bound by: {args.limit or "not said (--limit); without it nobody knows what to improve next"}')
    load = os.getloadavg()[0] if hasattr(os, 'getloadavg') else 0
    if load > (os.cpu_count() or 1) * 0.7:
        print(f'note: the machine was busy (load {load:.1f} on {os.cpu_count()} cores); both sides had it, in turns')
    return code


def compare(sides, args):
    clean = lambda text: re.sub(args.ignore, '·', text, flags=re.M) if args.ignore else text
    seen = []
    for name in ('before', 'before', 'after'):
        code, _, text = sides[name].run(args.command, args.seconds)
        if code is None:
            raise Problem(f'INCONCLUSIVE: "{name}" did not end in {args.seconds} s')
        seen.append((code, clean(text).replace(str(sides[name].copy.path), '<copy>')))
    if seen[0] != seen[1]:
        raise Problem('INCONCLUSIVE: the base gives a different output each time. Blank what changes with --ignore.')
    if not seen[0][1].strip():
        raise Problem('INCONCLUSIVE: the command prints nothing, so there is nothing to compare')
    lines = len(seen[0][1].splitlines())
    if seen[1] == seen[2]:
        print(f'SAME: exit {seen[0][0]} and {lines} lines, {sides["before"].sha[:10]} and {sides["after"].sha[:10]}')
        return 0
    print(f'DIFFERENT: exit {seen[1][0]} before, {seen[2][0]} after')
    diff = list(difflib.unified_diff(seen[1][1].splitlines(), seen[2][1].splitlines(), 'before', 'after', lineterm=''))
    print('\n'.join(diff[:60] + ([f'… {len(diff) - 60} more lines'] if len(diff) > 60 else [])))
    return 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('mode', choices=['time', 'same'])
    for name in ('base', 'setup', 'expect', 'value', 'limit', 'ignore'):
        parser.add_argument('--' + name)
    parser.add_argument('--runs', type=int, default=5)
    parser.add_argument('--seconds', type=int, default=300)
    argv = sys.argv[1:]
    if '--' not in argv:
        parser.parse_args(argv)
        parser.error('the command goes after --')
    cut = argv.index('--')
    args, args.command = parser.parse_args(argv[:cut]), argv[cut + 1:]
    if not args.command or not 5 <= args.runs <= 10:
        parser.error('a command after --, and from 5 to 10 runs')
    for name in ('expect', 'value', 'ignore'):
        try:
            re.compile(getattr(args, name) or '')
        except re.error as error:
            parser.error(f'--{name}: {error}')
    repo = mutate.git('.', 'rev-parse', '--show-toplevel')
    base = args.base
    if not base:
        found = subprocess.run(['bash', str(Path(__file__).with_name('aes-base.sh'))], cwd=repo, text=True, capture_output=True)
        base = mutate.git(repo, 'merge-base', found.stdout.strip() or 'origin/dev', 'HEAD')
    if mutate.git(repo, 'rev-parse', f'{base}^{{commit}}') == mutate.git(repo, 'rev-parse', 'HEAD'):
        raise Problem('the base and HEAD are the same commit: commit the change, or give --base')
    if mutate.git(repo, 'status', '--porcelain', '--untracked-files=no'):
        print('note: uncommitted changes are not measured')
    scratch, sides = mutate.scratch_folder('aes-measure-'), {}
    builds = mutate.build_directory(repo, scratch)
    try:
        for name, ref in (('before', base), ('after', 'HEAD')):
            sides[name] = Side(repo, ref, scratch / name, builds)
            if args.setup:
                code, _, text = sides[name].run(shlex.split(args.setup), 1800)
                if code != 0:
                    raise Problem(f'the setup fails in "{name}" ({sides[name].sha[:10]}).{tail(text)}')
        print(f'command: {shlex.join(args.command)}', flush=True)
        return measure(sides, args) if args.mode == 'time' else compare(sides, args)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
        shutil.rmtree(builds, ignore_errors=True)


if __name__ == '__main__':
    import signal
    for _name in ('SIGTERM', 'SIGHUP'):  # ended from outside: clean up too
        if hasattr(signal, _name):
            signal.signal(getattr(signal, _name), lambda number, _: sys.exit(128 + number))
    try:
        sys.exit(main())
    except Problem as problem:
        print(f'aes-measure: {problem}', file=sys.stderr)
        sys.exit(2)

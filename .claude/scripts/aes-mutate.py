#!/usr/bin/env python3
"""AES - Do the tests notice a broken rule? Runs them against small mutations, in a disposable copy of a commit.

    python3 .claude/scripts/aes-mutate.py - <<'EOF'
    test: cargo test -p store --test accounts
    mutation: strict limit
    file: crates/store/src/lib.rs
    old: a >= b
    new: a > b
    EOF

One "key: value" per line, and "mutation:" starts each one. A text of several lines goes on in lines that start with
"| ". The same as JSON works too, but Claude Code asks for approval of a quote after a brace on every run:

    {"test": ["cargo", "test"], "mutations": [{"name": "strict limit", "file": "…", "old": "a >= b", "new": "a > b"}]}

The copy is made from the commit (HEAD, or --ref) outside the repository and removed at the end: no working tree
changes, no git command is left to the role, and what a tool leaves behind (a *.proptest-regressions) dies with it.
Put every mutation in ONE call: they share the copy and its build.

  test       the command (JSON: as a list). The environment is the caller's. No shell reads it.
  mutations  name, file (tracked), old (must appear exactly once) and new.
  runs       how many times each mutation is tested (default 1; more for a generative test).
  timeout    seconds for one run (default 900).
  touch      tracked files (text: separated by spaces) to touch before each run: the .rs that embeds a mutated .sql, for example.
  env        variables for the test (text: KEY=value, one per line). A Rust build goes to its own directory unless CARGO_TARGET_DIR is here.
  failed_re, ran_re   what a failed test and a finished suite print, when the tool is not a known one. A command that
             runs a specs/<ID>/*.verify needs neither: its exit code decides.

The same command must pass on the unchanged copy before and after (the control). Prints one line per mutation:
  CAUGHT        a test failed: the rule is covered
  SURVIVED      the tests passed: they do not cover the rule
  INCONCLUSIVE  no test decided (it did not compile, it timed out): it proves nothing; fix the mutation
Exit code: 0 all caught, 1 a survivor, 2 inconclusive or an error.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time

FAILED = (r'^test .*\.\.\. FAILED|^---- \S+ stdout ----|^test result: FAILED|^\s*FAIL \[|^FAILED |^FAIL: |^--- FAIL|^not ok |^\s*[✕×✖] '
          r'|^\s*Tests:?\s+[1-9]\d* failed|\b[1-9]\d* failed\b|^\s*Failed!? ')
RAN = (r'\b[1-9]\d* (tests? )?pass(ed|ing)\b|^# pass [1-9]|^ℹ pass [1-9]|^Ran [1-9]\d* tests?|^ok\s+\S+\s+(?!.*no tests)'
       r'|^\s*Passed!')


class Problem(Exception):
    pass


def git(where, *args):
    # The caller may be a git hook, whose GIT_DIR would point these commands at the repository instead of the copy.
    env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
    result = subprocess.run(['git', '-c', 'core.hooksPath=/dev/null', *args], cwd=where, env=env, text=True,
                            encoding='utf-8', capture_output=True)
    if result.returncode:
        raise Problem(f'git {args[0]}: {result.stderr.strip()}')
    return result.stdout.rstrip('\n')


def read_text(text):
    """The "key: value" format. bash-guard.sh reads the same lines: keep both alike."""
    spec, last = {'mutations': []}, None
    for number, line in enumerate(text.split('\n'), 1):  # by "\n" only, like the guard
        if not line.strip():
            continue
        if line == '|' or line.startswith('| '):
            if last is None:
                raise Problem(f'line {number}: "| " continues an "old:" or a "new:"')
            last[0][last[1]] += '\n' + line[2:]
            continue
        found = re.fullmatch(r'(test|mutation|file|old|new|runs|timeout|touch|env|failed_re|ran_re):(?: (.*))?', line)
        if not found:
            raise Problem(f'line {number} is not "key: value" (test, mutation, file, old, new, runs, timeout, touch, env): {line}')
        key, value, last = found[1], found[2] or '', None
        if key == 'mutation':
            spec['mutations'].append({'name': value})
        elif key in ('file', 'old', 'new'):
            if not spec['mutations']:
                raise Problem(f'line {number}: "{key}:" goes after a "mutation:"')
            one = spec['mutations'][-1]
            if key in one:
                raise Problem(f'line {number}: "{key}:" twice in one mutation')
            one[key], last = value, (one, key)
            if key == 'file':
                last = None
        elif key == 'env':
            name, _, rest = value.partition('=')
            spec.setdefault('env', {})[name] = rest
        elif key in spec:
            raise Problem(f'line {number}: "{key}:" twice')
        else:
            spec[key] = shlex.split(value) if key in ('test', 'touch') else value if key.endswith('_re') else int(value)
    return spec


def read_spec(source):
    try:
        text = sys.stdin.read() if source == '-' else Path(source).read_text(encoding='utf-8')
        spec = json.loads(text) if text.lstrip()[:1] in ('{', '[') else read_text(text)
    except (OSError, ValueError) as error:
        raise Problem(f'the mutations cannot be read: {error}')
    if not isinstance(spec, dict) or not isinstance(spec.get('mutations'), list) or not spec['mutations']:
        raise Problem('"mutations" must be a list with at least one mutation')
    unknown = set(spec) - {'test', 'mutations', 'runs', 'timeout', 'touch', 'env', 'failed_re', 'ran_re'}
    if unknown:
        raise Problem('unknown fields: ' + ', '.join(sorted(unknown)))
    test = spec.get('test')
    if not isinstance(test, list) or not test or not all(isinstance(part, str) for part in test):
        raise Problem('"test" must be a list, one item per argument: ["cargo", "test", "-p", "store"]')
    for one in spec['mutations']:
        if not isinstance(one, dict) or not all(isinstance(one.get(k), str) for k in ('name', 'file', 'old', 'new')):
            raise Problem('each mutation needs name, file, old and new, as text')
        if not one['old'] or one['old'] == one['new']:
            raise Problem(f'{one["name"]}: "old" must be some text, and different from "new"')
    return spec


def stop(process):
    """End the test and everything it started."""
    if process.poll() is None:
        if os.name == 'nt':
            subprocess.run(['taskkill', '/T', '/F', '/PID', str(process.pid)], capture_output=True)
        else:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        process.wait()


class Copy:
    def __init__(self, repo, sha, spec, scratch):
        self.path = scratch / 'copy'
        self.log = scratch / 'log'
        self.spec = spec
        common = git(repo, 'rev-parse', '--path-format=absolute', '--git-common-dir')
        git(repo, 'clone', '-q', '--shared', '--no-checkout', '--template=', common, str(self.path))
        git(self.path, 'remote', 'remove', 'origin')
        git(self.path, 'checkout', '-q', '--detach', sha)
        self.tracked = set(git(self.path, '-c', 'core.quotePath=false', 'ls-files').splitlines())
        for name in self.tracked:  # the installed packages are the repository's
            if name == 'package.json' or name.endswith('/package.json'):
                installed = Path(repo, name).parent / 'node_modules'
                if installed.is_dir():
                    (self.path / name).parent.joinpath('node_modules').symlink_to(installed, True)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
        self.env.update(NO_COLOR='1', CARGO_TERM_COLOR='never', FORCE_COLOR='0')

    def mutated(self, one):
        """The file with the mutation applied."""
        name = one['file']
        if name not in self.tracked or (self.path / name).is_symlink():
            raise Problem(f'{one["name"]}: {name} is not a tracked file of this commit')
        text = (self.path / name).read_bytes().decode('utf-8')
        old, new = one['old'], one['new']
        if '\r\n' in text:
            old, new = (part.replace('\r\n', '\n').replace('\n', '\r\n') for part in (old, new))
        times = text.count(old)
        if times != 1:
            raise Problem(f'{one["name"]}: "old" appears {times} times in {name}; it must appear once '
                          '(add the text around it)')
        return text.replace(old, new)

    def run(self, one=None):
        """Restore the copy, apply the mutation and test it: 'passed', 'failed' or 'unknown', with the evidence."""
        git(self.path, 'checkout', '-q', '--', '.')
        git(self.path, 'clean', '-ffdxq', '-e', 'node_modules')
        if one:
            text = self.mutated(one)
            (self.path / one['file']).write_bytes(text.encode('utf-8'))
        for name in self.spec.get('touch', []):
            os.utime(self.path / name)
        limit = self.spec.get('timeout', 900)
        with self.log.open('wb') as out:
            try:
                process = subprocess.Popen(self.spec['test'], cwd=self.path, env=self.env, stdin=subprocess.DEVNULL,
                                           stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
            except OSError as error:
                raise Problem(f'the test command does not start: {error}')
            try:
                code = process.wait(limit)
            except subprocess.TimeoutExpired:
                code = None
            finally:
                stop(process)
        output = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', self.log.read_text(encoding='utf-8', errors='replace'))
        tail = '\n'.join(output.strip().splitlines()[-15:])
        if code is None:
            return 'unknown', f'no result after {limit} s\n{tail}'
        if any(re.search(r'(^|/)specs/\S+\.verify$', word) for word in self.spec['test']):  # its exit code is its result
            if code not in (0, 1):
                return 'unknown', f'exit {code}\n{tail}'
            lines = output.strip().splitlines() or ['exit 1']   # run-verify.sh runs several: the last one may be the one that passed
            why = next((line for line in lines if line.startswith('FAIL [verify]')), lines[-1])
            return ('passed', '') if code == 0 else ('failed', why.strip())
        if code == 0:
            ran = re.search(self.spec.get('ran_re', RAN), output, re.M)
            return ('passed', '') if ran else ('unknown', f'exit 0, but no test seems to have run\n{tail}')
        failed = re.search(rf'^.*?(?:{self.spec.get("failed_re", FAILED)}).*$', output, re.M)
        return ('failed', failed[0].strip()) if failed else ('unknown', f'exit {code} with no failed test\n{tail}')


def scratch_folder(prefix):
    """A folder of its own for the copies, on a disk. /tmp is often memory (tmpfs): several roles' copies and builds
    filled it, and everything that wrote there failed (Akashic_salud EN-001, FL-CH-022-2)."""
    chosen, memory = Path(tempfile.gettempdir()).resolve(), False
    try:
        mounts = [line.split()[1:3] for line in Path('/proc/mounts').read_text().splitlines()]
        kind = max(((len(where), kind) for where, kind in mounts if chosen.is_relative_to(where)), default=(0, ''))[1]
        memory = kind in ('tmpfs', 'ramfs')
    except OSError:
        pass  # no /proc (macOS, Windows): their temporary folder is on the disk
    if memory:
        try:
            disk = Path(os.environ.get('XDG_CACHE_HOME') or Path.home() / '.cache') / 'aes' / 'tmp'
            disk.mkdir(parents=True, exist_ok=True)
            return Path(tempfile.mkdtemp(prefix=prefix, dir=disk))
        except (OSError, RuntimeError):
            pass  # a sandbox that does not write there
    return Path(tempfile.mkdtemp(prefix=prefix, dir=chosen))


def indent(text):
    return text.replace('\n', '\n    ')


def control(copy, when):
    start = time.monotonic()
    result, evidence = copy.run()
    if result != 'passed':
        raise Problem(f'the control fails {when} the mutations, with the code unchanged: no result below counts. '
                      f'{indent(evidence)}')
    print(f'control {when}: passed ({time.monotonic() - start:.0f} s)', flush=True)


def judge(copy, one, runs):
    """One mutation: 0 caught, 1 survived, 2 inconclusive."""
    results = [copy.run(one) for _ in range(runs)]
    caught = [evidence for result, evidence in results if result == 'failed']
    unknown = [evidence for result, evidence in results if result == 'unknown']
    count = f' ({len(caught)} of {runs} runs)' if runs > 1 else ''
    if unknown:
        print(f'INCONCLUSIVE {one["name"]}{count}: {indent(unknown[0])}', flush=True)
        return 2
    if len(caught) < runs:
        print(f'SURVIVED {one["name"]}{count}: the tests pass with {one["file"]} changed', flush=True)
        return 1
    print(f'CAUGHT {one["name"]}: {caught[0]}{count}', flush=True)
    return 0


def build_directory(repo, scratch):
    """A Rust build is gigabytes: on the repository's disk, not in a /tmp that may be memory. Never the caller's,
    whose binaries would be replaced by mutated ones. Removes what a killed run left."""
    common = git(repo, 'rev-parse', '--path-format=absolute', '--git-common-dir')
    cache = Path(common).parent / '.aes/cache'
    for old in cache.glob('mutate-*'):
        if os.name != 'nt':
            try:
                os.kill(int(old.name.split('-')[1]), 0)
            except ProcessLookupError:
                shutil.rmtree(old, ignore_errors=True)
            except (ValueError, PermissionError):
                pass
    build = cache / f'mutate-{os.getpid()}'
    try:
        build.mkdir(parents=True)
    except OSError:  # a sandbox that only writes in the role's worktree (Codex): the copy's folder
        return scratch / 'target'
    return build


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('spec', help='a JSON file, or - for stdin')
    parser.add_argument('--ref', default='HEAD', help='the commit to test (default: HEAD)')
    args = parser.parse_args()
    for name in ('SIGTERM', 'SIGHUP'):  # ended from outside: clean up too
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda number, _: sys.exit(128 + number))
    spec = read_spec(args.spec)
    runs = max(1, int(spec.get('runs', 1)))
    repo = git('.', 'rev-parse', '--show-toplevel')
    sha = git(repo, 'rev-parse', '--verify', f'{args.ref}^{{commit}}')
    print(f'commit {sha[:12]} · test: {" ".join(spec["test"])}', flush=True)
    if args.ref == 'HEAD' and git(repo, 'status', '--porcelain', '--untracked-files=no'):
        print('note: uncommitted changes are not in the copy')
    scratch, build = scratch_folder('aes-mutate-'), None
    try:
        copy = Copy(repo, sha, spec, scratch)
        if any(name.rsplit('/', 1)[-1] == 'Cargo.toml' for name in copy.tracked):
            build = build_directory(repo, scratch)
            copy.env['CARGO_TARGET_DIR'] = str(build)
        copy.env.update(spec.get('env', {}))
        for one in spec['mutations']:
            copy.mutated(one)
        for name in spec.get('touch', []):
            if name not in copy.tracked:
                raise Problem(f'touch: {name} is not a tracked file of this commit')
        control(copy, 'before')
        results = {judge(copy, one, runs) for one in spec['mutations']}
        control(copy, 'after')
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
        if build:
            shutil.rmtree(build, ignore_errors=True)
    return 1 if 1 in results else max(results)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except Problem as problem:
        print(f'aes-mutate: {problem}', file=sys.stderr)
        sys.exit(2)

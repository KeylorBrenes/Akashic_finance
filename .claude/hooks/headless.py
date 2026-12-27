#!/usr/bin/env python3
"""AES - May a role with nobody to ask run this? (2.26.0). Read by bash-guard.sh for the roles of aes-claude.sh.

The guard already let the line through. This says whether it is the kind of command a contract asks for, and only then
the hook approves it: reading, git, AES's and the project's scripts, the stack's build and tests, and writing inside the
repository or the temporary folder. Anything else (an inline script, a download, a container, a path in the user's
home) is printed, and the hook refuses it with another way to do it: Claude Code's own refusal gives none, and a real
verifier ended BLOCKED because of one shell function.
It also approves what the project's or the user's permissions.allow already grants, command by command.
aes-agree.mjs checks that every command of the contracts is approved.

Usage: headless.py <root>... < the commands as commands.py prints them. Exit 0: approved; 1: not, and it prints which.
AES_HEADLESS_ALLOW: more programs of this project (its own test driver), separated by spaces.
"""
import glob
import json
import os
import re
import shutil
import sys
import tempfile

READ = set('''cat bat head tail grep egrep fgrep rg sed awk cut sort uniq wc tr jq ls find stat file diff cmp comm paste seq
echo printf true false test [ [[ pwd date basename dirname realpath readlink sleep wait which type set shopt export unset local
declare read exit return trap sha256sum md5sum od df du ps pgrep ss break continue : impeccable'''.split())
WRITE = set('mkdir touch cp mv rm chmod tee ln tar mktemp cd pushd popd rmdir truncate'.split())
GIT = set('''status diff log show rev-parse rev-list add commit grep blame merge merge-base restore checkout reset ls-files ls-tree archive
worktree branch cat-file describe shortlog rm mv apply init name-rev for-each-ref check-ignore hash-object stash switch tag'''.split())
BUILD = set('cargo rustfmt gofmt npm dotnet go pytest make mvn gradle gradlew flutter dart swift tsc bundle rake mix'.split())
FETCHES = set('install i add get publish login logout link uninstall update upgrade config owner yank tool workload nuget token adduser'.split())
TASKS = set('test build check run clippy fmt ci nextest doc clean lint verify'.split())
# The lockfile takes one exact version from the registry (aes-vet.mjs asks for it): nothing is installed and nothing runs.
PINS = re.compile(r'cargo update( -p)? [\w-]+(@[\w.+-]+)? --precise \d[\w.+-]*|npm install( --prefix [\w./-]+)? --package-lock-only( --save-dev| --save-exact)*( (@[\w.-]+/)?[\w.-]+@\d[\w.+-]*)+')
KEYWORD = re.compile(r'(\(|@|\?|\{|!|if|then|else|elif|do|while|until|time|command|nohup|env|[A-Za-z_]\w*=\S*|timeout( -\S+)* \S+)\s+')
SECRET = re.compile(r'(^|[/\s])(\.env(?!\.example)(\.\w+)?|\.ssh|\.netrc|\.aws|\.gnupg|\.npmrc|id_\w+|\S+\.(pem|key|p12))([/\s]|$)|credentials')

# In the user's home a role reads the skills and the libraries' sources, nothing else.
HOME = re.compile(r'''["']?(~|\$\{?HOME|/home/|/root/|/Users/)(?!\S*/\.(claude|agents)/skills/|/\.(claude|agents)/skills/|\S*/\.cargo/registry/)''')


def granted(folders):
    """The Bash(...) rules of permissions.allow, as patterns: "x:*" and "x *" start with x; "x" is exact; Bash is all."""
    found = []
    for path in [f'{d}/.claude/{name}' for d in folders for name in ('settings.json', 'settings.local.json')] + [os.path.expanduser('~/.claude/settings.json')]:
        try:
            with open(path, encoding='utf-8') as file:
                rules = json.load(file)['permissions']['allow']
        except (OSError, ValueError, KeyError, TypeError):
            continue
        for rule in rules if isinstance(rules, list) else []:
            if rule == 'Bash':
                found.append(re.compile('.*'))
            elif isinstance(rule, str) and (m := re.fullmatch(r'Bash\((.*)\)', rule)):
                start = re.fullmatch(r'(.*?)(:| )\*', m[1])
                text = '.*'.join(map(re.escape, (start[1] if start else m[1]).split('*')))
                found.append(re.compile(text + r'(\s.*)?' if start else text))
    return found


def approved(part, roots, more, rules, functions):
    part = part.strip()
    if m := re.match(r'(?:\( |[@?] )*function (\w+)\s*', part):  # its body is in the list; from here on it can be called
        if not shutil.which(m[1]):
            functions.add(m[1])
        part = part[m.end():]
    while m := KEYWORD.match(part + ' '):
        part = part[m.end():].strip()
    words = part.split()
    if not words or re.fullmatch(r'(done|fi|esac|\}|\)|for|in|case|then|else|do|\w+=\S*)', words[0]):
        return True
    name, rest = words[0].rsplit('/', 1)[-1], words[1:]
    if SECRET.search(' ' + ' '.join(rest)):
        return False

    def ours(path):
        path = path.strip('"\'')
        if path in ('/dev/null', '/dev/stderr', '/dev/stdout'):
            return True
        if '$' in path or path.startswith('~') or '..' in path.split('/'):
            return False
        return not re.match(r'/|[A-Za-z]:', path) or any(path == r or path.startswith(r + '/') for r in roots)

    written = [rest[i + 1] if i + 1 < len(rest) else '$' for i, w in enumerate(rest) if re.fullmatch(r'\d?>{1,2}\|?', w)]
    if not all(map(ours, written)):
        return False
    command = re.sub(r'\s*(\d?>{1,2}\|? \S+|\d?>&\d)', '', part)
    if any(rule.fullmatch(command) for rule in rules):
        return True
    if name in ('bash', 'sh', 'python3', 'node'):  # a script of the repository
        script = next((w for w in rest if not w.startswith('-') or re.fullmatch(r'-\w*[cep]|-', w)), '')
        if re.fullmatch(r'-\w*c', script) and name in ('bash', 'sh'):
            return '$' not in part  # what it runs is in the list as commands of its own
        for r in roots:
            script = script[len(r) + 1:] if script.startswith(r + '/') else script
        return bool(re.match(r'(\./)?(\.aes/worktrees/[^/]+/)?(\.claude/(scripts|hooks)/|ci/|specs/\S+\.verify$)', script)) and '..' not in script
    if name == 'git':
        sub = next((w for w in rest if not w.startswith('-')), '')
        return sub in GIT or part.startswith('git --version') or bool(re.fullmatch(r'git fetch( -\S+)*( origin( [\w/.:+-]+)*)?( 2>\S+| > /dev/null)*', part))
    if name == 'gh':
        return True  # the guard only lets its reads through
    if name == 'npx':
        tool = next((w for w in rest if not w.startswith('-')), '')
        return '--no-install' in rest or bool(re.fullmatch(r'[\w-]+', tool) and any(
            glob.glob(f'{r}/{deep}node_modules/.bin/{tool}') for r in roots for deep in ('', '*/', '*/*/')))
    if PINS.fullmatch(command.strip()):
        return True
    if name in BUILD:
        if '$' in part and not TASKS & set(rest):  # npm "$@": what it does is not on the line
            return False
        return not FETCHES & {w for w in rest if not w.startswith('-')}
    if name in WRITE or (name == 'sed' and any(re.match(r'-\w*i|--in-place', w) for w in rest)):
        return all(ours(w) for w in rest if not w.startswith(('-', '>')) and not re.match(r'\d?>', w))
    if name == 'find' and re.search(r'\s-(delete|exec|execdir|ok|okdir|fprint)', part):
        return False
    if name == 'awk' and re.search(r'system|getline', part):
        return False
    return name in more or (name in READ or name in functions) and not any(HOME.match(w) and not any(w.startswith(r + '/') or w == r for r in roots) for w in rest)


def main():
    temp = {'/tmp', '/var/tmp', '/private/tmp', '/var/folders', tempfile.gettempdir(), os.environ.get('TMPDIR', '')}
    roots = [r.rstrip('/') for r in {*sys.argv[1:], *temp} if r.rstrip('/')]
    more = set(os.environ.get('AES_HEADLESS_ALLOW', '').split())
    rules, functions = granted(sys.argv[1:]), set()
    for part in re.split('[;|]', sys.stdin.read()):
        if not approved(part, roots, more, rules, functions):
            print(part.strip())
            return False
    return True


if __name__ == '__main__':
    sys.exit(0 if main() else 1)

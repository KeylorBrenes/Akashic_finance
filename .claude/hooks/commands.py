#!/usr/bin/env python3
"""AES - A shell command line, as the simple commands it runs (2.26.0). Read by bash-guard.sh.

The guard used to match its patterns against the whole text, so the shape of a line decided: a "|" inside quotes, a file
written with a heredoc or an allowed command followed by another one were refused, and each case got one more exception.
This prints the commands one after another, separated by ";" or "|", for the guard to judge each on its own:
  - quoted text stays one word: its spaces and separators become "_" ("git push" in a commit message is not a push);
  - what $(...), `...`, bash -c '...' and eval run comes out as commands of their own;
  - "( " starts a command that runs in a subshell: a cd there ends with it;
  - name() { ...; } comes out as "function name" and the commands of its body;
  - a variable given a literal value (or mktemp's) on the same line is replaced by it: S=/tmp/x; cd "$S";
  - "@ " starts one that runs outside the repository (after a cd out of it, or git -C), "? " one whose folder is not known;
  - the text of a heredoc is data when cat, tee, git or gh read it, and commands when a shell does. For any other
    program it is left line by line. The mutations of aes-mutate.py: only their test command and environment.
Usage: commands.py [<root of the repository>...] < command (AES_ROLE: a role's "git -C <path>" is read as run there)
Exit 3: it cannot be read (a quote is not closed...); the guard then judges the text as it is.
       commands.py --zsh < command: only its first expansion that is zsh's own, if it has one.
"""
import json
import os
import re
import shlex
import sys

SHELLS = {'bash', 'sh', 'zsh', 'dash', 'ksh'}
READERS = {'cat', 'tee', 'git', 'gh', 'agent-gh.sh', 'jq', 'grep', 'wc', 'aes-note.sh', 'aes-verified.sh'}
NAME = re.compile(r'[A-Za-z_]\w*')


class Unreadable(Exception):
    pass


HEREDOC = re.compile(r'<<(-?)[ \t]*(?:\'([^\'\n]+)\'|"([^"\n]+)"|\\?([\w.!-]+))')


def skip_heredoc(s, i, stop, tabs):
    """The text of a heredoc that starts at s[i], and the index after its last line."""
    body = []
    while True:
        j = s.find('\n', i)
        line = s[i:] if j < 0 else s[i:j]
        if (line.lstrip('\t') if tabs else line) == stop:
            return '\n'.join(body), len(s) if j < 0 else j + 1
        if j < 0:
            raise Unreadable('a heredoc does not end')
        body.append(line)
        i = j + 1


def zsh_only(s):
    """The first expansion only zsh has, ${(flags)x} or ${${x}...}, that the shell would expand: not the ones in single
    quotes or in the text of a <<'EOF', which are another language's (`${(n / 100).toFixed(2)}` is JavaScript)."""
    i, double, docs, outer = 0, False, [], []   # outer: whether each open bracket was inside double quotes
    while i < len(s):
        c = s[i]
        if c == '\\':
            i += 1
        elif c == '"':
            double = not double
        elif s.startswith('$(', i) or (c == '(' and not double):
            outer.append(double)
            double = False
            i += c == '$'
        elif c == ')' and not double and outer:
            double = outer.pop()
        elif c == "'" and not double:
            i = s.find("'", i + 1)
            if i < 0:
                return ''
        elif s.startswith(('${(', '${${'), i):
            return s[i:i + 60].split('\n')[0]
        elif not double and c == '<' and s[i:i + 3] != '<<<' and (m := HEREDOC.match(s, i)):
            docs.append((m[2] or m[3] or m[4], bool(m[1]), bool(m[2] or m[3] or '\\' in m[0])))
            i = m.end() - 1
        elif c == '\n' and docs and not double:
            for stop, tabs, quoted in docs:
                body, i = skip_heredoc(s, i + 1, stop, tabs)
                i -= 1
                if not quoted and (found := re.search(r'\$\{(\(|\$\{).{0,57}', body)):
                    return found[0]
            docs = []
        i += 1
    return ''


def closing(s, i, close):
    """The index of the bracket that closes the one before s[i], skipping quotes, comments, heredocs and nested ones."""
    opens, depth, docs = {')': '(', '}': '{'}[close], 1, []
    while i < len(s):
        c = s[i]
        if c == '\\':
            i += 1
        elif c == '<' and s[i:i + 3] != '<<<' and (m := HEREDOC.match(s, i)):
            docs.append((m[2] or m[3] or m[4], bool(m[1])))
            i = m.end() - 1
        elif c == '\n' and docs:
            i += 1
            for stop, tabs in docs:
                i = skip_heredoc(s, i, stop, tabs)[1]
            docs = []
            continue
        elif c == '#' and close == ')' and s[i - 1] in ' \t\n(;':
            j = s.find('\n', i)
            i = (len(s) if j < 0 else j) - 1
        elif c == "'":
            i = s.find("'", i + 1)
            if i < 0:
                break
        elif c == '"':
            i += 1
            while i < len(s) and s[i] != '"':
                if s[i] == '\\':
                    i += 1
                elif s[i:i + 2] == '$(':
                    i = closing(s, i + 2, ')')
                i += 1
        elif c == opens:
            depth += 1
        elif c == close:
            depth -= 1
            if not depth:
                return i
        i += 1
    raise Unreadable(f'"{opens}" is not closed')


def masked(text):
    return re.sub(r'[\s;|&<>()]', '_', text)


def one_form(path):
    """C:\\repo, C:/repo and /c/repo are one folder in Git Bash, whatever their case."""
    path = path.replace('\\', '/')
    drive = re.match(r'(?:/([A-Za-z])|([A-Za-z]):)(/.*)?$', path)
    return f'{drive[1] or drive[2]}:{drive[3] or ""}'.lower() if drive else path


class Reader:
    def __init__(self, roots=()):
        self.out, self.roots = [], [r.rstrip('/') for r in roots if r]
        self.known = {'HOME': os.environ['HOME']} if os.environ.get('HOME') else {}
        self.where = ''  # where the next command runs: '' the repository, '@' outside it, '?' not known

    def place(self, path):
        if '$' in path:
            return '?'
        if path.startswith('~') or re.match(r'/|[A-Za-z]:[\\/]', path):
            path = one_form(path)
            inside = any(path == one_form(r) or path.startswith(one_form(r) + '/') for r in self.roots)
            return '' if inside or not self.roots else '@'
        return self.where or ('?' if path.startswith('..') else '')

    def emit(self, words, after, sub):
        where, words = self.where, list(words)
        if os.environ.get('AES_ROLE') and 'git' in words:
            n = words.index('git')
            while len(words) > n + 2 and words[n + 1].startswith('-'):  # git's own options, before its command
                value = words[n + 1] in ('-C', '-c', '--git-dir', '--work-tree')
                if words[n + 1] == '-C':
                    where = self.place(words[n + 2])
                del words[n + 1:n + (3 if value else 2)]
        text = ' '.join(words).strip()
        if text:
            self.out.append((('( ' if sub else '') + (where + ' ' if where else '') + text, after))

    def inner(self, code, sub=True):
        """Commands that run inside another one. What they assign stays there."""
        kept = dict(self.known), self.where
        self.read(code, sub)
        if sub:
            self.known, self.where = kept

    def dollar(self, s, i, quoted):
        """Reads $... at s[i]; gives what stands for it and the next index."""
        if s[i:i + 3] == '$((':
            j = closing(s, i + 2, ')')
            return '1', j + 1
        if s[i:i + 2] == '$(':
            j = closing(s, i + 2, ')')
            self.inner(s[i + 2:j])
            if re.match(r'\s*mktemp\b', s[i + 2:j]):
                return '/tmp/AES-MKTEMP', j + 1
            if self.roots and re.fullmatch(r'\s*git rev-parse --show-toplevel\s*', s[i + 2:j]) and not self.where:
                return self.roots[0], j + 1
            return '$()', j + 1
        if s[i:i + 2] == '${':
            j = closing(s, i + 2, '}')
            name = s[i + 2:j]
            for m in re.finditer(r'\$\(', name):
                k = closing(name, m.end(), ')')
                self.inner(name[m.end():k])
            value = self.known.get(name)
            return (masked(value) if quoted else value) if value is not None else '$' + re.sub(r'\W', '_', name), j + 1
        m = NAME.match(s, i + 1)
        if m:
            value = self.known.get(m[0])
            return ((masked(value) if quoted else value) if value is not None else '$' + m[0]), m.end()
        return '$', i + 1

    def heredoc(self, words, body, quoted, sub):
        program = [w.rsplit('/', 1)[-1] for w in words if not re.match(r'\w+=', w)]
        if program and program[0] in SHELLS and any(p.startswith('aes-') or p == 'agent-gh.sh' for p in program[1:2]):
            program = program[1:]
        first = program[0] if program else ''
        if 'aes-mutate.py' in program:
            code = self.mutations(body)
        elif first in SHELLS or first in ('ssh', 'eval'):
            return self.inner(body)
        elif first in READERS:
            code = ''
            if not quoted:  # $(...) still runs in it
                i = 0
                while (i := body.find('$(', i)) >= 0:
                    j = closing(body, i + 2, ')')
                    self.inner(body[i + 2:j])
                    i = j
        else:
            code = body
        for line in code.split('\n'):
            self.emit([line.replace(';', ' ; ')], ';', sub)

    @staticmethod
    def mutations(body):
        """As text, "test:" and "env:" lines run; as JSON, the same fields. The rest is text to put in a file."""
        keys = r'(test|mutation|file|old|new|runs|timeout|touch|env|failed_re|ran_re):( .*)?|\|( .*)?|\s*'
        if all(re.fullmatch(keys, line) for line in body.split('\n')):
            return '\n'.join(re.findall(r'^(?:test|env): (.*)$', body, re.M))
        try:
            spec = json.loads(body)
            return ' '.join([f'{k}={v}' for k, v in spec.get('env', {}).items()] + spec['test'])
        except (ValueError, KeyError, TypeError, AttributeError):
            return body

    def finish(self, words, plain, after, sub, docs):
        """One simple command is complete."""
        for body, quoted in docs:
            self.heredoc(plain, body, quoted, sub)
        rest = list(plain)
        while rest and re.match(r'(if|then|else|elif|do|while|until|time|!|\{|env|exec|command|sudo|nohup)$|\w+=', rest[0]):
            m = re.fullmatch(r'([A-Za-z_]\w*)=(.*)', rest[0], re.S)
            if m and len(rest) == 1:  # an assignment of the shell, not of one command
                if '$' in m[2] or '`' in m[2]:
                    self.known.pop(m[1], None)
                else:
                    self.known[m[1]] = m[2]
            rest.pop(0)
        if rest[:1] in (['for'], ['read'], ['export'], ['local'], ['declare']):
            for w in rest[1:]:
                m = re.fullmatch(r'([A-Za-z_]\w*)(?:=(.*))?', w, re.S)
                if m and m[2] and '$' not in m[2]:
                    self.known[m[1]] = m[2]
                elif m:
                    self.known.pop(m[1], None)
                if rest[0] == 'for':
                    break
        name = rest[0].rsplit('/', 1)[-1] if rest else ''
        for i, w in enumerate(rest[:-1]):  # also behind a wrapper: timeout 60 bash -c '...'
            if w.rsplit('/', 1)[-1] in SHELLS and re.fullmatch(r'-\w*c', rest[i + 1]) and len(rest) > i + 2:
                self.inner(rest[i + 2])
        if name == 'eval':
            self.inner(' '.join(rest[1:]), False)
        self.emit(words, after, sub)
        if name in ('cd', 'pushd') and after != '|':
            self.where = self.place(next((w for w in rest[1:] if not re.fullmatch(r'-[LPe]*|--', w)), '~'))

    def read(self, s, sub=False):
        s = s.replace('\\\n', ' ')
        words, plain, word, raw, i = [], [], None, None, 0  # word: masked, for the patterns; raw: as the shell sees it
        docs, pending = [], []
        depth = []

        def push():
            nonlocal word, raw
            if word is not None:
                words.append(word)
                plain.append(raw)
            word = raw = None

        def add(shown, real=None):
            nonlocal word, raw
            word, raw = (word or '') + shown, (raw or '') + (shown if real is None else real)

        def end(after):
            nonlocal words, plain, docs
            push()
            self.finish(words, plain, after, sub or bool(depth), docs)
            words, plain, docs = [], [], []

        while i < len(s):
            c = s[i]
            if c == '\\':
                add(s[i + 1:i + 2], s[i + 1:i + 2])
                i += 2
            elif c == "'" or s[i:i + 2] == "$'":
                start = i + (2 if c == '$' else 1)
                j = start
                while j < len(s) and s[j] != "'":
                    j += 2 if c == '$' and s[j] == '\\' else 1
                if j >= len(s):
                    raise Unreadable("a ' is not closed")
                add(masked(s[start:j]), s[start:j])
                i = j + 1
            elif c == '"':
                shown, real, i = '', '', i + 1
                while i < len(s) and s[i] != '"':
                    if s[i] == '\\' and s[i + 1:i + 2] in ('"', '\\', '$', '`'):
                        shown, real, i = shown + masked(s[i + 1]), real + s[i + 1], i + 2
                    elif s[i] == '$':
                        value, i = self.dollar(s, i, True)
                        shown, real = shown + value, real + value
                    elif s[i] == '`':
                        j = s.find('`', i + 1)
                        if j < 0:
                            raise Unreadable('a ` is not closed')
                        self.inner(s[i + 1:j])
                        shown, real, i = shown + '$()', real + '$()', j + 1
                    else:
                        shown, real, i = shown + masked(s[i]), real + s[i], i + 1
                if i >= len(s):
                    raise Unreadable('a " is not closed')
                add(shown, real)
                i += 1
            elif c == '$':
                value, i = self.dollar(s, i, False)
                add(value)
            elif c == '`':
                j = s.find('`', i + 1)
                if j < 0:
                    raise Unreadable('a ` is not closed')
                self.inner(s[i + 1:j])
                add('$()')
                i = j + 1
            elif c == '#' and word is None:
                j = s.find('\n', i)
                i = len(s) if j < 0 else j
            elif s[i:i + 2] == '<<' and s[i:i + 3] != '<<<':
                m = HEREDOC.match(s, i)
                if not m:
                    raise Unreadable('a heredoc without its end')
                push()
                pending.append((m[2] or m[3] or m[4], bool(m[1]), not m[4] or '\\' in m[0]))
                i = m.end()
            elif c in '<>':
                if word is not None and not re.fullmatch(r'\d', word):
                    push()
                if s[i:i + 2] in ('<(', '>('):
                    j = closing(s, i + 2, ')')
                    self.inner(s[i + 2:j])
                    add('/dev/fd/63')
                    i = j + 1
                    continue
                m = re.match(r'<<<|>>|>\||<>|[<>]&?', s[i:])
                add(m[0])
                i += m.end()
                if s[i - 1] != '&':  # "> path" stays apart, "2>&1" together
                    push()
            elif c == '&' and s[i:i + 2] == '&>':
                push()
                add('>')
                push()
                i += 3 if s[i:i + 3] == '&>>' else 2
            elif c in ';&|\n':
                m = re.match(r'\|&|\|\||&&|;;|[;&|\n]', s[i:])
                i += m.end()
                if c == '\n' and pending:
                    for stop, tabs, quoted in pending:
                        body, i = skip_heredoc(s, i, stop, tabs)
                        docs.append((body, quoted))
                    pending = []
                    end(';')
                elif pending:
                    # The heredoc's text comes after this line: it belongs to the command that ends here.
                    j = s.find('\n', i)
                    if j < 0:
                        raise Unreadable('a heredoc does not end')
                    s, i = self.lift(s, i, j, pending, docs)
                    pending = []
                    end('|' if m[0] in ('|', '|&') else ';')
                else:
                    end('|' if m[0] in ('|', '|&') else ';')
            elif c == '(':
                if word is not None and re.fullmatch(r'\w+=|.*\]?\+?=', word):  # an array
                    j = closing(s, i + 1, ')')
                    add('$()')
                    i = j + 1
                    continue
                if (m := re.match(r'\(\s*\)', s[i:])) and len(words) + (word is not None) == 1:  # name() { ...; }
                    push()
                    words, plain = ['function', *words], ['function', *plain]
                    end(';')
                    i += m.end()
                    continue
                end(';')
                depth.append((dict(self.known), self.where))
                i += 1
            elif c == ')':
                end(';')
                if depth:
                    self.known, self.where = depth.pop()
                i += 1
            elif c.isspace():
                push()
                i += 1
            else:
                add(c)
                i += 1
        if pending:
            raise Unreadable('a heredoc does not end')
        end(';')

    @staticmethod
    def lift(s, i, j, pending, docs):
        """Takes the text of the heredocs that starts after s[j] out of s."""
        k = j + 1
        for stop, tabs, quoted in pending:
            body, k = skip_heredoc(s, k, stop, tabs)
            docs.append((body, quoted))
        return s[:j + 1] + s[k:], i


def main():
    if sys.argv[1:] == ['--zsh']:
        try:
            print(zsh_only(sys.stdin.read().replace('\r', '')))
        except Unreadable:
            pass
        return
    reader = Reader(sys.argv[1:])
    try:
        reader.read(sys.stdin.read().replace('\r', ''))
    except (Unreadable, RecursionError) as error:
        print(error, file=sys.stderr)
        sys.exit(3)
    text = ''.join(part + ('' if n == len(reader.out) - 1 else f'{after} ') for n, (part, after) in enumerate(reader.out))
    sys.stdout.write(text.replace('\n', ' '))


if __name__ == '__main__':
    main()

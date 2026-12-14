#!/usr/bin/env bash
# AES — No comment line goes past the project's width (2.8.0, standard/05 §13). AES-owned.
#
# Formatters wrap code but, in most stacks, not comments (rustfmt's comment_width is nightly-only; Prettier
# leaves comments as they are). A rule about the code itself belongs in the linter, so the adapter's
# stack_validate calls this and `bash ci/validate.sh` catches a long comment on the role's machine, before CI
# (aes-todo FL-023: a 103-column comment cost a FAIL cycle, because only a .verify measured it).
#
# A line counts if it holds a comment (`//`, `/* */` and its inner lines, `#`, `--`), also one at the end of a
# line of code; its width is in characters, not bytes. Code lines without a comment are the formatter's.
# Comment markers by extension; a file of another extension is ignored.
#
# Usage, from the adapter:  bash ci/aes-comment-width.sh <max> <path>...   (tracked files under each path)
#   bash ci/aes-comment-width.sh 100 src/server/src src/web/src
# Exit 1 with the lines that go past it.
set -uo pipefail
max=${1:?Usage: aes-comment-width.sh <max> <path>...}; shift
(( $# )) || { echo "Usage: aes-comment-width.sh <max> <path>..." >&2; exit 2; }
cd "$(git rev-parse --show-toplevel)" || exit 2
mapfile -t files < <(git ls-files -- "$@" | grep -E '\.(rs|ts|tsx|js|jsx|mjs|cjs|cs|java|kt|kts|go|swift|c|h|cc|cpp|hpp|scala|dart|php|css|scss|less|py|rb|sh|bash|ps1|sql|lua|ex|exs|toml|ya?ml)$')
(( ${#files[@]} )) || { echo "aes-comment-width: no files under $*"; exit 0; }
MAX=$max perl -CSD -ne '
  BEGIN { $max = $ENV{MAX}; $bad = 0 }
  if ($ARGV ne $file) { $file = $ARGV; $block = 0;
    ($ext) = $file =~ /\.([^.]+)$/;
    $slash = $ext =~ /^(rs|ts|tsx|js|jsx|mjs|cjs|cs|java|kt|kts|go|swift|c|h|cc|cpp|hpp|scala|dart|php|css|scss|less)$/;
    $hash  = $ext =~ /^(py|rb|sh|bash|ps1|ex|exs|toml|ya?ml|php)$/;
    $dash  = $ext =~ /^(sql|lua)$/;
  }
  chomp; s/\r$//;
  $comment = $block;
  if (!$block) {
    $q = ""; @c = split //;
    for ($i = 0; $i < @c; $i++) {
      if ($q) { if ($c[$i] eq "\\") { $i++; next } $q = "" if $c[$i] eq $q; next }
      if ($c[$i] eq "\"" || ($c[$i] eq "\x27" && !($ext eq "rs"))) { $q = $c[$i]; next }
      if ($slash && $c[$i] eq "/" && ($c[$i+1] // "") =~ m{[/*]}) {
        $comment = 1; $block = 1 if $c[$i+1] eq "*" && index($_, "*/", $i + 2) < 0; last }
      if ($hash && $c[$i] eq "#") { $comment = 1; last }
      if ($dash && $c[$i] eq "-" && ($c[$i+1] // "") eq "-") { $comment = 1; last }
    }
  } elsif (index($_, "*/") >= 0) { $block = 0 }
  if ($comment && length($_) > $max) { print "$ARGV:$.: a comment of ", length($_), " columns (max $max)\n"; $bad = 1 }
  close ARGV if eof;
  END { exit $bad }
' "${files[@]}"
rc=$?
if (( rc )); then echo "FAIL [comment width] Wrap these comments at $max columns (the formatter does not do it)."; exit 1; fi
echo "aes-comment-width: no comment of ${#files[@]} files goes past $max columns."

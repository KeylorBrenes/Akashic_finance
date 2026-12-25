#!/usr/bin/env bash
# AES — The map of the code (10 §5, 2.25.0): what a file contains, where a symbol is and who uses it, without
# opening whole files. Graphify, at a fixed version, extracts the graph with tree-sitter: locally, without a model.
#
# Usage:
#   aes-map.sh file <path>…     what each file declares, with its lines and signatures. Then read only the lines you need
#   aes-map.sh symbol <name>…   where it is declared, and every place that names it, with the function it is in
#   aes-map.sh find <word>…     the symbols and files whose names have those words, the best first
#   aes-map.sh install          installs AES_GRAPHIFY_VERSION once per machine and platform (Python 3.10+ and pip)
#   aes-map.sh version
#
# The graph is this checkout's, uncommitted changes included: each call updates it first (about a second). It lives
# in the checkout's git directory, so nothing is added to the project, each worktree has its own, and it goes away
# with it. No git hook, no process left alive. The graph does not resolve every call (a method called through a
# variable in another crate, Akashic_finance), so "symbol" adds an exact text search: its list of uses is complete.
# Without Graphify it answers by text only, and says so. It counts its calls in <git dir>/aes-map-uses.
set -euo pipefail

root=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
here=$(cd "$(dirname "$0")" && pwd)
given=${AES_GRAPHIFY_VERSION:-}
# shellcheck disable=SC1091
[[ -f "$root/.claude/aes.env" ]] && source "$root/.claude/aes.env"
version=${given:-${AES_GRAPHIFY_VERSION:-0.9.92}}
# shellcheck disable=SC1091  # aes-machine.sh, next to this script
source "$here/aes-machine.sh"
venv="$(aes_tools_dir)/graphify-$version"

bin() {
  local b
  for b in "$venv/bin/graphify" "$venv/Scripts/graphify.exe"; do [[ -f "$b" ]] && { printf '%s' "$b"; return 0; }; done
  return 1
}
install() {
  bin >/dev/null && return 0
  [[ "${AES_MAP_INSTALL:-1}" == 1 ]] || return 1
  local py="" c pip
  for c in python3 python "py -3"; do
    if $c -c 'import sys; sys.exit(sys.version_info < (3, 10))' 2>/dev/null; then py=$c; break; fi
  done
  [[ -n "$py" ]] || { echo "AES map: Python 3.10 or newer is missing from the PATH." >&2; return 1; }
  echo "AES map: installing graphifyy $version in $venv (once)…" >&2
  mkdir -p "$(dirname "$venv")"
  $py -m venv "$venv" >&2 || return 1
  pip="$venv/bin/pip"; [[ -f "$pip" ]] || pip="$venv/Scripts/pip.exe"
  "$pip" install --quiet --disable-pip-version-check "graphifyy[sql]==$version" >&2 || { rm -rf "$venv"; return 1; }
  bin >/dev/null
}
# No key of a model provider reaches it, and it keeps no log of the questions: nothing leaves the machine.
graphify() {
  env -u ANTHROPIC_API_KEY -u OPENAI_API_KEY -u GEMINI_API_KEY -u GOOGLE_API_KEY -u DEEPSEEK_API_KEY -u GRAPHIFY_API_KEY \
    GRAPHIFY_OUT="$out" GRAPHIFY_QUERY_LOG_DISABLE=1 GRAPHIFY_NO_TIPS=1 "$(bin)" "$@"
}

# What the graph depends on: the version, the commit and what is not committed.
fingerprint() {
  { echo "$version"; git rev-parse HEAD; git diff HEAD --binary
    git ls-files -z --others --exclude-standard | xargs -0 -r git hash-object --; git ls-files --others --exclude-standard
  } 2>/dev/null | git hash-object --stdin
}
fresh() { [[ -f "$out/graph.json" && "$(cat "$out/state" 2>/dev/null)" == "$want" ]]; }
update() {
  want=$(fingerprint); fresh && return 0
  local waited=0
  until mkdir "$out/lock" 2>/dev/null; do
    # The lock of a run that was killed: an update takes seconds.
    [[ -n "$(find "$out/lock" -maxdepth 0 -mmin +2 2>/dev/null)" ]] && { rmdir "$out/lock" 2>/dev/null || true; continue; }
    (( waited++ < 300 )) || return 1
    sleep 0.2
  done
  trap 'rmdir "$out/lock" 2>/dev/null || true' EXIT
  fresh && return 0
  # The product's code. AES's own files, the documents and the specifications are not it.
  echo '{"excludes": [".claude/", ".agents/", ".codex/", ".opencode/", ".opencodereview/", ".github/", ".aes/", "docs/", "specs/", "*.md", "opencode.json"]}' \
    > "$out/.graphify_build.json"
  graphify update . --no-cluster > "$out/log" 2>&1 && echo "$want" > "$out/state"
}

cmd="${1:-}"; shift || true
case "$cmd" in
  install) install || exit 1; bin; echo ;;
  version) install && "$(bin)" --version ;;
  file|symbol|find)
    (( $# )) || { echo "Usage: aes-map.sh $cmd <$([[ $cmd == file ]] && echo path || echo name)>…" >&2; exit 2; }
    prefix=$(git rev-parse --show-prefix)
    cd "$(git rev-parse --show-toplevel)"
    out="$(git rev-parse --absolute-git-dir)/aes-map"
    # A sandbox may keep the git directory read-only.
    mkdir -p "$out" 2>/dev/null && [[ -w "$out" ]] || { out="${TMPDIR:-/tmp}/aes-map-$(git rev-parse --show-toplevel | git hash-object --stdin)"; mkdir -p "$out"; }
    graph="$out/graph.json"
    if ! install; then graph=""; echo "AES map: without Graphify, by text only (bash .claude/scripts/aes-map.sh install)." >&2
    elif ! update; then graph=""; echo "AES map: the graph could not be updated, by text only: $(tail -n 1 "$out/log" 2>/dev/null)" >&2; fi
    AES_MAP_PREFIX="$prefix" node "$here/aes-map.mjs" "$graph" "$cmd" "$@"
    ;;
  *) sed -n '2,19p' "$0" >&2; exit 2 ;;
esac

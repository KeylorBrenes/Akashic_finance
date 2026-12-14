#!/usr/bin/env bash
# AES — Updates THIS project to the latest version of AES (or --to X.Y.Z), step by step (2.6).
#
# It downloads AES at that version (git, into ~/.cache/aes/) and runs its updater on this project. The
# updater does not touch your checkout: it prepares a T0 PR in a worktree, merges the seeds you adapted
# with AES's changes, runs the version migrations and the checks, and tells you, point by point, what
# needs a person and how to do it. Same options as AES's scripts/aes-update.sh:
#   --to <version>  --check  --no-pr  --force  --no-agent  --aes <copy of AES>  --repo <url>
# Usage: bash .claude/scripts/aes-update.sh [--check]
set -uo pipefail
repo_url=${AES_REPO_URL:-https://github.com/KeylorBrenes/AES---Agent-Method.git}
root=$(git rev-parse --show-toplevel) || exit 2
args=(); to=""; aes=""
while (( $# )); do
  case "$1" in
    --to) to=${2#v}; args+=("$1" "$2"); shift ;;
    --repo) repo_url=$2; args+=("$1" "$2"); shift ;;
    --aes) aes=$2; args+=("$1" "$2"); shift ;;
    *) args+=("$1") ;;
  esac
  shift
done

if [[ -n "$aes" ]]; then
  exec bash "$aes/scripts/aes-update.sh" "${args[@]}" "$root"
fi
# The updater itself comes from the target version, so a fix to the updater applies from its own version on.
to=${to:-$(git ls-remote --tags --refs "$repo_url" 'v*' 2>/dev/null | sed 's#.*refs/tags/v##' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n1)}
[[ -n "$to" ]] || { echo "✗ the latest version of AES could not be read from $repo_url (network, or --repo)." >&2; exit 1; }
cache=${XDG_CACHE_HOME:-$HOME/.cache}/aes/v$to
# Reused only while the tag points to the same commit (2.6.4: a tag moved after a mistake left a stale copy).
want=$(git ls-remote "$repo_url" "refs/tags/v$to^{}" 2>/dev/null | cut -f1)
[[ -n "$want" ]] || want=$(git ls-remote "$repo_url" "refs/tags/v$to" 2>/dev/null | cut -f1)
have=$(git -C "$cache" rev-parse HEAD 2>/dev/null || true)
if [[ ! -f "$cache/scripts/aes-update.sh" || ( -n "$want" && "$want" != "$have" ) ]]; then
  rm -rf "$cache"; mkdir -p "$(dirname "$cache")"
  git clone -q --depth 1 --branch "v$to" "$repo_url" "$cache" 2>/dev/null \
    || { echo "✗ AES v$to could not be downloaded from $repo_url." >&2; exit 1; }
fi
[[ -f "$cache/scripts/aes-update.sh" ]] || { echo "✗ AES v$to has no updater (it exists since 2.6.0): update it once with install-aes.sh --upgrade." >&2; exit 1; }
exec bash "$cache/scripts/aes-update.sh" --to "$to" "${args[@]}" "$root"

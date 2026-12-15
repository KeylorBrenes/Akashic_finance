#!/usr/bin/env bash
# AES — Each role's own checkout (standard/06 §10) with git worktree.
#
# The main checkout always stays on `dev`. Each work branch is opened in its own
# worktree, in .aes/worktrees/<branch with / changed to -> (2.4; before, .claude/worktrees/, where the
# desktop app takes a folder for another session's worktree and denies writing in it). A branch can only be in one
# worktree at a time (a git rule): close yours before delegating on the same branch.
#
# Usage:
#   aes-wt.sh open <branch> [<base>]   creates the worktree (and the branch from <base>, origin/dev by default,
#                                      if it does not exist) and prints its path
#   aes-wt.sh close <branch>           removes it if it is clean (the commits stay on the branch)
#   aes-wt.sh path <branch>            prints the path (whether it exists or not)
#   aes-wt.sh run <branch> -- <cmd…>   opens, runs <cmd> inside and closes
#   aes-wt.sh delegate <branch>        prepares the delegation: the next subagent with
#                                      `isolation: worktree` will work on <branch> (read by worktree-create.sh)
#   aes-wt.sh deps <branch>            installs the dependencies in the worktree (also `open --deps`)
#
# The orchestrator never uses a worktree as its working directory (a hook blocks `cd`): on Windows `close`
# cannot remove a folder some process has as its current directory (it says so; the next `open` cleans it).
#
# 2.3 (aes-todo FL-019): `open` never returns a folder that is not a real worktree of this repository.
# On Windows, `git worktree remove` can leave a folder half-deleted (target/, node_modules/ and no .git);
# `git -C` on it falls back to the main checkout. Such a folder is pruned and removed, or the command stops.
# Dependencies (FL-013): a new worktree has no node_modules. `open --deps` (what aes-oc.sh and the
# subagents' worktree hook use) runs, in each folder with a tracked package-lock.json, `npm ci
# --prefer-offline` (from the local cache, fast after the first time). AES_WT_DEPS in aes.env replaces it
# with the project's own command, run at the worktree's root; AES_WT_DEPS=none turns it off.
set -euo pipefail

main_root() {  # root of the main checkout, even when called from a worktree
  local common
  common=$(git rev-parse --path-format=absolute --git-common-dir)
  dirname "$common"
}
root=$(main_root)
wt_dir="$root/.aes/worktrees"
legacy_dir="$root/.claude/worktrees"   # worktrees opened before 2.4: still found and closed
wt_path() {
  local name=${1//\//-}
  if [[ ! -d "$wt_dir/$name" && -e "$legacy_dir/$name/.git" ]]; then printf '%s/%s' "$legacy_dir" "$name"
  else printf '%s/%s' "$wt_dir" "$name"; fi
}
# shellcheck disable=SC1091
[[ -f "$root/.claude/aes.env" ]] && source "$root/.claude/aes.env"

# Is <path> a real worktree of this repository (not a leftover folder that git would resolve to the
# main checkout)?
is_worktree() {
  local path="$1" top
  [[ -e "$path/.git" ]] || return 1
  top=$(git -C "$path" rev-parse --path-format=absolute --show-toplevel 2>/dev/null) || return 1
  [[ "$top" != "$root" ]] || return 1
  git -C "$root" worktree list --porcelain | grep -qxF "worktree $top"
}

# Removes a folder, also on Windows where long paths or a file in use make `rm` fail.
remove_dir() {
  local path="$1" stale
  for _ in 1 2 3; do [[ -d "$path" ]] || return 0; rm -rf "${path:?}" 2>/dev/null || sleep 1; done
  [[ -d "$path" ]] || return 0
  if command -v cmd.exe >/dev/null 2>&1; then
    cmd.exe //c "rmdir /s /q \"$(cygpath -w "$path" 2>/dev/null || echo "$path")\"" >/dev/null 2>&1 || true
  fi
  [[ -d "$path" ]] || return 0
  # Last resort: move it aside, so the branch's path is free; it is deleted the next time.
  stale="$wt_dir/.stale-$(basename "$path")-$(date +%s)"
  mv "$path" "$stale" 2>/dev/null && { echo "AES: $path could not be deleted; moved to $stale (delete it when no process uses it)." >&2; return 0; }
  return 1
}

# Leftover folder at the branch's path: prune git's record and remove it.
clean_leftover() {
  local path="$1"
  [[ -d "$path" ]] || return 0
  is_worktree "$path" && return 0
  echo "AES: $path is not a real worktree (a leftover of an interrupted removal); cleaning it." >&2
  git -C "$root" worktree prune
  remove_dir "$path" || { echo "AES: the leftover folder $path could not be removed. Close the programs that use it (terminal, editor, antivirus) and run: rm -rf \"$path\"" >&2; return 1; }
}

install_deps() {
  local path="$1" lock dir
  case "${AES_WT_DEPS:-}" in
    none) return 0 ;;
    "") ;;
    *) (cd "$path" && bash -c "$AES_WT_DEPS") >&2 || { echo "AES: the dependencies command (AES_WT_DEPS) failed in $path." >&2; return 1; }
       return 0 ;;
  esac
  command -v npm >/dev/null || return 0
  while IFS= read -r lock; do
    dir=$(dirname "$lock")
    [[ -d "$path/$dir/node_modules" ]] && continue
    echo "AES: npm ci in $dir…" >&2
    npm ci --prefix "$path/$dir" --prefer-offline --no-audit --no-fund --loglevel=error >&2 \
      || { echo "AES: npm ci failed in $path/$dir." >&2; return 1; }
  done < <(git -C "$path" ls-files -- '*package-lock.json' | grep -v '/node_modules/' || true)
}

# Unversioned local files the role needs (06 §10). Add your project's here.
AES_WT_LOCAL_FILES=(.claude/settings.local.json)
copy_local_files() {
  local dest="$1" f
  for f in "${AES_WT_LOCAL_FILES[@]}"; do
    [[ -f "$root/$f" ]] && { mkdir -p "$dest/$(dirname "$f")"; cp "$root/$f" "$dest/$f"; }
  done
  return 0
}

cmd="${1:-}"; branch="${2:-}"
case "$cmd" in
  open)
    [[ -n "$branch" ]] || { echo "Usage: aes-wt.sh open <branch> [--deps] [<base>]" >&2; exit 2; }
    deps=0; [[ "${3:-}" == --deps ]] && { deps=1; set -- "$1" "$2" "${@:4}"; }
    base="${3:-origin/dev}"
    path=$(wt_path "$branch")
    clean_leftover "$path"
    if [[ -d "$path" ]]; then
      (( deps )) && install_deps "$path"
      echo "$path"; exit 0
    fi
    mkdir -p "$wt_dir"
    git -C "$root" fetch -q origin 2>/dev/null || true
    if git -C "$root" show-ref --verify --quiet "refs/heads/$branch"; then
      git -C "$root" worktree add -q "$path" "$branch" >&2
    elif git -C "$root" show-ref --verify --quiet "refs/remotes/origin/$branch"; then
      git -C "$root" worktree add -q --track -b "$branch" "$path" "origin/$branch" >&2
    else
      git -C "$root" worktree add -q --no-track -b "$branch" "$path" "$base" >&2
      # The branch it came from is its base for the gates (aes-base.sh, 2.4): a task opened from
      # qa/<ID> is compared with qa/<ID>, not with origin/dev (aes-todo CH-002, P3).
      [[ "$base" == origin/dev ]] || git -C "$root" config "branch.$branch.aesbase" "$base"
    fi
    copy_local_files "$path"
    is_worktree "$path" || { echo "AES: git did not create a worktree at $path." >&2; exit 1; }
    (( deps )) && install_deps "$path"
    echo "$path"
    ;;
  deps)
    path=$(wt_path "$branch")
    is_worktree "$path" || { echo "AES: $branch is not open (aes-wt.sh open $branch)." >&2; exit 1; }
    install_deps "$path"
    ;;
  close)
    [[ -n "$branch" ]] || { echo "Usage: aes-wt.sh close <branch>" >&2; exit 2; }
    path=$(wt_path "$branch")
    [[ -d "$path" ]] || { git -C "$root" worktree prune; exit 0; }
    if ! is_worktree "$path"; then clean_leftover "$path"; exit $?; fi
    for f in "${AES_WT_LOCAL_FILES[@]}"; do rm -f "${path:?}/$f"; done   # local copies, in .gitignore
    if [[ -n "$(git -C "$path" status --porcelain)" ]]; then
      echo "AES: $path has uncommitted changes; it is not removed. Review them before closing." >&2
      copy_local_files "$path"; exit 1
    fi
    # The worktree is clean (checked above): if git cannot delete its files (Windows: "Invalid
    # argument", long paths in target/ or node_modules/), the folder is removed here and git's record pruned.
    git -C "$root" worktree remove --force "$path" 2>/dev/null || true
    remove_dir "$path" || true
    git -C "$root" worktree prune
    if [[ -d "$path" ]]; then
      echo "AES: git closed the worktree, but the folder $path is still there (on Windows, a process or a terminal has its current directory inside it). The next 'open' cleans it; or: rm -rf \"$path\"" >&2
    fi
    ;;
  path)
    wt_path "$branch"; echo
    ;;
  run)
    [[ -n "$branch" && "${3:-}" == "--" ]] || { echo "Usage: aes-wt.sh run <branch> -- <cmd…>" >&2; exit 2; }
    shift 3
    # It closes the worktree only if it opened it (2.6.3): one the orchestrator had open, with its work in
    # progress, stays open (aes-todo CH-009).
    was_open=0
    clean_leftover "$(wt_path "$branch")"
    [[ -d "$(wt_path "$branch")" ]] && was_open=1
    path=$("$0" open "$branch")
    status=0
    (cd "$path" && "$@") || status=$?
    if (( ! was_open )); then "$0" close "$branch" || status=1; fi
    exit $status
    ;;
  delegate)
    [[ -n "$branch" ]] || { echo "Usage: aes-wt.sh delegate <branch>" >&2; exit 2; }
    clean_leftover "$(wt_path "$branch")"
    # A train's worktree holds a merge in progress (aes-train.sh, 2.18.0): the role works in it as it is.
    if [[ -d "$(wt_path "$branch")" && "$branch" != train/* ]]; then
      echo "AES: the branch $branch is already open in $(wt_path "$branch"). Close it (aes-wt.sh close) before delegating." >&2
      exit 1
    fi
    git -C "$root" show-ref --verify --quiet "refs/heads/$branch" || {
      echo "AES: the branch $branch does not exist yet. Create it with aes-wt.sh open and close it, or with git branch." >&2; exit 1; }
    # A task branch whose plan is older than dev's: the role would read the old note or .scope (aes-todo
    # US-008: an amendment merged, the branch was not brought up to date, the same BLOCKED twice; 2.11.0).
    if [[ "$branch" =~ ^task/([A-Z]+-[0-9]+)/ ]]; then
      sid=${BASH_REMATCH[1]}
      git -C "$root" fetch -q origin dev 2>/dev/null || true
      if ! git -C "$root" diff --quiet "$branch" origin/dev -- "specs/$sid/" 2>/dev/null; then
        echo "AES: $branch has an older specs/$sid/ than origin/dev (an amendment merged after it was created)." >&2
        echo "     Bring dev in first: bash .claude/scripts/aes-sync.sh $branch" >&2
        exit 1
      fi
    fi
    mkdir -p "$root/.aes"
    printf '%s\n' "$branch" > "$root/.aes/next-branch"
    echo "Delegation prepared: the next subagent will work on $branch."
    ;;
  *)
    echo "Usage: aes-wt.sh open|close|path|run|delegate|deps <branch> …" >&2; exit 2 ;;
esac

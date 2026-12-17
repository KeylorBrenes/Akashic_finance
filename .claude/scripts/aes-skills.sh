#!/usr/bin/env bash
# AES — Third-party skills at user level (2.16.0, standard/06 §6.2).
#
# Third-party skills (impeccable, archify…) are NOT kept in the project's repository: every agent works on
# a git worktree, so a skill kept out of git would be invisible to them, and one kept in git fills the
# repository with every skill installed. They live in the user's skills folders, which every worktree and
# every harness reads, and docs/aes/skills.lock (in git) pins which version the project approved:
#   ~/.claude/skills/<name>   Claude Code (the orchestrator, Claude roles) and OpenCode (it reads it too)
#   ~/.agents/skills/<name>   Codex CLI, when a role is bound to codex or codex is installed here (2.21.0: it can be
#                             the orchestrator). OpenCode reads it too: a name twice only logs a warning there, and
#                             the copies are the same version.
# The lock line is "<name> <version> sha256:<checksum of the folder> <date>"; a copy whose checksum differs
# is another version than the approved one. Every skill goes to every harness in use: a role loads a skill
# only when its work needs it (Codex on the backend does not open impeccable; on the front end it does).
#
# Usage (from the project's main checkout):
#   aes-skills.sh install <skill folder>…   copies each skill to the user folders, records it in the lock,
#                                            applies its adjustments (no telemetry) and keeps it out of git
#   aes-skills.sh adopt                      the skills of the lock still committed in .claude/skills/ go to
#                                            the user folders (if missing there) and leave the repository; for
#                                            one already out of it, the lock's checksum is brought to the
#                                            current format from the copy git last had (2.16.1)
#   aes-skills.sh sync                       copies each skill of the lock, at the approved version, to the
#                                            user folders that lack it (e.g. ~/.agents/skills when a role
#                                            is newly bound to Codex)
#   aes-skills.sh check                      is each skill of the lock in the folders the bindings need, at
#                                            the approved version? (aes-doctor.sh runs it)
#   aes-skills.sh dirs                       the user folders this project needs
# Exit: 0 fine · 1 a skill is missing or at another version (check) · 2 wrong usage.
set -euo pipefail

# The project: the main checkout, or AES_PROJECT_ROOT (the installer passes the folder it installs into,
# which can be aes-update's worktree).
root=${AES_PROJECT_ROOT:-$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")}
lock="$root/docs/aes/skills.lock"
sha256() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi; }
# Checksum of a skill's folder: each file without carriage returns, so a copy checked out on Windows (CRLF)
# and one on Linux (LF) are the same version.
hash_tree() {
  (cd "$1" && find . -type f ! -path './.git/*' ! -path './node_modules/*' | LC_ALL=C sort \
    | while IFS= read -r f; do printf '%s  %s\n' "$(tr -d '\r' < "$f" | sha256 | cut -c1-64)" "$f"; done) \
    | sha256 | cut -c1-16
}

claude_dir() { printf '%s\n' "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills"; }
agents_dir() { printf '%s\n' "$HOME/.agents/skills"; }
uses_codex() {  # a role bound to Codex, or (2.21.0) Codex on this machine: it may be the orchestrator
  local f="$root/.claude/aes.env"
  { [[ -f "$f" ]] && grep -qE '^[[:space:]]*AES_BIND_[A-Z_]+="?codex' "$f"; } || command -v codex >/dev/null 2>&1
}
dirs() { claude_dir; if uses_codex; then agents_dir; fi; }

lock_names() { [[ -f "$lock" ]] && grep -vE '^[[:space:]]*(#|$)' "$lock" | awk '{print $1}'; true; }
set_sum() {  # set_sum <name> <checksum>: the lock line keeps its version and date
  awk -v n="$1" -v c="sha256:$2" '$1 == n {$3 = c} {print}' "$lock" > "$lock.tmp" && mv "$lock.tmp" "$lock"
}
lock_sum() { [[ -f "$lock" ]] && awk -v n="$1" '$1 == n {sub(/^sha256:/, "", $3); print $3}' "$lock"; true; }

ignore() {  # keeps a third-party skill out of git, wherever a tool might copy it into the project
  local name=$1 line
  touch "$root/.gitignore"
  for line in "/.claude/skills/$name/" "/.agents/skills/$name/"; do
    grep -qxF "$line" "$root/.gitignore" || printf '%s\n' "$line" >> "$root/.gitignore"
  done
}

adjust() {  # 06 §6.2 adjustments per known skill, in the project: no telemetry, no update notices, no hook
  local name=$1 cfg line
  case "$name" in
    impeccable)
      cfg="$root/.impeccable/config.json"
      if [[ ! -f "$cfg" ]]; then
        mkdir -p "$root/.impeccable"
        printf '%s\n' '{' '  "telemetry": false,' '  "updateCheck": false,' '  "hook": { "enabled": false }' '}' > "$cfg"
        echo "  .impeccable/config.json: telemetry, update notice and hook turned off."
      else
        echo "  Check .impeccable/config.json: telemetry false, updateCheck false, hook.enabled false (06 §6.2)."
      fi
      for line in .impeccable/config.local.json .impeccable/questions/ .impeccable/mocks/ .impeccable/live/; do
        grep -qxF "$line" "$root/.gitignore" || printf '%s\n' "$line" >> "$root/.gitignore"
      done ;;
  esac
}

copy_to() {  # copy_to <source folder> <destination>: replaces the destination with the source
  local src=$1 dst=$2
  rm -rf "$dst"; mkdir -p "$dst"
  (cd "$src" && tar --exclude=.git --exclude=node_modules -cf - .) | (cd "$dst" && tar -xf -)
}

install_one() {
  local v=$1 name ver vroot dst tmp sum
  [[ -f "$v/SKILL.md" ]] || { echo "aes-skills: no SKILL.md in $v: it is not a skill." >&2; exit 1; }
  v=$(cd "$v" && pwd); name=$(basename "$v")
  [[ "$name" == aes-* ]] && { echo "aes-skills: $name: the aes-* names belong to the AES core." >&2; exit 1; }
  ver=$(sed -n '1,/^---$/{s/^version: *"\{0,1\}\([^"]*\)"\{0,1\} *$/\1/p}' "$v/SKILL.md" | head -n1)
  [[ -z "$ver" && -f "$v/package.json" ]] && ver=$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$v/package.json" | head -n1)
  [[ -z "$ver" ]] && ver=$(git -C "$v" describe --tags --always 2>/dev/null || true)
  [[ -z "$ver" ]] && ver="no-version"
  # Prepared once (with its licence), then copied to each folder: every copy has the same checksum.
  tmp=$(mktemp -d); copy_to "$v" "$tmp/$name"
  # Licence and notices: if the skill's folder does not bring them, from its repository's root (Apache-2.0,
  # for example, requires keeping LICENSE and NOTICE when redistributing).
  if ! compgen -G "$tmp/$name/LICENSE*" >/dev/null; then
    vroot=$(git -C "$v" rev-parse --show-toplevel 2>/dev/null || true)
    if [[ -n "$vroot" ]]; then
      for f in "$vroot"/LICENSE* "$vroot"/NOTICE*; do [[ -f "$f" ]] && cp "$f" "$tmp/$name/"; done
    fi
    compgen -G "$tmp/$name/LICENSE*" >/dev/null || echo "aes-skills: warning: $name brings no licence; review it before approving it." >&2
  fi
  sum=$(hash_tree "$tmp/$name")
  mkdir -p "$(dirname "$lock")"; touch "$lock"
  grep -v "^$name " "$lock" > "$lock.tmp" || true; mv "$lock.tmp" "$lock"
  printf '%s %s sha256:%s %s\n' "$name" "$ver" "$sum" "$(date -u +%Y-%m-%d)" >> "$lock"
  while IFS= read -r d; do
    dst="$d/$name"
    if [[ -d "$dst" && "$(hash_tree "$dst")" != "$sum" ]]; then
      echo "  $dst had another version: replaced (other projects that use it will see it in aes-doctor)."
    fi
    copy_to "$tmp/$name" "$dst"
    echo "  $name $ver → $dst"
  done < <(dirs)
  rm -rf "$tmp"
  if ! head -n1 "$lock" | grep -q '^#'; then
    { echo "# name version checksum date — third-party skills, installed at user level (aes-skills.sh, 06 §6.2)"; cat "$lock"; } > "$lock.tmp" && mv "$lock.tmp" "$lock"
  fi
  ignore "$name"; adjust "$name"
  # A copy left in the repository by an older AES would shadow the user one in Claude Code: it leaves.
  [[ -d "$root/.claude/skills/$name" ]] && { rm -rf "$root/.claude/skills/$name"; echo "  .claude/skills/$name removed from the project (commit it)."; }
  echo "Third-party skill: $name $ver (recorded in docs/aes/skills.lock)"
}

adopt() {  # adopt [<project>]: the skills of the lock committed in the project move to the user folders
  local proj=${1:-$root} name src want have d moved=0
  [[ -f "$proj/docs/aes/skills.lock" ]] || return 0
  lock="$proj/docs/aes/skills.lock"
  while IFS= read -r name; do
    src="$proj/.claude/skills/$name"
    [[ -d "$src" ]] || continue
    want=$(lock_sum "$name"); have=$(hash_tree "$src")
    # The committed copy is what git reviewed; the lock takes its checksum (the format changed in 2.16.0:
    # line endings no longer count). An edited copy shows in the update's own diff of the lock.
    [[ "$want" != "$have" ]] && set_sum "$name" "$have"
    while IFS= read -r d; do
      if [[ -d "$d/$name" ]]; then
        [[ "$(hash_tree "$d/$name")" == "$have" ]] || echo "  $d/$name exists with another version: kept; aes-doctor will mark it." >&2
      else
        copy_to "$src" "$d/$name"; echo "  $name → $d/$name"
      fi
    done < <(root=$proj dirs)
    rm -rf "$src"; root=$proj ignore "$name"; moved=1
    echo "  $name: out of the repository (user level, 2.16.0)."
  done < <(lock_names)
  relock_from_history "$proj"
  (( moved )) || true
}

# 2.16.1: a skill taken out of the repository before 2.16.0 kept a checksum in the old format (line endings
# counted), which no copy matches. The version git last had is the approved one: its checksum, in the
# current format, goes to the lock. The user copies are not touched: aes-doctor compares them after.
relock_from_history() {
  local proj=$1 name want rev tmp have
  git -C "$proj" rev-parse --git-dir >/dev/null 2>&1 || return 0
  while IFS= read -r name; do
    [[ -d "$proj/.claude/skills/$name" ]] && continue
    want=$(lock_sum "$name")
    rev=$(git -C "$proj" log -1 --format=%H -- ".claude/skills/$name/SKILL.md" 2>/dev/null || true)
    [[ -n "$rev" ]] || continue
    # The last commit that touched it is the one that removed it: the copy is in its parent.
    git -C "$proj" cat-file -e "$rev:.claude/skills/$name/SKILL.md" 2>/dev/null || rev="$rev^"
    git -C "$proj" cat-file -e "$rev:.claude/skills/$name/SKILL.md" 2>/dev/null || {
      echo "  $name: its last committed copy is not in this clone's history (shallow?): check it with aes-doctor." >&2; continue; }
    tmp=$(mktemp -d)
    git -C "$proj" archive "$rev" ".claude/skills/$name" | tar -x -C "$tmp"
    have=$(hash_tree "$tmp/.claude/skills/$name"); rm -rf "$tmp"
    if [[ "$have" != "$want" ]]; then
      set_sum "$name" "$have"
      echo "  $name: the lock takes the checksum of the copy git had at ${rev:0:12} (sha256:$have)."
    fi
  done < <(lock_names)
}

sync() {  # from any user folder holding the approved version to the ones that lack it
  local name want d src all
  [[ -f "$lock" ]] || return 0
  all=$( { claude_dir; agents_dir; } )
  while IFS= read -r name; do
    want=$(lock_sum "$name"); src=""
    while IFS= read -r d; do
      [[ -f "$d/$name/SKILL.md" && ( -z "$want" || "$(hash_tree "$d/$name")" == "$want" ) ]] && { src="$d/$name"; break; }
    done <<< "$all"
    [[ -z "$src" && -d "$root/.claude/skills/$name" ]] && src="$root/.claude/skills/$name"
    [[ -n "$src" ]] || { echo "✗ $name: no copy at the locked version on this machine: aes-skills.sh install <its folder>"; continue; }
    while IFS= read -r d; do
      [[ "$d/$name" == "$src" ]] && continue
      [[ -f "$d/$name/SKILL.md" && "$(hash_tree "$d/$name")" == "$(hash_tree "$src")" ]] && continue
      copy_to "$src" "$d/$name"; echo "  $name → $d/$name"
    done < <(dirs)
  done < <(lock_names)
}

check() {
  local name want have d bad=0 n=0
  [[ -f "$lock" ]] || { echo "No docs/aes/skills.lock: no third-party skills."; return 0; }
  while IFS= read -r name; do
    n=$((n + 1)); want=$(lock_sum "$name")
    while IFS= read -r d; do
      if [[ ! -f "$d/$name/SKILL.md" ]]; then
        echo "✗ $name is not in $d (the roles that read that folder cannot use it): bash .claude/scripts/aes-skills.sh sync (or install <its folder>)"; bad=1
      elif [[ -n "$want" && "$(hash_tree "$d/$name")" != "$want" ]]; then
        echo "✗ $name in $d is not the locked version (sha256:$want): install that version, or approve the new one with aes-skills.sh install in a PR"; bad=1
      else
        echo "✓ $name in $d"
      fi
    done < <(dirs)
    if git -C "$root" ls-files --error-unmatch ".claude/skills/$name/SKILL.md" >/dev/null 2>&1; then
      echo "✗ $name is still committed in .claude/skills/: aes-skills.sh adopt, and commit the removal"; bad=1
    fi
  done < <(lock_names)
  (( n )) || echo "docs/aes/skills.lock lists no skills."
  return "$bad"
}

case "${1:-}" in
  install) shift; (( $# )) || { echo "usage: aes-skills.sh install <skill folder>…" >&2; exit 2; }
           for v in "$@"; do install_one "${v/#\~/$HOME}"; done ;;
  adopt)   shift; adopt "${1:-}" ;;
  sync)    sync ;;
  check)   check ;;
  dirs)    dirs ;;
  *) sed -n '2,/^set -euo/p' "$0" | sed '$d'; exit 2 ;;
esac

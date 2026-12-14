#!/usr/bin/env bash
# AES — How much the cycle records about itself (2.9.0, standard/09 §1): AES_RECORD in .claude/aes.env.
#
#   full  everything: findings, failures and decisions during the cycle; the retrospective and the metrics at
#         close. While the project and its harness are still learning.
#   lean  by exception: only what went wrong (a FAIL cycle, a BLOCKED, a human intervention, CI over the
#         budget) and the product's decisions. A stable build stops paying for "it went well" notes.
#
# Usage (the human's, from the main checkout on dev; no agent and no model tokens):
#   bash .claude/scripts/aes-record.sh            the mode, the closes since the last failure, and a suggestion
#   bash .claude/scripts/aes-record.sh lean|full  changes it in one go: a T0 chore (04 §10) with its backlog
#        row, the agents' app opens the PR, YOUR gh approves it, auto-merge merges it when CI is green, and
#        this checkout pulls dev. If CI fails or 20 minutes pass, it stops and says where.
#
# The suggestion: lean after AES_RECORD_LEAN_AFTER (10) closes in a row with no new failure in
# docs/records/ (or the old docs/agent-failure-log.md); full again when 2 of the last 5 closes added failures. It only suggests.
set -uo pipefail
root=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
cd "$root" || exit 2
env_file=.claude/aes.env
envv() { sed -nE "s/^$1=\"?([^\"]*)\"?.*/\1/p" "$env_file" 2>/dev/null | tail -n1; }
mode=$(envv AES_RECORD); mode=${mode:-full}
lang=$(envv AES_LANG); lang=${lang:-en}
after=$(envv AES_RECORD_LEAN_AFTER); after=${after:-10}
base=origin/dev

git fetch -q origin 2>/dev/null || true

# The closes merged into dev, newest first, and whether each one added a failure entry (FL-NNN).
closes() {
  git log "$base" --first-parent --merges --format='%H %s' 2>/dev/null | grep -E 'from [^ ]+/spec/[A-Z]+-[0-9]+-close' \
  | while read -r h _; do
      if git diff "$h^1" "$h" -- docs/agent-failure-log.md docs/records/ 2>/dev/null | grep -qE '^\+#+ *FL-[0-9A-Z]'; then echo fail; else echo clean; fi
    done
}

status() {
  local list streak=0 recent_fails n
  mapfile -t list < <(closes)
  for s in "${list[@]}"; do if [[ $s == clean ]]; then streak=$((streak + 1)); else break; fi; done
  recent_fails=$(printf '%s\n' "${list[@]:0:5}" | grep -c fail)
  n=${#list[@]}
  echo "AES_RECORD=$mode · $n close(s) on dev · $streak in a row without a new failure · $recent_fails of the last 5 added failures"
  if [[ $mode == full ]] && (( streak >= after )); then
    echo "Suggestion: lean. $streak closes in a row added no failure: the notes are confirming, not teaching."
    echo "  bash .claude/scripts/aes-record.sh lean"
  elif [[ $mode == lean ]] && (( recent_fails >= 2 )); then
    echo "Suggestion: full. $recent_fails of the last 5 closes added failures: something is changing, and it is worth learning again."
    echo "  bash .claude/scripts/aes-record.sh full"
  else
    echo "No change suggested (lean after $after clean closes in a row, AES_RECORD_LEAN_AFTER)."
  fi
}

set_mode() {
  local to=$1 id branch wt pr url state i rc
  [[ "$to" == "$mode" ]] && { echo "AES_RECORD is already $to."; return 0; }
  if ! { command -v gh >/dev/null && gh auth status >/dev/null 2>&1; }; then echo "✗ Your gh is not signed in (gh auth login): it approves the PR." >&2; return 1; fi
  [[ "$(git rev-parse --abbrev-ref HEAD)" == dev ]] || { echo "✗ The main checkout is not on dev." >&2; return 1; }
  # The next CH number, from dev's backlog; the branch and a worktree of its own (this checkout is not touched).
  id=$(git show "$base:docs/backlog.md" 2>/dev/null | grep -oE '\bCH-[0-9]+\b' | sed 's/CH-//' | sort -n | tail -n1)
  id=$(printf 'CH-%03d' $((10#${id:-0} + 1)))
  branch="chore/$id-aes-record-$to"; wt="$root/.aes/worktrees/${branch//\//-}"
  git worktree add -q -b "$branch" "$wt" "$base" || return 1
  trap 'git worktree remove --force "$wt" 2>/dev/null; true' RETURN
  if grep -qE '^#?[[:space:]]*AES_RECORD=' "$wt/$env_file"; then sed -i -E "s/^#?[[:space:]]*AES_RECORD=.*/AES_RECORD=\"$to\"/" "$wt/$env_file"
  else printf '\n# How much the cycle records about itself (2.9.0): full or lean (bash .claude/scripts/aes-record.sh).\nAES_RECORD="%s"\n' "$to" >> "$wt/$env_file"; fi
  node - "$wt/docs/backlog.md" "$id" "$to" "$lang" <<'JS' || { echo "✗ The backlog row could not be added." >&2; return 1; }
const fs = require('fs'); const [file, id, to, lang] = process.argv.slice(2);
const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
const norm = (h) => h.trim().replace(/[`*]/g, '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
const cells = (l) => l.split('|').slice(1, -1).map((c) => c.trim());
for (let i = 0; i < lines.length - 1; i++) {
  if (!lines[i].trim().startsWith('|') || !/^\s*\|?\s*:?-{3,}/.test(lines[i + 1])) continue;
  const h = cells(lines[i]).map(norm);
  if (!h.includes('id') || !h.some((x) => ['estado', 'status', 'state'].includes(x))) continue;
  let end = i + 2; while (end < lines.length && lines[end].trim().startsWith('|')) end++;
  const rows = lines.slice(i + 2, end).map(cells);
  const col = (...n) => h.findIndex((x) => n.includes(x));
  const st = col('estado', 'status', 'state'), rel = col('release'), ty = col('tipo', 'type');
  const count = {}; for (const r of rows) { const v = r[st] || ''; if (/^(accepted|aceptad[ao])$/i.test(v)) count[v] = (count[v] || 0) + 1; }
  const accepted = Object.keys(count).sort((a, b) => count[b] - count[a])[0] || (lang === 'es' ? 'Aceptada' : 'Accepted');
  const lastChore = [...rows].reverse().find((r) => /^chore$/i.test(r[ty] || '') || /^CH-/.test(r[0] || ''));
  const es = { full: 'completo', lean: 'por excepción' }[to];
  const val = (k) => ({
    id, tipo: 'Chore', type: 'Chore', carril: 'T0', track: 'T0',
    titulo: `Para gastar lo justo en registros, necesitamos el registro ${es} del ciclo (\`AES_RECORD=${to}\`)`,
    title: `To spend only what the records are worth, we need the cycle's ${to} record (\`AES_RECORD=${to}\`)`,
    puntos: '1', points: '1', prioridad: 'P2', priority: 'P2', release: rel >= 0 && lastChore ? lastChore[rel] : '—',
    estado: accepted, status: accepted, state: accepted,
  })[k] ?? '—';
  lines.splice(end, 0, '| ' + h.map(val).join(' | ') + ' |');
  fs.writeFileSync(file, lines.join('\n')); process.exit(0);
}
process.exit(1);
JS
  git -C "$wt" add "$env_file" docs/backlog.md
  git -C "$wt" commit -q -m "chore($id): AES_RECORD=$to" || return 1
  git -C "$wt" push -q -u origin "$branch" || { echo "✗ git push failed." >&2; return 1; }
  # The agents' app opens it, so your approval counts (nobody approves their own PR); without the app, yours.
  local body="T0 (AES 04 §10): \`AES_RECORD=$to\`, from \`aes-record.sh\`. CI is the check and the approval is the acceptance."
  [[ $lang == es ]] && body="T0 (AES 04 §10): \`AES_RECORD=$to\`, desde \`aes-record.sh\`. La CI es la verificación y la aprobación es la aceptación."
  url=$(bash .claude/scripts/agent-gh.sh pr create --base dev --head "$branch" --title "chore($id): AES_RECORD=$to" --body "$body" 2>/dev/null) \
    || url=$(gh pr create --base dev --head "$branch" --title "chore($id): AES_RECORD=$to" --body "$body") || return 1
  pr=${url##*/}; echo "✓ $url"
  gh pr review "$pr" --approve >/dev/null 2>&1 && echo "✓ approved with your gh" \
    || echo "⚠ Your gh could not approve it (is it your own PR?): approve or merge it on GitHub; this keeps waiting."
  gh pr merge "$pr" --auto --merge >/dev/null 2>&1 || true   # aes-flow.yml does it too; a merge queue takes it
  for (( i = 0; i < 120; i++ )); do
    state=$(gh pr view "$pr" --json state,mergeable --jq '.state' 2>/dev/null)
    [[ $state == MERGED ]] && break
    [[ $state == CLOSED ]] && { echo "✗ The PR was closed without merging." >&2; return 1; }
    bash .claude/scripts/aes-ci.sh "$pr" --once >/dev/null 2>&1; rc=$?
    (( rc == 1 )) && { echo "✗ CI is red on $url: look at it there." >&2; return 1; }
    (( i % 6 == 0 )) && echo "  … waiting for CI and the merge ($((i / 3)) min)"
    sleep 10
  done
  [[ $state == MERGED ]] || { echo "✗ Not merged after 20 minutes: $url" >&2; return 1; }
  git pull -q --ff-only origin dev && echo "✓ merged; dev pulled: AES_RECORD=$to"
  git branch -q -D "$branch" 2>/dev/null || true
}

case "${1:-}" in
  ""|status) status ;;
  lean|full) set_mode "$1" ;;
  *) echo "Usage: aes-record.sh [status|lean|full]" >&2; exit 2 ;;
esac

#!/usr/bin/env bash
# AES 2.1 — Adds a row to the orchestrator's pending notes, stamped with the REAL time (FL-009).
#
# Usage:
#   bash .claude/scripts/aes-note.sh finding "<phase / role>" "<finding>" "<type>" "<impact on AES>"
#   bash .claude/scripts/aes-note.sh failure [--pattern <name> | --new-pattern <name>] [--cause "<text>"] \
#        "<agent / model>" "<symptom>" "<detected by>" "<[layer] proposed control>"   (all four)
#        The pattern (2.26.0) is the short name failures with the same cause share, in any item: that is how the second
#        one is noticed. Without it, the note shows the recorded failures it reads like. The cause and the pattern can
#        wait until the close, which asks for them (aes-lessons.mjs check).
#        The control starts with its layer (2.6, 00 §7): [lint] [type] [arch] [script] [test] [hook] — deterministic —
#        or [prose: <why it cannot be deterministic>]. A correction becomes code before it becomes a rule.
#        A control whose fix lives in AES itself (its scripts, hooks, workflows, contracts, skills or standard:
#        what aes-update.sh overwrites) starts with [aes] before its layer: "[aes][script] aes-ci.sh waits for…".
#        It never becomes a backlog item (2.18.1): the backlog is the project's.
#   bash .claude/scripts/aes-note.sh stats       how many controls of docs/agent-failure-log.md are deterministic
#   bash .claude/scripts/aes-note.sh proposals   the [aes] controls of every record and retrospective: what to take
#                                                to AES (its repository), not to this project's backlog
#   bash .claude/scripts/aes-note.sh control <FL-ID> applied|verified|rejected|approved|pattern "<where, or why>" ["<proof>"]
#        (2.26.0) what happened later to an earlier failure's control. It goes to the record of the item you are on,
#        never to the old one. applied: a commit, file, PR or item, and how the check failed on the original mistake.
#        verified: the later item where it did not happen again. pattern: names an older failure's pattern.
#   bash .claude/scripts/aes-note.sh decision "<item ID>" "<question>" "<decision>" "<impact>"
#   bash .claude/scripts/aes-note.sh consolidate <ID>  (at close, on the close branch: writes the item's
#        record, docs/records/<ID>.md: its findings and its failures, as FL-<ID>-N entries; the metrics row
#        joins it with aes-metrics.mjs --write. One file per item (2.10.0): two items that close at once never
#        touch the same file, so their closes cannot conflict. docs/harness-findings.md and
#        docs/agent-failure-log.md keep what was there before. Decisions stay for the orchestrator, who
#        numbers them D-NN in the item)
#   bash .claude/scripts/aes-note.sh clear <ID>  (empties the item's notes once they are consolidated at close)
#
# Each item has its own notes, in .aes/items/<ID>/ (2.6.5): several orchestrators can work at once, and
# consolidating one item no longer takes the other's rows. The item comes from AES_ITEM, else the branch
# (qa/<ID>, task/<ID>/…, spec/<ID>-…, chore/<ID>-…), else an ID in the first field ("US-004 TASK-002 /
# programmer"), else the only item reserved with aes-items.mjs (or the only one this session reserved). Without any, the note goes to .aes/ with a
# warning, and the first item to close takes it.
#
# Finding types: Confirmation · Friction · Agent failure · Control gap · Design · Cost · Improvement (in either
# language: they are written in the project's). Start of an item: aes-note.sh start <ID> <model>.
# Writes to .aes/ (ignored by git); consolidated into docs/ when the item closes. The table headers
# follow the project language (AES_LANG in .claude/aes.env: en or es).
set -euo pipefail

kind="${1:-}"; shift || true
root=$(git rev-parse --show-toplevel)
# The notes live in the main checkout's .aes/ (not in git), also when this runs in a worktree, such as the
# close's (2.6.3): there they were missing and the metrics row was copied by hand (aes-todo CH-009).
main=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
base_dir="$main/.aes"
mkdir -p "$base_dir"
id_re='(US|EN|BUG|CH|ST)-[0-9]{3,}'
item_of() {  # item_of <first field>: the item this note belongs to, or nothing
  local b
  if [[ -n "${AES_ITEM:-}" ]]; then printf '%s' "$AES_ITEM"; return; fi
  b=$(git rev-parse --abbrev-ref HEAD 2>/dev/null || true)
  if [[ "$b" =~ ^(qa|spec|chore|task|bug|hotfix)/($id_re) ]]; then printf '%s' "${BASH_REMATCH[2]}"; return; fi
  if [[ "${1:-}" =~ (^|[^A-Za-z0-9])($id_re)([^0-9]|$) ]]; then printf '%s' "${BASH_REMATCH[2]}"; return; fi
  local locks=("$base_dir"/locks/item-*)
  if [[ ${#locks[@]} -eq 1 && -d "${locks[0]}" ]]; then printf '%s' "${locks[0]##*/item-}"; return; fi
  # Several in progress: the one this session reserved, when it is only one (2.26.0).
  [[ -n "${AES_SESSION_ID:-}" ]] || return 0
  local mine=() l
  for l in "${locks[@]}"; do if grep -qF "session=$AES_SESSION_ID" "$l/owner" 2>/dev/null; then mine+=("${l##*/item-}"); fi; done
  if [[ ${#mine[@]} -eq 1 ]]; then printf '%s' "${mine[0]}"; fi
}
dir_for() {  # dir_for <item or nothing>
  if [[ -n "$1" ]]; then mkdir -p "$base_dir/items/$1"; printf '%s' "$base_dir/items/$1"
  else
    # With several items in progress, a note without its item would go to whichever closes first (aes-todo
    # BUG-007 took two notes of other sessions, 2.11.0): refuse it.
    local locks=("$base_dir"/locks/item-*)
    if [[ ${#locks[@]} -gt 1 && -d "${locks[0]}" ]]; then
      echo "aes-note: several items are in progress (${locks[*]##*/item-}); say which one: AES_ITEM=<ID> or the ID in the first field. Not recorded." >&2
      exit 1
    fi
    echo "aes-note: which item is this note for? Pass AES_ITEM=<ID> (or put the ID in the first field). Left in .aes/." >&2
    printf '%s' "$base_dir"
  fi
}
dir=$base_dir
now=$(date '+%Y-%m-%d %H:%M')
esc() { local s="${1//|/\\|}"; printf '%s' "${s//$'\n'/ }"; }
lang=""
[[ -f "$root/.claude/aes.env" ]] && lang=$(sed -nE 's/^AES_LANG="?(en|es).*/\1/p' "$root/.claude/aes.env" | sed -n 1p)
lang=${lang:-en}

header() { # $1 file, $2 English title|columns, $3 Spanish title|columns
  local spec; [[ $lang == es ]] && spec=$3 || spec=$2
  local title=${spec%%|*} cols=${spec#*|}
  local rule=${cols//[^;]/}   # a separator per column
  [[ -s "$1" ]] || printf '# %s\n\n| %s |\n|---%s|\n' "$title" "${cols//;/ | }" "${rule//;/|---}" > "$1"
}
row() { printf '| %s | %s | %s | %s | %s |\n' "$now" "$(esc "$1")" "$(esc "$2")" "$(esc "$3")" "$(esc "${4:-—}")" >> "$file"; }

# A finding's type in the project's language, whichever language the agent wrote it in (2.6.2: aes-todo's
# Spanish log had "Confirmation" and "Improvement" rows).
ftype() {
  local en es
  case "${1,,}" in
    confirmation|confirmación|confirmacion) en=Confirmation; es=Confirmación ;;
    friction|fricción|friccion) en=Friction; es=Fricción ;;
    "agent failure"|"fallo de agente") en="Agent failure"; es="Fallo de agente" ;;
    "control gap"|"hueco de control") en="Control gap"; es="Hueco de control" ;;
    design|diseño|diseno) en=Design; es=Diseño ;;
    cost|costo|coste) en=Cost; es=Costo ;;
    improvement|mejora) en=Improvement; es=Mejora ;;
    *) printf '%s' "$1"; return ;;
  esac
  if [[ $lang == es ]]; then printf '%s' "$es"; else printf '%s' "$en"; fi
}

case "$kind" in
  start)
    # The start note of an item (aes-cycle), written in the project's language.
    (( $# == 2 )) || { echo "Usage: aes-note.sh start <ID> <orchestrator's model>" >&2; exit 1; }
    dir=$(dir_for "$1"); file="$dir/findings-pending.md"
    header "$file" "Findings pending consolidation|Date and time;Phase / role;Finding;Type;Impact on AES" \
                   "Hallazgos pendientes de consolidar|Fecha y hora;Fase / rol;Hallazgo;Tipo;Impacto en AES"
    if [[ $lang == es ]]; then row "$1 inicio / orquestador" "Inicio; modelo $2" "Confirmación"
    else row "$1 start / orchestrator" "Start; model $2" "Confirmation"; fi ;;
  finding)
    (( $# >= 3 )) || { echo "Usage: aes-note.sh finding <phase/role> <finding> <type> [impact]" >&2; exit 1; }
    # AES_RECORD=lean (2.9.0): only what went wrong is recorded; a confirmation, a friction or an idea is not.
    if [[ "$(sed -nE 's/^AES_RECORD="?([a-z]+).*/\1/p' "$root/.claude/aes.env" 2>/dev/null | tail -n1)" == lean ]] \
       && ! grep -qiE 'fail|fallo|gap|brecha' <<< "$3"; then
      echo "AES_RECORD=lean: a \"$3\" finding is not recorded (only failures and control gaps)."; exit 0
    fi
    dir=$(dir_for "$(item_of "${1:-}")"); file="$dir/findings-pending.md"
    header "$file" "Findings pending consolidation|Date and time;Phase / role;Finding;Type;Impact on AES" \
                   "Hallazgos pendientes de consolidar|Fecha y hora;Fase / rol;Hallazgo;Tipo;Impacto en AES"
    row "$1" "$2" "$(ftype "$3")" "${4:-—}" ;;
  failure)
    pattern=""; new_pattern=""; cause="—"
    while [[ "${1:-}" == --* ]]; do
      case "$1" in
        --pattern) pattern=${2:?--pattern <name>} ;;
        --new-pattern) new_pattern=${2:?--new-pattern <name>} ;;
        --cause) cause=${2:?--cause <text>} ;;
        *) echo "aes-note: unknown option $1" >&2; exit 1 ;;
      esac
      shift 2
    done
    lessons() { command -v node >/dev/null && [[ -f "$root/.claude/scripts/aes-lessons.mjs" ]] && node "$root/.claude/scripts/aes-lessons.mjs" "$@"; }
    if [[ -n "$new_pattern" && ! "$new_pattern" =~ ^[a-z0-9]+(-[a-z0-9]+)*$ ]]; then
      echo "aes-note: a pattern's name is lower case words joined with \"-\" (interface-budget-short)." >&2; exit 1
    fi
    if [[ -n "$pattern" ]] && ! lessons known "$pattern" >/dev/null; then
      echo "aes-note: nobody has used the pattern \"$pattern\". The known ones:" >&2; lessons patterns >&2 || true
      echo "If it really is a new cause: --new-pattern $pattern" >&2; exit 1
    fi
    if [[ -n "$new_pattern" ]] && lessons known "$new_pattern" >/dev/null; then
      echo "aes-note: \"$new_pattern\" is already a pattern: it happened again. Use --pattern $new_pattern." >&2; exit 1
    fi
    dir=$(dir_for "$(item_of "${1:-}")"); file="$dir/failures-pending.md"
    # The four fields, always (2.3): with three, the control ended up under "Detected by" (aes-todo FL-008…FL-020).
    (( $# == 4 )) || { echo "Usage: aes-note.sh failure <agent/model> <symptom> <detected by> <proposed control>  (four fields; \"—\" if there is no control yet)" >&2; exit 1; }
    header "$file" "Agent failures pending consolidation|Date and time;Agent / model;Symptom;Detected by;Proposed control;Probable cause;Pattern" \
                   "Fallos de agentes pendientes de consolidar|Fecha y hora;Agente / modelo;Síntoma;Detectado por;Control propuesto;Causa probable;Patrón"
    layer_re='^(\[aes\] ?)?\[(lint|type|arch|script|test|hook|prose: [^]]{8,})\]'
    if [[ "$4" != "—" && ! "$4" =~ $layer_re ]]; then
      echo "aes-note: the control starts with its layer: [lint] [type] [arch] [script] [test] [hook], or [prose: <why it cannot be deterministic>] (AES 00 §7), preceded by [aes] if the fix lives in AES itself. Prefer the deterministic ones: prose is copied and forgotten, a check is not." >&2
      exit 1
    fi
    if [[ -n "$pattern" ]]; then
      echo "It happened before:"; lessons known "$pattern" || true
      [[ "$4" =~ \[(lint|type|arch|script|test|hook)\] ]] || echo "Text did not stop it. The close asks for a check (09 §2: lint, script, hook or test), or for the human to accept the text."
    else
      like=$(lessons similar "$2 ${cause/#—/}" || true)
      [[ -z "$like" ]] || printf 'It reads like these. The same cause? Then it is the same pattern (an older one gets its name with: aes-note.sh control <FL-ID> pattern <name>):\n%s\n' "$like"
    fi
    printf '| %s | %s | %s | %s | %s | %s | %s |\n' "$now" "$(esc "$1")" "$(esc "$2")" "$(esc "$3")" "$(esc "$4")" "$(esc "$cause")" "${pattern:-${new_pattern:-—}}" >> "$file" ;;
  control)
    (( $# == 3 || $# == 4 )) || { echo "Usage: aes-note.sh control <FL-ID> applied|verified|rejected|approved|pattern \"<where, or why>\" [\"<proof>\"]" >&2; exit 1; }
    item=$(item_of "")
    [[ -n "$item" ]] || { echo "aes-note: which item applied or checked it? Pass AES_ITEM=<ID>." >&2; exit 1; }
    node "$root/.claude/scripts/aes-lessons.mjs" event "$@" --item "$item" || exit 1
    dir=$(dir_for "$item"); file="$dir/controls-pending.md"
    header "$file" "Controls followed up, pending consolidation|Date and time;Failure;Event;Evidence" \
                   "Seguimiento de controles, pendiente de consolidar|Fecha y hora;Fallo;Suceso;Evidencia"
    printf '| %s | %s | %s | %s |\n' "$now" "$1" "$2" "$(esc "$3${4:+ — $4}")" >> "$file" ;;
  stats)
    # The failure log before 2.10.0 and the items' records since.
    logs=(); [[ -f "$root/docs/agent-failure-log.md" ]] && logs+=("$root/docs/agent-failure-log.md")
    for r in "$root"/docs/records/*.md; do [[ -f "$r" ]] && logs+=("$r"); done
    (( ${#logs[@]} )) || { echo "No failures recorded yet."; exit 0; }
    # Each entry is a "## FL-…" heading with a "Proposed control" (or "Control propuesto") line.
    read -r total det prose < <(awk '
      /^## FL-[0-9A-Z]/ {total++; active=1; next}
      /^## / {active=0}
      active && /^- [*][*](Proposed control|Control propuesto|Control added|Control añadido):[*][*]/ {
        if (/\[(lint|type|arch|script|test|hook)\]/) det++
        else if (/\[prose/) prose++
        active=0
      }
      END {print total+0,det+0,prose+0}
    ' "${logs[@]}")
    untagged=$(( total - det - prose ))
    pct=0; (( total > 0 )) && pct=$(( det * 100 / total ))
    echo "Failure controls: $total — deterministic $det ($pct %), prose $prose, without a layer (before 2.6) $untagged."
    exit 0
    ;;
  proposals)
    # 2.18.1: what the project learned about AES itself. Its place is AES's repository, not the backlog.
    files=(); [[ -f "$root/docs/agent-failure-log.md" ]] && files+=("$root/docs/agent-failure-log.md")
    for r in "$root"/docs/records/*.md "$root"/docs/retrospectives/*.md; do [[ -f "$r" ]] && files+=("$r"); done
    (( ${#files[@]} )) || { echo "No records yet."; exit 0; }
    n=0
    for f in "${files[@]}"; do
      out=$(awk -v src="${f#"$root"/}" '
        /^## FL-/ { fl = $2; sym = "" }
        /^- \*\*(Symptom|Síntoma):\*\*/ { sym = $0; sub(/^- \*\*[^*]+:\*\* */, "", sym) }
        /\[aes\]/ { line = $0; sub(/^[ \t]*[-*0-9.]+[ \t]*/, "", line); sub(/^\*\*[^*]+:\*\* */, "", line)
                     printf "%s%s\n    %s\n", (fl != "" ? fl " (" src ")" : src), (sym != "" ? ": " sym : ""), line; fl = ""; sym = "" }' "$f")
      [[ -n $out ]] && { echo "$out"; n=$((n + $(grep -c '\[aes\]' <<< "$out"))); }
    done
    (( n )) && echo "$n proposal(s) for AES. They go to AES's repository (an issue or a PR), never to this backlog." || echo "No [aes] proposals in the records."
    exit 0 ;;
  decision)
    dir=$(dir_for "$(item_of "${1:-}")"); file="$dir/decisions-pending.md"
    (( $# >= 3 )) || { echo "Usage: aes-note.sh decision <ID> <question> <decision> [impact]" >&2; exit 1; }
    header "$file" "Decisions pending transcription to the item|Date and time;Item;Question;Decision;Impact" \
                   "Decisiones pendientes de transcribir a la historia|Fecha y hora;Historia;Pregunta;Decisión;Impacto"
    row "$@" ;;
  consolidate)
    # 2.1: transcribing notes is mechanical, so a script does it, not a role (09 §7). Run it in the
    # close branch's worktree: the notes are read from the main checkout's .aes/ (AES_NOTES_DIR overrides it).
    id=${1:?Usage: aes-note.sh consolidate <ID>}
    src=${AES_NOTES_DIR:-$base_dir/items/$id}
    # Notes written before 2.6.5, or without an item, are in .aes/ itself: the first close takes them.
    legacy=$base_dir; [[ -n "${AES_NOTES_DIR:-}" ]] && legacy=""
    # …but only if no other item is in progress: they may be its notes (2.11.0).
    # (Without a locks folder find fails, and the script ended here without a word, 2.26.0.)
    others=$( { find "$base_dir/locks" -maxdepth 1 -name 'item-*' ! -name "item-$id" 2>/dev/null || true; } | sed 's#.*/item-##' | paste -sd' ')
    if [[ -n "$others" && -n "$legacy" ]]; then
      for f in "$legacy"/{findings,failures,decisions}-pending.md; do
        [[ -f "$f" ]] && echo "aes-note: $(basename "$f") in .aes/ has notes without an item, and $others is in progress too: left there for whoever they belong to." >&2
      done
      legacy=""
    fi
    rec="$root/docs/records/$id.md"
    # Rows without an item are moved into this item's notes (as *.legacy), so the next close does not take
    # them again and "clear <ID>" removes them.
    rows() {
      local f l="${legacy:+$legacy/$(basename "$1")}"
      if [[ -n "$l" && -f "$l" ]]; then mkdir -p "$src"; cat "$l" >> "$1.legacy"; rm -f "$l"; fi
      for f in "$1" "$1.legacy"; do [[ -f "$f" ]] && grep -E '^\| [0-9]{4}-' "$f"; done; true
    }
    # The item's record: its title, then a section per kind, each created the first time it is needed.
    record() {
      mkdir -p "$root/docs/records"
      if [[ ! -f "$rec" ]]; then
        if [[ $lang == es ]]; then printf '# %s — registro\n\nLo que este elemento enseñó sobre el arnés (AES 09). Un archivo por elemento: dos cierres a la vez no se tocan.\n' "$id" > "$rec"
        else printf '# %s — record\n\nWhat this item taught about the harness (AES 09). One file per item: two closes at once never touch each other.\n' "$id" > "$rec"; fi
      fi
    }
    # What the hooks refused in this item (aes_block, lib.sh): the rule, the role and how many times, never the command.
    if [[ -s "$src/blocks.tsv" ]]; then
      record
      if [[ $lang == es ]]; then printf '\n## Bloqueos de los hooks\n\n| Regla | Rol | Veces |\n|---|---|---|\n' >> "$rec"
      else printf '\n## Control blocks\n\n| Rule | Role | Times |\n|---|---|---|\n' >> "$rec"; fi
      awk -F'\t' '{ n[$2 " | " $3]++ } END { for (k in n) printf "| %s | %d |\n", k, n[k] }' "$src/blocks.tsv" | LC_ALL=C sort >> "$rec"
      echo "Control blocks: $(grep -c . "$src/blocks.tsv") → docs/records/$id.md"
      mv "$src/blocks.tsv" "$src/blocks.done.tsv"   # a second consolidate does not count them twice; aes-metrics.mjs reads both
    fi
    c_rows=$(rows "$src/controls-pending.md")
    if [[ -n "$c_rows" ]]; then
      record
      if [[ $lang == es ]]; then printf '\n## Seguimiento de controles\n\n| Fecha y hora | Fallo | Suceso | Evidencia |\n|---|---|---|---|\n' >> "$rec"
      else printf '\n## Controls followed up\n\n| Date and time | Failure | Event | Evidence |\n|---|---|---|---|\n' >> "$rec"; fi
      printf '%s\n' "$c_rows" >> "$rec"
      echo "Controls followed up: $(grep -c . <<< "$c_rows") → docs/records/$id.md"
    fi
    f_rows=$(rows "$src/findings-pending.md")
    if [[ -n "$f_rows" ]]; then
      record
      if [[ $lang == es ]]; then printf '\n## Hallazgos\n\n| Fecha y hora | Elemento / fase / rol | Hallazgo | Tipo | Impacto en AES o en el perfil |\n|---|---|---|---|---|\n' >> "$rec"
      else printf '\n## Findings\n\n| Date and time | Item / phase / role | Finding | Type | Impact on AES or the profile |\n|---|---|---|---|---|\n' >> "$rec"; fi
      printf '%s\n' "$f_rows" >> "$rec"
      echo "Findings: $(grep -c . <<< "$f_rows") rows → docs/records/$id.md"
    fi
    x_rows=$(rows "$src/failures-pending.md")
    if [[ -n "$x_rows" ]]; then
      record
      if [[ $lang == es ]]; then printf '\n## Fallos\n' >> "$rec"; else printf '\n## Failures\n' >> "$rec"; fi
      # Numbered within the item (FL-<ID>-N): a global number would make two closes at once both take FL-024.
      n=$( { grep -oE "^## FL-$id-[0-9]+" "$rec" || true; } | grep -oE '[0-9]+$' | sort -n | tail -n1 || true); n=$((10#${n:-0}))
      while IFS= read -r r; do
        # A "|" the agent wrote is "\|" in the row: it is not a column (2.26.0). Rows from before have no cause or pattern.
        IFS='|' read -r _ when agent symptom detected control cause pattern _ <<< "${r//\\|/$'\001'}"
        agent=${agent//$'\001'/|}; symptom=${symptom//$'\001'/|}; detected=${detected//$'\001'/|}; control=${control//$'\001'/|}; cause=${cause//$'\001'/|}
        n=$((n + 1)); trim() { sed -E 's/^ +| +$//g' <<< "$1"; }; when=$(trim "$when")
        if [[ $lang == es ]]; then
          printf '\n## FL-%s-%d — %s\n- **Agente / harness / modelo:** %s\n- **Tarea / historia:** %s\n- **Síntoma:** %s\n- **Detectado por:** %s\n- **Causa probable:** %s\n- **Patrón:** %s\n- **Control propuesto:** %s\n- **Aprobado por / fecha:** —\n' \
            "$id" "$n" "$(trim "${when%% *}")" "$(trim "$agent")" "$id" "$(trim "$symptom")" "$(trim "$detected")" "$(trim "${cause:-—}")" "$(trim "${pattern:-—}")" "$(trim "$control")" >> "$rec"
        else
          printf '\n## FL-%s-%d — %s\n- **Agent / harness / model:** %s\n- **Task / story:** %s\n- **Symptom:** %s\n- **Detected by:** %s\n- **Probable cause:** %s\n- **Pattern:** %s\n- **Proposed control:** %s\n- **Approved by / date:** —\n' \
            "$id" "$n" "$(trim "${when%% *}")" "$(trim "$agent")" "$id" "$(trim "$symptom")" "$(trim "$detected")" "$(trim "${cause:-—}")" "$(trim "${pattern:-—}")" "$(trim "$control")" >> "$rec"
        fi
      done <<< "$x_rows"
      echo "Failures: $(grep -c . <<< "$x_rows") entries → docs/records/$id.md (FL-$id-1…$n)"
    fi
    [[ -s "$src/decisions-pending.md" ]] && echo "Decisions pending in ${src#"$main"/}/decisions-pending.md: the orchestrator writes them as D-NN in the item."
    [[ -n "$legacy" && -s "$legacy/decisions-pending.md" ]] && echo "Decisions without an item in .aes/decisions-pending.md: check whether they are this item's."
    [[ -z "$f_rows$x_rows$c_rows" ]] && echo "Nothing to consolidate."
    # What the close still has to complete in the record (the pre-push and CI ask the same).
    if [[ -n "$x_rows" && -f "$root/.claude/scripts/aes-lessons.mjs" ]] && command -v node >/dev/null; then
      node "$root/.claude/scripts/aes-lessons.mjs" check "$id" || true
    fi
    exit 0 ;;
  clear)
    # Run by the human (or the orchestrator) after the close PR is merged: the notes are already
    # consolidated in docs/. Not a role's job (09 §7).
    if [[ -n "${1:-}" ]]; then rm -rf "$base_dir/items/$1"; echo "Notes of $1 cleared ($now)."
    else
      rm -f "$base_dir/findings-pending.md" "$base_dir/failures-pending.md" "$base_dir/decisions-pending.md"
      echo "Notes without an item in .aes/ cleared ($now). An item's: aes-note.sh clear <ID>."
    fi
    exit 0 ;;
  *)
    echo "Usage: aes-note.sh start|finding|failure|control|decision|consolidate|stats|proposals|clear ..." >&2; exit 1 ;;
esac
echo "Noted in ${file#"$main"/} ($now)"

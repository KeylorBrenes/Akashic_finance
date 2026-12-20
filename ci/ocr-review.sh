#!/usr/bin/env bash
# AES — Second review of a task in CI with Open Code Review in native mode (standard/05 §7.1), layer L3.
#
# OCR reviews the task's diff with a model of its own (ideally from a family other than the
# programmer's and the verifier's), with the story and the task as context. It annotates the PR,
# keeps one comment with the summary up to date and fails only on a new critical finding, unless the
# human dismissed it with the aes:review-dismissed label. Everything else is classified by the
# orchestrator with 02 §9.3.
#
# Without a token it is skipped with a warning (a skipped step is not a control, 05 §7: the verifier's
# review in delegation mode still runs). A failure of the model or the provider is a warning too.
#
# Variables:
#   AES_BASE            protected ref (origin/dev)
#   ITEM, TASK          the task (specs/<ITEM>/<TASK>.md, read from the base, is the context); an
#                       integration group gives TASK-001+TASK-002
#   OCR_LLM_URL, OCR_LLM_MODEL, OCR_LLM_TOKEN, OCR_LLM_PROTOCOL (openai | anthropic | openai-responses)
#   AES_OCR_EFFORT      low | medium | high (medium by default)
#   AES_OCR_VERSION     fixed version (by default, the one in the base's .claude/aes.env, or 1.14.4)
#   DISMISSED           1 if aes:review-dismissed is valid (label-approver.sh)
#   GH_TOKEN, REPO, PR  to keep the comment on the PR (optional)
#   AES_OCR_CACHE       a folder of earlier reviews, <key>.json (2.22.0): aes.yml restores it with actions/cache
#
# The same review is not paid for twice (2.22.0). Its key is what the model would be given: the task's own
# diff (from the merge base, so bringing dev in changes nothing unless it changes the task's lines), the
# context, the tool's version, the model and the effort. A label (aes:review-dismissed), an approval, an edited
# description or a merge of dev re-run CI on the same diff: the earlier review is reused, without calling
# the model, and decides the same way (a reused critical still fails until it is dismissed).
# `ocr-review.sh --key` prints the key and does nothing else (the workflow names the cache with it).
#
# A critical finding that only claims the code does not build does not fail (2.22.0): the build is a
# required check and decides that (ocr-report.mjs counts them as build=<n>).
set -uo pipefail
mode=${1:-}

: "${AES_BASE:?AES_BASE is missing}"
work="${RUNNER_TEMP:-/tmp}/aes-ocr"; mkdir -p "$work"
MARK='<!-- aes-ocr-review -->'

# One comment per PR, updated on every run; also when the review did not run, so the PR says why (FL-014).
post() {  # post <file>
  [[ -n "${GH_TOKEN:-}" && -n "${REPO:-}" && -n "${PR:-}" ]] || return 0
  local id
  id=$(gh api "repos/$REPO/issues/$PR/comments" --paginate --jq ".[] | select(.body | startswith(\"$MARK\")) | .id" 2>/dev/null | tail -n1)
  if [[ -n "$id" ]]; then gh api -X PATCH "repos/$REPO/issues/comments/$id" -F "body=@$1" --silent || true
  else gh api "repos/$REPO/issues/$PR/comments" -F "body=@$1" --silent || true; fi
}
# The PR comment goes in the project's language (AES_LANG, from .claude/aes.env); the CI log stays in English.
skipped() {  # skipped <reason in English> [<reason in Spanish>]
  echo "::warning::Second review (OCR) did not run: $1 Only the verifier reviews the diff."
  if [[ ${AES_LANG:-en} == es ]]; then
    printf '%s\n### AES · segunda revisión (Open Code Review): **no se ejecutó**\n\n%s Solo el verificador revisa el diff (AES 05 §7.1).\n' "$MARK" "${2:-$1}" > "$work/summary.md"
  else
    printf '%s\n### AES · second review (Open Code Review): **did not run**\n\n%s Only the verifier reviews the diff (AES 05 §7.1).\n' "$MARK" "$1" > "$work/summary.md"
  fi
  [[ -n "${GITHUB_STEP_SUMMARY:-}" ]] && cat "$work/summary.md" >> "$GITHUB_STEP_SUMMARY"
  post "$work/summary.md"
  exit 0
}

# Not configured is a choice, not news (2.7.2): a warning in the log, no comment on every PR. A review
# that was configured and failed still comments (below), because then someone expects it.
if [[ -z "${OCR_LLM_TOKEN:-}" || -z "${OCR_LLM_MODEL:-}" ]]; then
  [[ $mode == --key ]] && exit 0
  echo "::warning::Second review (OCR) is not configured (no AES_OCR_TOKEN secret or AES_OCR_MODEL variable): only the verifier reviews the diff (AES 05 §7.1). AES_OCR_REVIEW=0 silences this."
  exit 0
fi

ver=${AES_OCR_VERSION:-$(git show "$AES_BASE:.claude/aes.env" 2>/dev/null | sed -nE 's/^AES_OCR_VERSION="?([0-9.]+)"?.*/\1/p' | head -n1)}
ver=${ver:-1.14.4}
export OCR_NO_UPDATE=1 OCR_LLM_PROTOCOL="${OCR_LLM_PROTOCOL:-openai}"
unset OTEL_EXPORTER_OTLP_ENDPOINT || true

# Context: the story and the task's design note, as they are on the protected branch.
# OCR accepts up to 8000 characters of context: the task first (goal, out of scope, design note), then the
# story, cut at the limit.
bg="$work/background.md"; : > "$bg"
tasks=(); for t in ${TASK//+/ }; do tasks+=("specs/$ITEM/$t.md"); done
for f in "${tasks[@]}" "specs/$ITEM/$ITEM.md"; do
  git show "$AES_BASE:$f" >> "$bg" 2>/dev/null && printf '\n\n' >> "$bg"
done
node -e '
  const fs = require("fs"), p = process.argv[1], max = 7800;
  const t = [...fs.readFileSync(p, "utf8")];
  if (t.length > max) fs.writeFileSync(p, t.slice(0, max).join("") + "\n\n[context cut at the limit]\n");
' "$bg"
bgargs=(); [[ -s "$bg" ]] && bgargs=(--background-file "$bg")

base=$(git merge-base "$AES_BASE" HEAD)

# The key: what the model would see. The diff's "index" lines name blobs, which change when dev touches
# another part of the same file; the lines themselves are what is reviewed.
key=$( { printf 'ocr %s\nmodel %s %s %s\neffort %s\n' "$ver" "$OCR_LLM_PROTOCOL" "${OCR_LLM_URL:-}" "$OCR_LLM_MODEL" "${AES_OCR_EFFORT:-medium}"
         cat "$bg"; git diff --no-color --no-ext-diff --binary "$base" HEAD | grep -v '^index '; } | git hash-object --stdin)
if [[ $mode == --key ]]; then echo "$key"; exit 0; fi

cache=${AES_OCR_CACHE:-}
reused=0; rc=0
if [[ -n $cache && -s $cache/$key.json ]]; then
  cp "$cache/$key.json" "$work/review.json"; reused=1
  echo "Second review: the same diff and context were already reviewed (key ${key:0:12}): that review is reused, the model is not called."
else
  npm install --prefix "$work/tool" --no-fund --no-audit --loglevel=error "@alibaba-group/open-code-review@$ver" >/dev/null \
    || skipped "@alibaba-group/open-code-review@$ver could not be installed." "No se pudo instalar @alibaba-group/open-code-review@$ver."
  ocr=(node "$work/tool/node_modules/@alibaba-group/open-code-review/bin/ocr.js")
  "${ocr[@]}" review --from "$base" --to HEAD --format json --audience agent \
    --effort "${AES_OCR_EFFORT:-medium}" "${bgargs[@]}" --output "$work/review.json" || rc=$?
fi
[[ -s "$work/review.json" ]] || skipped "OCR ended with code $rc and no result: check the provider, the model and the token." "OCR terminó con el código $rc y sin resultado: revisa el proveedor, el modelo y el token."
status=$(node -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).status || "")' "$work/review.json" 2>/dev/null)
[[ "$status" == failed ]] && skipped "No file could be reviewed (code $rc): check the provider, the model and the token." "No se pudo revisar ningún archivo (código $rc): revisa el proveedor, el modelo y el token."
(( rc == 0 )) || echo "::warning::Second review (OCR) ended with code $rc (status $status): part of the diff may not have been reviewed."
# Only a whole review is kept: a partial one is tried again next time.
if [[ -n $cache ]] && (( reused == 0 && rc == 0 )); then
  mkdir -p "$cache" && cp "$work/review.json" "$cache/$key.json"
  [[ -n "${GITHUB_OUTPUT:-}" ]] && echo "saved=1" >> "$GITHUB_OUTPUT"
fi

dir=$(dirname "$0")
out=$(node "$dir/ocr-report.mjs" "$work/review.json" "$work/summary.md") || skipped "The OCR result could not be read." "No se pudo leer el resultado de OCR."
printf '%s\n' "$out"
[[ -n "${GITHUB_STEP_SUMMARY:-}" ]] && cat "$work/summary.md" >> "$GITHUB_STEP_SUMMARY"

post "$work/summary.md"

critical=$(sed -nE 's/^critical=([0-9]+).*/\1/p' <<< "$out" | tail -n1)
build=$(sed -nE 's/^critical=.* build=([0-9]+).*/\1/p' <<< "$out" | tail -n1)
if (( ${build:-0} > 0 )); then
  echo "::warning::$build critical finding(s) only claim the code does not build: the build decides (the required check), not the review."
  critical=$(( ${critical:-0} - build ))
fi
if (( ${critical:-0} > 0 )); then
  if [[ "${DISMISSED:-0}" == 1 ]]; then
    echo "::warning::$critical critical finding(s) dismissed by the human (aes:review-dismissed)."
  else
    echo "::error::Second review: $critical new critical finding(s). Fix them (a FAIL cycle) or, if it is a false positive, the human dismisses it with aes:review-dismissed (AES 05 §7.1)."
    exit 1
  fi
fi
exit 0

#!/usr/bin/env bash
# AES — The project's stack adapter (standard/05 §14, 2.5). The ONLY place that knows the stack.
#
# AES's scripts and workflows know no language: they call this adapter. The orchestrator writes it at
# inception with the aes-stack skill (recipes in .claude/skills/aes-stack/references/ecosystems.md) and
# changes it, in a spec/ PR, before the first code of a new ecosystem or language arrives. ci/stack-check.sh
# (AES) fails CI if the repository contains an ecosystem or a language this file does not declare, if a
# declared package ecosystem has no audit, or if a declared tool is missing: the stack never fails open.
#
# Contract:
#   ECOSYSTEMS    the package managers in use (ids of ci/ecosystems.tsv, kind pkg)
#   LANGUAGES     the source languages in use (ids, kind lang)
#   TOOLS         the commands the functions below need (checked by stack-check.sh and aes-doctor.sh)
#   <eco>_audit   one per ecosystem: receives the tracked files of that ecosystem (manifests and
#                 lockfiles) as arguments; exit ≠ 0 if there are vulnerabilities at AES_AUDIT_LEVEL
#   stack_validate  build, lint and tests of everything (what `bash ci/validate.sh` runs)
#   stack_task      lint and tests of what a task's change can break (the role's gate runs it, 2.25.0)
#   stack_setup   optional: local installs a fresh clone needs (npm ci…). CI installs runtimes with
#                 .github/actions/aes-stack (the same action in aes.yml and aes-audit.yml)
#
# Libraries and frameworks inside an ecosystem (Material UI, Ant Design, Rails, Expo…) change nothing
# here: the ecosystem's validate and audit already cover them.
#
# Usage: bash ci/stack.sh validate | audit | setup | declared | tools | functions
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 2

# ---------- The project's declaration (ADR-001: Rust workspace + Playwright acceptance runner) ----------
# cargo: the workspace (server, worker, desktop client, UI driver). npm: only tests/acceptance (Playwright
# Test, the acceptance runner AES reads). SQL: SQLx migrations applied by the Postgres integration tests.
# Until EN-001 commits Cargo.toml and tests/acceptance, the blocks
# below have nothing to build: each one runs as soon as its manifest exists, and never skips a check then.
ECOSYSTEMS=(cargo npm)
LANGUAGES=(rust typescript sql)
TOOLS=(cargo cargo-audit node npm)

# cargo: one audit per Cargo.lock (they arrive as arguments with the manifests).
# An advisory is ignored only when its crate is in the lockfile but in no target's build graph
# (EN-001 D-11: sqlx 0.8 records its MySQL and SQLite drivers in Cargo.lock without compiling them).
# Each ignored advisory is printed; a crate that enters the build makes the audit fail again.
cargo_audit() {
  local f dir report vuln id pkg ignores status=0
  for f in "$@"; do
    [[ "$f" == *Cargo.lock ]] || continue
    dir=$(dirname "$f")
    echo "== cargo audit ($f)"
    report=$(cargo audit --file "$f" --json 2>/dev/null) || true
    [[ -n "$report" ]] || report='{}'
    ignores=()
    while IFS=$'\t' read -r id pkg; do
      [[ -n "$id" ]] || continue
      if [[ -z "$(cargo tree -q --manifest-path "$dir/Cargo.toml" --target all -i "$pkg" 2>/dev/null)" ]]; then
        echo "   $id ignored: $pkg is in $f but in no target's build graph"
        ignores+=(--ignore "$id")
      fi
    done < <(jq -r '.vulnerabilities.list[]? | [.advisory.id, .package.name + "@" + .package.version] | @tsv' <<< "$report")
    cargo audit --file "$f" "${ignores[@]}" || status=1
  done
  return $status
}

# npm: each folder with a lockfile (tests/acceptance).
npm_audit() {
  local f status=0
  for f in "$@"; do
    [[ "$f" == *package-lock.json ]] || continue
    echo "== npm audit --audit-level=${AES_AUDIT_LEVEL:-high} ($(dirname "$f"))"
    npm audit --prefix "$(dirname "$f")" --audit-level="${AES_AUDIT_LEVEL:-high}" || status=1
  done
  return $status
}

stack_setup() {
  local f
  for f in $(git ls-files -- '*package-lock.json' | grep -vE '(^|/)node_modules/|^\.claude/|^\.opencode/'); do
    npm ci --prefix "$(dirname "$f")" --no-audit --no-fund
  done
}

# Format, comment width and the acceptance suite's types: what needs no Rust build.
stack_format() {
  if [[ -f Cargo.toml ]]; then
    cargo fmt --all --check || return 1
    bash ci/aes-comment-width.sh 100 crates || return 1
  fi
  if [[ -f tests/acceptance/package.json ]]; then
    (cd tests/acceptance && npx prettier --check . && npx tsc --noEmit) || return 1
  fi
}

# The quick checks (no tests) every commit passes on its own (ci/aes-each-commit.sh). Clippy also
# compiles the tests, so a commit whose tests do not build is refused too (CH-018).
stack_quick() {
  stack_format || return 1
  if [[ -f Cargo.toml ]]; then
    cargo clippy --workspace --all-targets --locked -- -D warnings || return 1
  fi
}

stack_validate() {
  # One block per part of the product. Every command that exists must pass; none is optional in silence.
  # SQL migrations (migrations/) are applied by the server's integration tests against a real Postgres.
  if [[ -f Cargo.toml ]]; then
    cargo fmt --all --check || return 1
    bash ci/aes-comment-width.sh 100 crates || return 1
    bash ci/client-deps.sh || return 1
    cargo clippy --workspace --all-targets --locked -- -D warnings || return 1
    # The binaries the acceptance fixture starts (aes-harness rule 3: never cargo run in a test).
    cargo build --workspace --locked || return 1
    cargo test --workspace --locked || return 1
  fi
  if [[ -f tests/acceptance/package.json ]]; then
    (cd tests/acceptance && npm ci --no-audit --no-fund && npx prettier --check . && npx tsc --noEmit) || return 1
  fi
}


# What a task's change can break: its crates and every crate that depends on them (ci/aes-crates.sh). The role's gate
# runs it when the programmer ends; CI runs everything. $1 is the task's base.
stack_task() {
  local crates
  crates=$(bash ci/aes-crates.sh "$1") || return 1
  if [[ "$crates" == all ]]; then stack_validate; return; fi
  # Not stack_quick: its Clippy covers the whole workspace, and the one below covers these crates.
  stack_format || return 1
  [[ -n "$crates" ]] || return 0
  # shellcheck disable=SC2086  # several -p <crate>
  cargo clippy $crates --all-targets --locked -- -D warnings || return 1
  # shellcheck disable=SC2086
  cargo test $crates --locked || return 1
}

# ---------- end of the project's declaration ----------

# Below: the contract's mechanics. Do not adapt.
files_of() {  # the tracked files of a package ecosystem, by ci/ecosystems.tsv
  local re
  re=$(awk -F'\t' -v id="$1" '$1 == id && $2 == "pkg" { print $3 }' ci/ecosystems.tsv)
  [[ -n "$re" ]] || return 0
  git ls-files | grep -E "$re" | grep -vE '(^|/)node_modules/|^\.claude/|^\.opencode/|^\.aes/' || true
}

case "${1:-}" in
  validate) stack_validate ;;
  setup) declare -F stack_setup >/dev/null && stack_setup ;;
  quick) if declare -F stack_quick >/dev/null; then stack_quick; else echo "no stack_quick"; fi ;;
  audit)
    status=0
    for eco in "${ECOSYSTEMS[@]}"; do
      if ! declare -F "${eco}_audit" >/dev/null; then
        echo "::error::ci/stack.sh declares the ecosystem $eco but has no ${eco}_audit: an ecosystem without an audit is never green (AES 05 §14)."
        status=1; continue
      fi
      mapfile -t files < <(files_of "$eco")
      (( ${#files[@]} )) || { echo "== $eco: no files of it in the repository"; continue; }
      "${eco}_audit" "${files[@]}" || status=1
    done
    exit $status ;;
  declared) echo "ecosystems: ${ECOSYSTEMS[*]}"; echo "languages: ${LANGUAGES[*]}" ;;
  tools) printf '%s\n' "${TOOLS[@]}" ;;
  functions) declare -F | awk '{ print $3 }' ;;
  *) sed -n '2,24p' "$0" >&2; exit 2 ;;
esac

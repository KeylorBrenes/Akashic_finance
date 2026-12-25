#!/usr/bin/env bash
# AES — The crates a change can break (2.25.0), for stack_task in ci/stack.sh of a Rust workspace.
#
# Prints, for the files changed since <base>, "-p <crate>…": the crates they belong to and every crate of the
# workspace that depends on them, directly or not. "all" when a file belongs to no crate (the lockfile, the root
# manifest, a migration): test the whole workspace. Nothing when only documents changed.
#
# Usage: bash ci/aes-crates.sh <base>
set -euo pipefail
base=${1:?Usage: aes-crates.sh <base>}
cd "$(git rev-parse --show-toplevel)"
git rev-parse -q --verify "$base^{commit}" >/dev/null || { echo "aes-crates: $base is not a commit." >&2; exit 2; }
changed=$(git diff --name-only --no-renames "$base...HEAD" \
  | grep -vE '^(docs|specs|\.claude|\.agents|\.codex|\.github|\.opencode|\.opencodereview)/|^[^/]*\.md$' || true)
[[ -n "$changed" ]] || exit 0
[[ -f Cargo.toml ]] || { echo all; exit 0; }
cargo metadata --no-deps --format-version 1 | jq -r --arg changed "$changed" '
  def slashes: gsub("\\\\"; "/");
  ((.workspace_root | slashes) + "/") as $root
  | [.packages[] | { name, dir: (.manifest_path | slashes | ltrimstr($root) | rtrimstr("Cargo.toml")),
                     uses: [.dependencies[] | select(.path) | .name] }] as $crates
  | [$changed | split("\n")[] | . as $file
     | [$crates[] | select(.dir != "" and (.dir as $d | $file | startswith($d)))] | max_by(.dir | length) | .name] as $own
  | if any($own[]; . == null) then "all"
    else ($own | unique | until(
        . as $known | all($crates[]; (.name | IN($known[])) or (any(.uses[]; IN($known[])) | not));
        . as $known | $known + [$crates[] | select(any(.uses[]; IN($known[]))) | .name] | unique)
      | map("-p " + .) | join(" "))
    end'

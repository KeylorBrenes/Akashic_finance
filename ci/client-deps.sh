#!/usr/bin/env bash
# The desktop client never depends on server crates (docs/architecture.md, ADR-001): among the
# workspace's own packages, a client crate may depend only on the ones listed in ALLOWED.
# Run by ci/stack.sh validate. Exit 1 with one line per forbidden dependency.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[[ -f Cargo.toml ]] || exit 0

CLIENT="akashic-ui akashic-desktop finanzas-ui finanzas-ui-driver"
ALLOWED="finanzas-contract akashic-ui akashic-desktop finanzas-ui"

meta=$(cargo metadata --format-version 1 --no-deps --locked)
members=$(jq -r '.packages[].name' <<< "$meta")
status=0
for crate in $CLIENT; do
  grep -qx "$crate" <<< "$members" || continue
  deps=$(jq -r --arg c "$crate" '.packages[] | select(.name == $c) | .dependencies[].name' <<< "$meta" | sort -u)
  for dep in $deps; do
    grep -qx "$dep" <<< "$members" || continue
    if ! grep -qw -- "$dep" <<< "$ALLOWED"; then
      echo "client-deps: $crate depends on $dep; the client may only use $ALLOWED (over HTTP)."
      status=1
    fi
  done
done
exit $status

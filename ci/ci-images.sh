#!/usr/bin/env bash
# CI's own copies of its container images (CH-019). Anonymous pulls are limited per IP address, and
# GitHub's runners share theirs: CI pulls each image from ghcr.io, signed in with the job's token.
#
# Usage: ci-images.sh pull <source image>…      leaves each image under both names, its source's and its copy's
#        ci-images.sh contexts <source image>…  prints the build-contexts that replace each FROM with its copy
#        ci-images.sh sync                      refreshes every copy in ci-images.txt (ci-images.yml)
#
# pull and contexts fall back to the source with a warning: a missing copy never fails CI by itself.
# Environment: GITHUB_REPOSITORY, GITHUB_ACTOR, GHCR_TOKEN, CI_IMAGES_WAIT (seconds between sync's retries).
set -uo pipefail
list="$(dirname "${BASH_SOURCE[0]}")/ci-images.txt"
cmd=${1:-}; shift || true
case "$cmd" in
  pull|contexts) (( $# )) || { echo "ci-images: $cmd needs at least one image." >&2; exit 2; } ;;
  sync) ;;
  *) sed -n '5,7p' "$0" >&2; exit 2 ;;
esac

mapfile -t images < <(sed -E 's/#.*//; s/[[:space:]]+//g; /^$/d' "$list")
(( ${#images[@]} )) || { echo "ci-images: $list lists no images." >&2; exit 2; }
for image in "$@"; do
  [[ " ${images[*]} " == *" $image "* ]] || { echo "ci-images: $image is not in ci/ci-images.txt." >&2; exit 2; }
done
# The local pre-push CI (act) has no token.
if [[ -n "${ACT:-}" && "$cmd" != sync ]]; then exit 0; fi

: "${GITHUB_REPOSITORY:?}"
copy_of() { echo "ghcr.io/${GITHUB_REPOSITORY,,}/${1#*/}"; }
login() { docker login ghcr.io -u "${GITHUB_ACTOR:-}" --password-stdin <<< "${GHCR_TOKEN:-}" >&2; }

pull() {
  local image copy
  for image in "$@"; do
    copy=$(copy_of "$image")
    if docker pull "$copy"; then
      docker tag "$copy" "$image"
    else
      echo "::warning::No copy of $image in ghcr.io: pulling it from its source (CH-019)."
      if docker pull "$image"; then docker tag "$image" "$copy"
      else echo "::warning::$image could not be pulled from its source either."; fi
    fi
  done
}

contexts() {
  local image copy
  for image in "$@"; do
    copy=$(copy_of "$image")
    if docker buildx imagetools inspect "$copy" > /dev/null; then echo "$image=docker-image://$copy"
    else echo "::warning::No copy of $image in ghcr.io: the build uses its source (CH-019)." >&2; fi
  done
}

pull_source() {
  local try wait=${CI_IMAGES_WAIT:-30}
  for try in 1 2 3 4 5; do
    docker pull --platform linux/amd64 "$1" && return 0
    (( try == 5 )) || sleep $(( wait * try ))
  done
  return 1
}

sync() {
  local image copy failed=0
  for image in "${images[@]}"; do
    copy=$(copy_of "$image")
    if pull_source "$image" && docker tag "$image" "$copy" && docker push "$copy"; then
      echo "Updated: $copy"
    else
      echo "::error::$image was not updated: its previous copy, if any, stays (CH-019)."
      failed=1
    fi
  done
  return $failed
}

if ! login; then
  [[ "$cmd" != sync ]] || { echo "::error::Could not sign in to ghcr.io: no copy was updated."; exit 1; }
  echo "::warning::Could not sign in to ghcr.io (CH-019)." >&2
fi
case "$cmd" in
  pull) pull "$@"; exit 0 ;;
  contexts) contexts "$@"; exit 0 ;;
  sync) sync ;;
esac

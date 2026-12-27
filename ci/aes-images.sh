#!/usr/bin/env bash
# AES — CI's own copies of its container images (2.26.0).
#
# Anonymous pulls are limited per IP address and GitHub's runners share theirs, so a check failed for "Data limit
# exceeded" or "toomanyrequests" with nothing wrong in the change (Akashic_salud: 4 times on 2026-12-26). CI keeps a copy
# of each image of ci/aes-images.txt in ghcr.io, where it signs in with the job's token, and pulls that one.
#
# Usage: aes-images.sh pull [<image>…]   leaves each image of the list ready under its own name: from the copy, or else
#                                        from its source or a mirror of it. It never fails CI by itself
#        aes-images.sh sync              refreshes every copy (aes-images.yml: when the list changes, and every week)
#        aes-images.sh missing           the images the repository uses that are not in the list
# Environment: GITHUB_REPOSITORY, GITHUB_ACTOR, GHCR_TOKEN; AES_IMAGES_WAIT (seconds between two rounds, 10)
set -uo pipefail
list=ci/aes-images.txt
listed() { [[ -f $list ]] && sed -E 's/#.*//; s/[[:space:]]+//g; /^$/d' "$list"; }

# The images the repository names, with their tag. One pinned by digest is left out: a copy cannot take its name.
used() {
  git grep -hoIE '(public\.ecr\.aws|docker\.io|quay\.io|mcr\.microsoft\.com|mirror\.gcr\.io)/[a-z0-9][a-z0-9._/-]*:[A-Za-z0-9_][A-Za-z0-9._-]*(@sha256)?' \
    -- . ':!docs' ':!.claude' ':!.agents' ':!*.md' ':!ci/aes-*' 2>/dev/null
  git grep -hIE '^[[:space:]]*(image:|FROM([[:space:]]+--platform=[^[:space:]]+)?)[[:space:]]+[^[:space:]]+:[^[:space:]]+' -- '*compose*.y*ml' '*Dockerfile*' '.github/workflows' 2>/dev/null \
    | sed -E "s/^[[:space:]]*(image:|FROM)[[:space:]]+(--platform=[^[:space:]]+[[:space:]]+)?[\"']?([^[:space:]\"']+).*/\3/"
}

# The same image in other places. Docker's official ones are also at Amazon and in Google's mirror of Docker Hub, which
# has the rest of Docker Hub too. Each place has its own limit.
places() {  # places <image>
  local name=$1
  echo "$1"
  name=${name#docker.io/}; name=${name#public.ecr.aws/docker/}; name=${name#mirror.gcr.io/}
  [[ "$name" == */* ]] || name=library/$name
  [[ "${name%%/*}" != *.* ]] || return 0        # another registry's
  { echo "mirror.gcr.io/$name"; [[ $name != library/* ]] || echo "public.ecr.aws/docker/$name"; echo "docker.io/$name"; } | grep -vxF "$1"
}
fetch() {  # fetch <image> <rounds>: leaves it under its name, from the first place that gives it
  local try place
  for (( try = 1; try <= $2; try++ )); do
    while IFS= read -r place; do
      docker pull -q --platform linux/amd64 "$place" >/dev/null && { [[ "$place" == "$1" ]] || docker tag "$place" "$1"; } && { echo "$1: from $place"; return 0; }
    done < <(places "$1")
    (( try == $2 )) || sleep $(( ${AES_IMAGES_WAIT:-10} * try ))
  done
  return 1
}
copy_of() { local n=$1; [[ "${n%%/*}" != *.* ]] || n=${n#*/}; echo "ghcr.io/${GITHUB_REPOSITORY,,}/$n"; }
login() { docker login ghcr.io -u "${GITHUB_ACTOR:-aes}" --password-stdin <<< "${GHCR_TOKEN:-}" >/dev/null 2>&1; }

case "${1:-}" in
  missing) comm -23 <(used | grep -vE '@sha256|\$' | sort -u) <(listed | sort -u); exit 0 ;;
  pull|sync) cmd=$1; shift ;;
  *) sed -n '8,12p' "$0" >&2; exit 2 ;;
esac
mapfile -t images < <(if (( $# )); then printf '%s\n' "$@"; else listed; fi)
(( ${#images[@]} )) || { echo "No images in $list."; exit 0; }
# The local copy of CI (act) has no token, and this machine's address is its own.
[[ -z "${ACT:-}" ]] || exit 0
: "${GITHUB_REPOSITORY:?}"

signed=1; login || signed=0
if [[ $cmd == pull ]]; then
  for image in "${images[@]}"; do
    copy=$(copy_of "$image")
    if (( signed )) && docker pull -q "$copy" >/dev/null 2>&1; then docker tag "$copy" "$image"; echo "$image: from CI's own copy"
    elif fetch "$image" 3; then (( $# )) || echo "::notice::$image has no copy of its own yet: it comes from its source (aes-images.yml makes it when ci/aes-images.txt reaches dev)."
    else echo "::warning::$image could not be pulled from anywhere: what uses it will try once more."; fi
  done
  exit 0
fi
(( signed )) || { echo "::error::Could not sign in to ghcr.io: no copy was refreshed."; exit 1; }
bad=0
for image in "${images[@]}"; do
  copy=$(copy_of "$image")
  if [[ "$image" == *@sha256:* ]]; then echo "::error::$image is pinned by digest, and a copy cannot take that name: leave it out of $list."; bad=1
  elif fetch "$image" 5 && docker tag "$image" "$copy" && docker push -q "$copy" >/dev/null; then echo "Refreshed: $copy"
  else echo "::error::$image was not refreshed: its earlier copy, if any, stays."; bad=1; fi
done
exit $bad

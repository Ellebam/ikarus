#!/bin/bash
# Does what common.sh does, in a container where no program of the release has a network: fork/closed.sh <release with our changes> <box>
# It needs Docker. The container sees the release and the folder fork/, and no variable of the caller.
set -euo pipefail
[ "$#" = 2 ] || { echo "usage: fork/closed.sh <release with our changes> <box>" >&2; exit 1; }
fork=$(cd "$(dirname "$0")" && pwd)
# Docker would leave files out without a word.
[ ! -e "$1/.dockerignore" ] || { echo "the release brings a .dockerignore, so the container would not see all of it" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -r -- "${work:?}"' EXIT
docker build --progress plain --build-context release="$1" --output "$work/out" -f "$fork/common.Dockerfile" "$fork" >"$work/build" 2>&1 && built=0 || built=$?
grep -oE '[a-z-]+: exit [0-9]+ after .*' "$work/build" || true
if [ "$built" != 0 ]; then
    grep -E '^#[0-9]+ (ERROR|[0-9.]+ +[0-9]+ )' "$work/build" | cut -c1-200 || true
    exit 1
fi
mkdir -p "$(dirname "$2")"
mv "$work/out/common" "$2"
cat "$work/out/sums" >>"${GITHUB_OUTPUT:-/dev/stdout}"

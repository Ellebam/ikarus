#!/usr/bin/env bash
# Builds the server of Ikarus and tries it as a service beside Orca in a closed container: no network, no mount, no secret.
# It needs the program ikarus, built by CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p slop, or another one in IKARUS_PROGRAM.
# Usage: fork/linux/run.sh [faults], where faults also shows that every check turns red
set -euo pipefail
fork=$(cd "$(dirname "$0")/.." && pwd)
name=${IKARUS_CONTAINER:-ikarus-fork-linux-$$}
program=${IKARUS_PROGRAM:-$fork/../target/debug/slop}
[ -x "$program" ] || { echo "$program is missing, build it first" >&2; exit 1; }
work=$(mktemp -d)
made=
finish() {
    [ -z "$made" ] || docker rm -f "$name" >/dev/null
    rm -r -- "${work:?}"
}
trap finish EXIT

node "$fork/source.mjs" out "$work/release"
mkdir "$work/made"
node "$fork/source.mjs" values >"$work/made/source.json"
tree=$(git -C "$work/release" rev-parse 'HEAD^{tree}')
# This Git folder points into the repository, which the build cannot see, so the build makes its own.
rm -r -- "${work:?}/release/.git"
docker build --progress plain --build-context release="$work/release" --build-context made="$work/made" --build-arg TREE="$tree" \
    -t "$name:run" -f "$fork/linux/Dockerfile" "$fork" >"$work/build" 2>&1 && built=0 || built=$?
grep -oE '[a-z-]+: exit [0-9]+ after .*' "$work/build" || true
if [ "$built" != 0 ]; then
    grep -E '^#[0-9]+ (ERROR|[0-9.]+ +[0-9]+ )' "$work/build" | cut -c1-200 || true
    exit 1
fi
docker run -d --name "$name" --hostname closed --network none --cgroupns=private \
    --security-opt writable-cgroups=true --tmpfs /run --tmpfs /run/lock --tmpfs /tmp "$name:run" >/dev/null
made=yes
# A process that docker puts in while systemd starts keeps it from switching the memory groups on, so look from outside.
started() {
    for _ in $(seq 200); do
        docker top "$name" | grep systemd-logind >/dev/null && return
        sleep 0.3
    done
}
started
docker cp -q "$program" "$name:/usr/local/bin/ikarus"
# Each case has its own account with its own address, so several run at the same time. Each takes up to 3 GB.
try() {
    docker exec "$name" timeout 600 node /src/fork/linux/service.mjs "$1" >"$work/$1" 2>&1 || echo "$1" >>"$work/failed"
    cat "$work/$1"
}
export -f try
export name work
printf '%s\n' memory plain twice changed signout restart killed-{start,restart}-{all,main} killed-update commands notes programs port groups reboot |
    xargs -P "${IKARUS_CASES:-4}" -I{} bash -c 'try {}'
docker restart -t 20 "$name" >/dev/null
started
try rebooted
failed=0
[ ! -e "$work/failed" ] || failed=1
[ "${1:-}" != faults ] || docker exec "$name" node /src/fork/linux/faults.mjs || failed=1
exit "$failed"

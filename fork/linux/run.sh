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
made=()
finish() {
    [ "${#made[@]}" = 0 ] || docker rm -f "${made[@]}" >/dev/null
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
# A process that docker puts in while systemd starts keeps it from switching the memory groups on, so look from outside.
started() {
    for _ in $(seq 200); do
        docker top "$1" | grep systemd-logind >/dev/null && return
        sleep 0.3
    done
}
# A computer of its own. The words after its name are for docker, for example how much memory it has.
computer() {
    docker run -d --name "$1" --hostname closed --network none --cgroupns=private \
        --security-opt writable-cgroups=true --tmpfs /run --tmpfs /run/lock --tmpfs /tmp "${@:2}" "$name:run" >/dev/null
    made+=("$1")
    started "$1"
    docker cp -q "$program" "$1:/usr/local/bin/ikarus"
}
computer "$name"
# Each case has its own account with its own address, so several run at the same time. Each takes up to 3 GB.
try() {
    docker exec "${2:-$name}" timeout 600 node /src/fork/linux/service.mjs "$1" >"$work/$1" 2>&1 || echo "$1" >>"$work/failed"
    cat "$work/$1"
}
export -f try
export name work
printf '%s\n' memory plain twice changed chats chats-inside signout restart killed-{start,restart}-{all,main} killed-update commands notes programs port groups reboot |
    xargs -P "${IKARUS_CASES:-4}" -I{} bash -c 'try {}'
docker restart -t 20 "$name" >/dev/null
started "$name"
try rebooted
for size in tiny=2g small=3g; do
    computer "$name-${size%=*}" --memory "${size#*=}" --memory-swap "${size#*=}"
    try "${size%=*}" "$name-${size%=*}"
done
failed=0
[ ! -e "$work/failed" ] || failed=1
[ "${1:-}" != faults ] || docker exec "$name" node /src/fork/linux/faults.mjs || failed=1
exit "$failed"

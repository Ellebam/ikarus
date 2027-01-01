#!/usr/bin/env bash
# Builds the server of Ikarus and tries it as a service beside Orca in a closed container: no network, no mount, no secret.
# Usage: fork/linux/run.sh [faults], where faults also shows that every check turns red
set -euo pipefail
fork=$(cd "$(dirname "$0")/.." && pwd)
name=${IKARUS_CONTAINER:-ikarus-fork-linux-$$}
work=$(mktemp -d)
made=
finish() {
    [ -z "$made" ] || docker rm -f "$name" >/dev/null
    rm -r -- "${work:?}"
}
trap finish EXIT

docker build --progress plain -t "$name:run" -f "$fork/linux/Dockerfile" "$fork" >"$work/build" 2>&1 && built=0 || built=$?
grep -oE '[a-z-]+: exit [0-9]+ after .*' "$work/build" || true
if [ "$built" != 0 ]; then
    grep -E '^#[0-9]+ (ERROR|[0-9.]+ +[0-9]+ )' "$work/build" | cut -c1-200 || true
    exit 1
fi
docker run -d --name "$name" --hostname closed --network none --cgroupns=private \
    --security-opt writable-cgroups=true --tmpfs /run --tmpfs /run/lock --tmpfs /tmp "$name:run" >/dev/null
made=yes
# A process that docker puts in while systemd starts keeps it from switching the memory groups on, so look from outside.
for _ in $(seq 100); do
    docker top "$name" | grep systemd-logind >/dev/null && break
    sleep 0.3
done
# Each case has its own account with its own address, so all run at the same time.
failed=0
jobs=()
for case in groups memory; do
    docker exec "$name" timeout 600 node /src/fork/linux/service.mjs "$case" >"$work/$case" 2>&1 &
    jobs+=($!)
done
for job in "${jobs[@]}"; do wait "$job" || failed=1; done
cat "$work/groups" "$work/memory"
[ "${1:-}" != faults ] || docker exec "$name" node /src/fork/linux/faults.mjs || failed=1
exit "$failed"

#!/usr/bin/env bash
# Sets up an empty Linux in a closed container: no network, no mount, no extra right, no secret.
# Usage: empty-linux.sh <program> [result file]
set -euo pipefail
program=$(realpath "$1")
result=${2:-/dev/stdout}
here=$(cd "$(dirname "$0")/empty-linux" && pwd)
name="ikarus-empty-linux-$$"

docker build -q -t "$name" "$here" >/dev/null
finish() {
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker rmi "$name" >/dev/null 2>&1 || true
}
trap finish EXIT
docker run -d --name "$name" --hostname empty --network none --cgroupns=private \
    --security-opt writable-cgroups=true --tmpfs /run --tmpfs /run/lock --tmpfs /tmp "$name" >/dev/null
docker cp -q "$program" "$name:/opt/ikarus"
docker exec "$name" chmod 755 /opt/ikarus /opt/play.sh
as() {
    local user=$1 uid
    shift
    uid=$(docker exec "$name" id -u "$user")
    docker exec -u "$user" -w "/home/$user" -e "HOME=/home/$user" -e "XDG_RUNTIME_DIR=/run/user/$uid" \
        -e "PATH=/home/$user/.local/bin:/usr/bin:/bin" "$name" bash /opt/play.sh "$@"
}
for _ in $(seq 100); do
    docker exec "$name" sh -c 'for n in 1 2 3 4 5 6 7 8 9 10 11 12 13; do test -S "/run/user/$(id -u demo$n)/bus" || exit 1; done' && break
    sleep 0.1
done

work=$(mktemp -d)
trap 'finish; rm -r -- "${work:?}"' EXIT
# Each part has its own login with its own home and timers, so all run at the same time.
jobs=()
part() {
    local file=$1
    shift
    as "$@" >"$work/$file" 2>&1 &
    jobs+=($!)
}
part 1-tidy demo1 tidy
part 2-untidy demo2 untidy
part 4-off demo9 off
part 5-notes demo10 notes
part 7-bots demo13 bots
part 6-moved1 demo11 moved agents
part 6-moved2 demo12 moved commands
for n in 1 2 3 4 5 6; do part "3-stopped$n" "demo$((n + 2))" stopped "$n" 6; done
failed=0
for job in "${jobs[@]}"; do wait "$job" || failed=1; done
cat "$work"/*
[ "$failed" = 0 ] || exit 1
steps=$(sed -n 's/^Only you can do this (\([0-9]*\)).*/\1/p' "$work/1-tidy")
printf 'Steps by hand on an empty Linux: %s\n' "${steps:?the list is missing}" >>"$result"

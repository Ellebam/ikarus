#!/usr/bin/env bash
# Runs Orca's own tests against Ikarus in a closed container, on any computer with Docker: no network, no mount, no secret.
# Usage: app-tests/run.sh unit [--since=<commit>] [--shard=1/6] [--only=base|ours] [test files of the release]
# With --since only the tests run that the changes since that commit reach, and all when that is not clear.
# The results stay in the folder that the last line names, or in RESULTS. WORKERS says how many tests run at the same time.
# After MINUTES, 35 with the build counted in, it stops the tests and still brings what they wrote.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
kind=${1:-}
if [ "$kind" != unit ]; then
    sed -n 2,7p "$0"
    exit 2
fi
shift
minutes=${MINUTES:-35}
[[ $minutes =~ ^[1-9][0-9]{0,3}$ ]] || { echo "BROKEN cannot use MINUTES=$minutes, it takes 1 to 9999"; exit 2; }
changed=()
case ${1:-} in
    --since=*)
        if ! list=$("$here/app-tests/changed.sh" "${1#--since=}"); then
            echo "BROKEN cannot use $1"
            exit 2
        fi
        changed=(-e "CHANGED=$list")
        shift
        for one in "$@"; do
            [[ $one == -* ]] || { echo "BROKEN cannot use $one beside --since, which chooses the test files itself"; exit 2; }
        done
        ;;
esac
name=ikarus-app-tests-$$
results=${RESULTS:-$(mktemp -d)}
mkdir -p "$results"
trap 'docker rm -f "$name" >/dev/null 2>&1 || true' EXIT

started=$SECONDS
if ! docker build --progress plain -t ikarus-app-tests -f "$here/app-tests/Dockerfile" "$here" >"$results/build.log" 2>&1; then
    tail -n 60 "$results/build.log"
    echo "BROKEN the build failed, see $results/build.log"
    exit 3
fi
echo "build: $((SECONDS - started)) s"
left=$((minutes * 60 - SECONDS + started))
if [ "$left" -le 0 ]; then
    echo "BROKEN the build used up all the time"
    exit 3
fi
code=0
docker run --name "$name" --init --network none --shm-size 1g -e WORKERS="${WORKERS:-2}" ${changed[@]+"${changed[@]}"} \
    ikarus-app-tests timeout -k 30 "$left" node "/app/app-tests/$kind.mjs" "$@" || code=$?
docker cp -q "$name:/out/." "$results"
if [ "$code" = 124 ] || [ "$code" = 137 ]; then
    echo "BROKEN stopped after $minutes minutes" | tee -a "$results/summary.md"
    code=3
fi
if [ -n "${GITHUB_STEP_SUMMARY:-}" ] && [ -f "$results/summary.md" ]; then
    cat "$results/summary.md" >>"$GITHUB_STEP_SUMMARY"
fi
echo "results: $results"
exit "$code"

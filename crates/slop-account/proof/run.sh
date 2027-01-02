#!/bin/bash
# Proves the account service with the unchanged command, server and relay of Orca, on Linux with Docker.
# run.sh [PART]... runs these parts at the same time, each in a closed container of its own.
# IKARUS_PROOF_PROGRAM names another program to try, such as one with a planted fault.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
name=${IKARUS_PROOF_NAME:-ikarus-account-proof}
parts=("$@")
first=(round clock lost skew:pc1 skew:service skew:relay theft moved cross doors full key kill:start kill:yes kill:code kill:sign-in kill:renewal kill:relay kill:sign-out)
# A plus sign runs a part with the second proof. The yes takes longest there, so it runs in three pieces.
second=("${first[@]/#/+}")
second=("${second[@]/#+kill:yes/+kill:yes:writes}" +kill:yes:syncs +kill:yes:sends)
[ ${#parts[@]} -gt 0 ] || parts=("${first[@]}" accounts second passes away push attack calls-out "${second[@]}")
base() { sed -n "s/^    \"$1\": \"\(.*\)\".*/\1/p" "$root/fork/brand.json"; }

program=${IKARUS_PROOF_PROGRAM:-}
if [ -z "$program" ]; then
  (cd "$root" && cargo build -q --locked -p slop-account)
  program=${CARGO_TARGET_DIR:-$root/target}/debug/ikarus-account
fi
docker build -q -t "$name" --build-arg TAG="$(base tag)" --build-arg COMMIT="$(base commit)" - <"$here/Dockerfile" >/dev/null
out=$(mktemp -d)
trap 'rm -rf "${out:?}"' EXIT

part() {
  docker run --rm --name "$name-${1//[:+]/-}" --network none --tmpfs /t/small:size=1m --memory 4g --cpus 4 --pids-limit 2000 \
    --add-host login.ikarus.test:127.0.0.1 --add-host relay.ikarus.test:127.0.0.1 --add-host private.ikarus.test:127.0.0.2 --add-host project.ikarus.test:127.0.0.3 \
    -v "$here:/t/proof:ro" -v "$program:/t/ikarus-account:ro" "$name" "$1" >"$out/$1" 2>&1
}

failed=0
# Four at a time leave room for other work on the computer.
for part in "${parts[@]}"; do
  while [ "$(jobs -rp | wc -l)" -ge "${IKARUS_PROOF_PLACES:-4}" ]; do wait -n || failed=1; done
  part "$part" &
done
while [ -n "$(jobs -rp)" ]; do wait -n || failed=1; done
for part in "${parts[@]}"; do cat "$out/$part"; grep -q '^PASS' "$out/$part" || failed=1; done
exit "$failed"

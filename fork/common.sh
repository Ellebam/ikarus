#!/bin/bash
# Builds the part that is the same for every computer and gives it to the next job: fork/common.sh <release with our changes> <box>
# It prints nothing but steps and, in the file of GitHub for outputs, the two checksums of the box.
set -euo pipefail
tree=$(cd "$1" && pwd)
box=$2
mkdir -p "$(dirname "$box")"
box=$(cd "$(dirname "$box")" && pwd)/$(basename "$box")
fork=$(cd "$(dirname "$0")" && pwd)
export CI=true DO_NOT_TRACK=1
. "$fork/steps.sh"
cd "$tree"

step dependencies bash .github/scripts/install-desktop-dependencies.sh
step phone-dependencies pnpm -C mobile install --frozen-lockfile
# Our name and our pictures come first, because everything below builds from the result.
step names node "$fork/names.mjs" "$tree"
step pictures node "$fork/pictures.mjs" "$tree"
step packages pnpm run build:packages

jobs=()
step phone-page pnpm run build:mobile-web & jobs+=($!)
step command bash -c 'node config/scripts/cli-build/build-cli.mjs && pnpm run prepare:cli-output' & jobs+=($!)
step app node config/scripts/development/launch/run-electron-vite-targets-in-parallel.mjs & jobs+=($!)
together "${jobs[@]}"
step web-pages pnpm run build:web-from-renderer:manifest
# Only the next build of the same release needs this folder, so it stays here.
rm -rf "${tree:?}/out/renderer/.vite"
node "$fork/handover.mjs" give common "$tree" "$box" >>"${GITHUB_OUTPUT:-/dev/stdout}"

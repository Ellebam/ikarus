#!/bin/bash
# Builds and packs the Mac app for this computer: fork/mac/build.sh <release with our changes>
set -euo pipefail
tree=$(cd "$1" && pwd)
fork=$(cd "$(dirname "$0")/.." && pwd)
export CI=1 DO_NOT_TRACK=1 CSC_FOR_PULL_REQUEST=true CSC_IDENTITY_AUTO_DISCOVERY=false
unset CSC_LINK CSC_NAME GH_TOKEN GITHUB_TOKEN
cd "$tree"

. "$fork/steps.sh"

together() {
  local failed=0 pid
  for pid in "$@"; do
    wait "$pid" || failed=1
  done
  [ "$failed" = 0 ]
}

step dependencies bash .github/scripts/install-desktop-dependencies.sh
step phone-dependencies pnpm -C mobile install --frozen-lockfile
# Our name in every text that a person reads. It needs the parser of the release, and everything below builds from the result.
step names node "$fork/names.mjs" "$tree"
step pictures node "$fork/pictures.mjs" "$tree"
step packages pnpm run build:packages
# The programs below build side by side and all need this one, so it is there before they start.
step rust bash -c 'cd native && rustup toolchain install'

jobs=()
step native pnpm run build:native & jobs+=($!)
step terminal-host node config/scripts/native-build/build-orca-terminal-host.mjs & jobs+=($!)
step sidecar node config/scripts/native-build/build-orca-sidecar.mjs & jobs+=($!)
step phone-page pnpm run build:mobile-web & jobs+=($!)
together "${jobs[@]}"

jobs=()
step command bash -c 'node config/scripts/cli-build/build-cli.mjs && pnpm run prepare:cli-output' & jobs+=($!)
step app node config/scripts/development/launch/run-electron-vite-targets-in-parallel.mjs & jobs+=($!)
together "${jobs[@]}"
step web-pages pnpm run build:web-from-renderer:manifest

# The plain signature: no key, no account, nothing that leaves this computer.
step electron pnpm run ensure:electron-runtime
step pack pnpm exec electron-builder --config config/electron-builder.config.cjs --mac dir "--$(node -p process.arch)" -c.mac.identity=- --publish never

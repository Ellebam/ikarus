#!/bin/bash
# Builds and packs the Mac app for this computer: fork/mac/build.sh <release with our changes>
# The full output stays in a file. The log only gets step names, times and, after a fault, the places in the files.
set -euo pipefail
tree=$(cd "$1" && pwd)
logs=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/build-logs.XXXXXX")
export CI=1 DO_NOT_TRACK=1 CSC_FOR_PULL_REQUEST=true CSC_IDENTITY_AUTO_DISCOVERY=false
unset CSC_LINK CSC_NAME GH_TOKEN GITHUB_TOKEN
cd "$tree"

places() {
  grep -oE '(config|src|native|mobile|node_modules)/[A-Za-z0-9@._/+-]+:[0-9]+(:[0-9]+)?|error TS[0-9]+|error\[E[0-9]+\]|\bE[A-Z]{4,}\b|exit(ed)?( with)?( code)? [0-9]+' "$1" | sort | uniq -c | sort -rn | head -n 15
}

step() {
  local name=$1 started=$SECONDS code=0
  shift
  "$@" >"$logs/$name.log" 2>&1 || code=$?
  echo "$name: exit $code after $((SECONDS - started)) s"
  if [ "$code" != 0 ]; then
    places "$logs/$name.log" || true
  fi
  return "$code"
}

together() {
  local failed=0 pid
  for pid in "$@"; do
    wait "$pid" || failed=1
  done
  [ "$failed" = 0 ]
}

step dependencies bash .github/scripts/install-desktop-dependencies.sh
step phone-dependencies pnpm -C mobile install --frozen-lockfile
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

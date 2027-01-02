#!/bin/bash
# Builds the helpers for this Mac, packs the app around the common part and gives it to the next job:
# fork/mac/build.sh <release with our changes> <box of the common part> <its two checksums> <box for the app>
set -euo pipefail
tree=$(cd "$1" && pwd)
common=$(cd "$2" 2>/dev/null && pwd) || common=$2
files=$3
list=$4
box=$5
mkdir -p "$(dirname "$box")"
box=$(cd "$(dirname "$box")" && pwd)/$(basename "$box")
fork=$(cd "$(dirname "$0")/.." && pwd)
# Orca asks for the word true. With any other word it skips the first start of two helpers.
export CI=true DO_NOT_TRACK=1 CSC_FOR_PULL_REQUEST=true CSC_IDENTITY_AUTO_DISCOVERY=false
unset CSC_LINK CSC_NAME GH_TOKEN GITHUB_TOKEN

# The box is looked at before anything is built, so a gone or changed one costs no time of a Mac.
node "$fork/handover.mjs" take common "$common" "$tree" "$files" "$list"
. "$fork/steps.sh"
cd "$tree"

step dependencies bash .github/scripts/install-desktop-dependencies.sh
# The helpers hold texts that a person reads, and the package holds our icon.
step names node "$fork/names.mjs" "$tree"
step pictures node "$fork/pictures.mjs" "$tree"
# The programs below build side by side and all need this one, so it is there before they start.
step rust bash -c 'cd native && rustup toolchain install'

jobs=()
step native pnpm run build:native & jobs+=($!)
step terminal-host node config/scripts/native-build/build-orca-terminal-host.mjs & jobs+=($!)
step sidecar node config/scripts/native-build/build-orca-sidecar.mjs & jobs+=($!)
together "${jobs[@]}"

# The plain signature: no key, no account, nothing that leaves this computer.
step electron pnpm run ensure:electron-runtime
step pack pnpm exec electron-builder --config config/electron-builder.config.cjs --mac dir "--$(node -p process.arch)" -c.mac.identity=- --publish never
app=$(echo "$tree"/dist/mac*/Ikarus.app)
echo "the packed app was made of:"
cat "$app/Contents/Resources/ikarus-source.json"
cmp "$tree/src/shared/ikarus/source.json" "$app/Contents/Resources/ikarus-source.json"
node "$fork/handover.mjs" give app "$(dirname "$app")" "$box" >>"${GITHUB_OUTPUT:-/dev/stdout}"

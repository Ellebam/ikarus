#!/bin/bash
# Builds the helpers for this Mac, packs the app around the common part and gives it to the next job:
# fork/mac/build.sh <release with our changes> <box of the common part> <its two checksums> <box for the app> <folder of load.sh and load.mjs>
# The release is code of others, so the whole build runs without a way out of this computer.
set -euo pipefail
[ "${IKARUS_SHUT:-}" = yes ] || IKARUS_SHUT=yes exec "$(dirname "$0")/shut.sh" "$0" "$@"
# The word alone proves nothing. Inside a fence the Mac refuses a second one.
if /usr/bin/curl -sS -o /dev/null --max-time 10 https://1.1.1.1 2>/dev/null || /usr/bin/sandbox-exec -p '(version 1)(allow default)' /usr/bin/true 2>/dev/null; then echo "BROKEN the build has a way out" >&2; exit 3; fi
tree=$(cd "$1" && pwd)
common=$(cd "$2" 2>/dev/null && pwd) || common=$2
files=$3
list=$4
box=$5
load=$(cd "$6" && pwd)
mkdir -p "$(dirname "$box")"
box=$(cd "$(dirname "$box")" && pwd)/$(basename "$box")
fork=$(cd "$(dirname "$0")/.." && pwd)
# Orca asks for the word true. With any other word it skips the first start of two helpers.
export CI=true DO_NOT_TRACK=1 CSC_FOR_PULL_REQUEST=true CSC_IDENTITY_AUTO_DISCOVERY=false
unset CSC_LINK CSC_NAME GH_TOKEN GITHUB_TOKEN
. "$load/env"
# A home of its own, so nothing that an older build left on this Mac gets in.
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup} HOME=$load/home
export ELECTRON_CACHE=$load/electron ELECTRON_BUILDER_CACHE=$load/packer
# The app holds a Node of its own for the terminals. The packer looks for it here before it loads one.
export ORCA_NODE_RUNTIME_CACHE_DIR=$load/node
# Swift closes itself in too, and the Mac refuses a fence inside a fence. Ours is the one that stays.
export PATH=$fork/mac/tools:$PATH
electron=$(node -p 'require(process.argv[1]).electron' "$fork/mac/load.json")
zip=$load/electron.zip

# The box is looked at before anything is built, so a gone or changed one costs no time of a Mac.
node "$fork/handover.mjs" take common "$common" "$tree" "$files" "$list"
# The temporary folder goes with the fence, and a person wants to read the logs after a fault.
export RUNNER_TEMP=${RUNNER_TEMP:-$load}
. "$fork/steps.sh"
cd "$tree"

# The tools that build an addon look for the headers here, and 11 is the form that they expect.
headers() {
  local of=$HOME/.electron-gyp/$electron own
  own=$HOME/Library/Caches/node-gyp/$(node -p process.versions.node) &&
    mkdir -p "$of" "$own/include" &&
    tar -xzf "$load/headers.tar.gz" --strip-components 1 -C "$of" &&
    cp -R "$(dirname "$(node -p process.execPath)")/../include/node" "$own/include/" &&
    echo 11 | tee "$of/installVersion" >"$own/installVersion"
}
# The packer takes this file out of an Electron that it loads itself, but not out of one that it gets.
electron_zip() {
  cp "$load"/electron/*/electron-*.zip "$zip" && zip -qd "$zip" Electron.app/Contents/Resources/default_app.asar
}
step headers headers
step electron-zip electron_zip
step dependencies bash .github/scripts/install-desktop-dependencies.sh
# The helpers hold texts that a person reads, and the package holds our icon.
step names node "$fork/names.mjs" "$tree"
step pictures node "$fork/pictures.mjs" "$tree"

jobs=()
step native pnpm run build:native & jobs+=($!)
step terminal-host node config/scripts/native-build/build-orca-terminal-host.mjs & jobs+=($!)
step sidecar node config/scripts/native-build/build-orca-sidecar.mjs & jobs+=($!)
together "${jobs[@]}"

# The plain signature: no key, no account, nothing that leaves this computer.
step electron pnpm run ensure:electron-runtime
step pack pnpm exec electron-builder --config config/electron-builder.config.cjs --mac dir "--$(node -p process.arch)" -c.mac.identity=- "-c.electronDist=$zip" --publish never
app=$(echo "$tree"/dist/mac*/Ikarus.app)
echo "the packed app was made of:"
cat "$app/Contents/Resources/ikarus-source.json"
cmp "$tree/src/shared/ikarus/source.json" "$app/Contents/Resources/ikarus-source.json"
node "$fork/handover.mjs" give app "$(dirname "$app")" "$box" >>"${GITHUB_OUTPUT:-/dev/stdout}"

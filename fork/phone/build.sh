#!/bin/bash
# Builds the phone app for the simulator and looks into it: fork/phone/build.sh <release with our changes> <dev|staging|prod>
# The app lies in <release>/mobile/build/<build>/ afterwards. No key, no account, no upload. The full output stays in files,
# the log only gets names of steps, times and, after a fault, the places in the files.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$1" && pwd)
build=${2:-}
case "$build" in dev | staging | prod) ;; *) echo "which build, dev, staging or prod?"; exit 2 ;; esac
logs=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/phone-logs.XXXXXX")
out="$tree/mobile/build/$build"
echo "full output in $logs"

# A switch of the makers from outside could open their test doors, so none gets into the build.
for name in $(compgen -e | grep -E '^(EXPO_|ORCA_)' || true); do unset "$name"; done
export CI=1 DO_NOT_TRACK=1 EXPO_NO_TELEMETRY=1 EXPO_OFFLINE=1 COCOAPODS_DISABLE_STATS=true IKARUS_PHONE_BUILD="$build"

room() { osascript -l JavaScript -e 'ObjC.import("Foundation"); const room = Ref(); $.NSURL.fileURLWithPath("/Users").getResourceValueForKeyError(room, "NSURLVolumeAvailableCapacityForImportantUsageKey", null); Math.floor(ObjC.unwrap(room[0]) / 1e9)'; }
# Others work on this computer too, so a build that fills the disk ends itself before it does.
watch_disk() {
  local low=0
  while sleep 10; do
    if [ "$(df -g "$tree" | awk 'NR == 2 { print $4 }')" -lt 6 ]; then low=$((low + 1)); else low=0; fi
    if [ "$(room)" -lt 20 ] || [ "$low" -ge 12 ]; then
      echo "the disk is nearly full, the build stops"
      kill -TERM "$1" 2>/dev/null || true
      return
    fi
  done
}

step() {
  local name=$1 started=$SECONDS code=0 program watcher
  shift
  "$@" >"$logs/$name.log" 2>&1 &
  program=$!
  watch_disk "$program" &
  watcher=$!
  wait "$program" || code=$?
  kill "$watcher" 2>/dev/null || true
  wait "$watcher" 2>/dev/null || true
  echo "$name: exit $code after $((SECONDS - started)) s"
  if [ "$code" != 0 ]; then
    grep -oE '[A-Za-z0-9@._+-]+\.(swift|mm?|h|cpp|tsx?|[cm]?js|json|podspec):[0-9]+(:[0-9]+)?: (fatal )?error|error TS[0-9]+|\bE[A-Z]{4,}\b' "$logs/$name.log" | sort | uniq -c | sort -rn | head -n 15 || true
  fi
  return "$code"
}

cd "$tree/mobile"
[ -d node_modules ] || step dependencies corepack pnpm install --frozen-lockfile
step names node "$here/../names.mjs" "$tree"
step pictures node "$here/../pictures.mjs" "$tree"
step project npx expo prebuild --platform ios --clean --no-install
step libraries pod install --project-directory=ios
step licences node "$here/licences.mjs" "$tree"
workspace=$(echo ios/*.xcworkspace)
scheme=$(basename "$workspace" .xcworkspace)
# Half of the processors and a low rank, so the computer stays usable for others.
step app nice -n 15 xcodebuild -jobs "$((($(sysctl -n hw.ncpu) + 1) / 2))" -workspace "$workspace" -scheme "$scheme" -configuration Release -sdk iphonesimulator \
  -destination 'generic/platform=iOS Simulator' -derivedDataPath "$tree/mobile/build/derived" ARCHS=arm64 ONLY_ACTIVE_ARCH=YES COMPILER_INDEX_STORE_ENABLE=NO build
rm -rf "$out"
mkdir -p "$out"
cp -R "build/derived/Build/Products/Release-iphonesimulator/$scheme.app" "$out/"
node "$here/look.mjs" "$out/$scheme.app" "$build"
echo "$out/$scheme.app"

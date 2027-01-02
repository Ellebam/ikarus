#!/bin/bash
# Starts Ikarus beside the untouched Orca, twice, with two builds, and writes down what the system asks each time.
# Only for a throwaway Mac: for these minutes the whole computer has no way out. usage: fork/mac/beside.sh <first Ikarus.app> <second Ikarus.app>
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "only for the throwaway Mac at GitHub"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
builds=("$(cd "$1" && pwd)" "$(cd "$2" && pwd)")
of() { plutil -extract "$2" raw -o - "$here/$1"; }
id=$(of ../brand.json id)
inner=$(of ../brand.json innerName)
ours=/Applications/Ikarus.app
orca=/Applications/Orca.app
work=$(mktemp -d "$RUNNER_TEMP/beside.XXXXXX")
home="$work/home"
mkdir -p "$home/work/demo"
apps=("$ours" "$orca")
. "$here/closed.sh"
for app in "${apps[@]}"; do [ ! -e "$app" ] || { echo "BROKEN $app is there already"; exit 3; }; done

say "the untouched Orca"
file=$(of orca.json file)
curl -fsSL --retry 3 -o "$work/orca.zip" "$(of ../brand.json base.repository)/releases/download/$(of ../brand.json base.tag)/$file"
[ "$(shasum -a 256 "$work/orca.zip" | cut -d' ' -f1)" = "$(of orca.json sha256)" ] || { echo "BROKEN $file is not the one of the list"; exit 3; }
mkdir "$work/orca"
ditto -x -k "$work/orca.zip" "$work/orca"
mv "$work/orca/Orca.app" "$orca"
rm "$work/orca.zip"
theirs="=identifier \"$(of orca.json id)\" and anchor apple generic and certificate leaf[subject.OU] = \"$(of orca.json team)\""
codesign --verify --deep --strict -R "$theirs" "$orca"
# One checksum over all names and all bytes of the app.
print_of() { (cd "$1" && find . -type f -print0 | sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1); }
untouched=$(print_of "$orca")
echo "it has the checksum of the list and the signature of its makers"

git -C "$home/work/demo" init -q -b main
git -C "$home/work/demo" -c user.name=t -c user.email=t@example.invalid commit -q --allow-empty -m start
make_home

run() {
  : >"$work/answer"
  python3 -I "$here/start.py" "$home" "$work/answer" "$app/Contents/Resources/bin/orca" "$@"
}
field() { node -e 'const t=require("fs").readFileSync(process.argv[1],"utf8");const o=JSON.parse(t.slice(t.indexOf("{")));let v=o;for(const k of process.argv[2].split("."))v=v?.[k];console.log(v??"")' "$work/answer" "$1" 2>/dev/null || true; }
answers() { app=$1; run status --json && [ "$(field result.runtime.reachable)" = true ]; }
# start <app> <limit in seconds>
start() {
  local name begun=$SECONDS
  name=$(basename "$1" .app)
  IKARUS_OWN_SESSION=1 python3 -I "$here/start.py" "$home" "$work/$name.log" "$1/Contents/MacOS/$name" & pids+=($!)
  while [ "$((SECONDS - begun))" -lt "$2" ]; do
    if answers "$1"; then echo "$name answers after $((SECONDS - begun)) s"; return 0; fi
    sleep 1
  done
  bad "$name does not answer"
  echo "the command said $(wc -c <"$work/answer" | tr -d ' ') bytes, code $(field error.code)"
  windows
  said "$work/$name.log"
}
# Every file that the programs of an app have open below a folder.
open_in() { local programs; programs=$(pgrep -d, -f "$1/Contents/") || return 0; { lsof -nP -a -p "$programs" -Fn 2>/dev/null || true; } | sed -n 's/^n//p' | grep -F "$2/" | sort -u || true; }
# What the Mac asks a person, or answers by itself, from its own record. Names of rights and answers only.
asked() {
  log show --start "$1" --info --debug --style compact --predicate 'process == "tccd" AND eventMessage CONTAINS "AUTHREQ_"' 2>/dev/null >"$work/asked" || true
  node "$here/asked.mjs" "$id" <"$work/asked"
}
windows() {
  ps -axo comm= | sed 's#.*/##' | grep -xE 'SecurityAgent|CoreServicesUIAgent|UserNotificationCenter' | sort | uniq -c >"$work/windows" || echo "no window of the system is open"
  cat "$work/windows"
  ! grep -q SecurityAgent "$work/windows" || bad "the Mac asks for a password"
}
number_of() { codesign -dvvv "$1" 2>&1 | sed -n 's/^CDHash=//p'; }
locks() {
  : >"$work/chain"
  python3 -I "$here/start.py" "$home" "$work/chain" /usr/bin/security dump-keychain -a "$chain" || bad "the keychain cannot be read"
  node "$here/locks.mjs" <"$work/chain"
}
# An app keeps a key in the keychain. The Mac binds it to the team of the app, and without a team to the one build that saved it.
# So it asks for a password when the second trial build reads the key, although one certificate signed both. Builds of a real team share it, and the key of Orca shows that here.
# This gives the two trial builds what a team would give them. Another certificate would still be asked.
as_one_team() {
  local first second name bound ours_seen=""
  say "to whom the saved keys belong"
  first=$(number_of "${builds[0]}")
  second=$(number_of "${builds[1]}")
  locks >"$work/locks"
  cat "$work/locks"
  grep -q "teamid:$(of orca.json team)\$" "$work/locks" || bad "no key of Orca is bound to its team"
  while IFS=$'\t' read -r name bound; do
    [ "$bound" = "cdhash:$first" ] || continue
    ours_seen=yes
    keychain set-generic-password-partition-list -S "$bound,cdhash:$second" -s "$name" -k empty "$chain" || bad "the key stays bound to the first build"
  done <"$work/locks"
  [ -n "$ours_seen" ] || bad "no key is bound to the first build"
}

round() {
  local number=$1 build=$2 begun folder handle mark
  say "build $number"
  rm -rf "${ours:?}"
  ditto "$build" "$ours"
  codesign --verify --deep --strict "$ours" || bad "the signature did not survive the copy"
  echo "version $(plutil -extract CFBundleVersion raw "$ours/Contents/Info.plist"), $(codesign -dvvv "$ours" 2>&1 | grep -E '^CDHash=' | cut -c1-15)"
  close_outside
  begun=$(date '+%Y-%m-%d %H:%M:%S')
  start "$orca" 20
  start "$ours" 20
  if answers "$orca"; then echo "ANSWER Orca still answers beside Ikarus"; else bad "Orca does not answer beside Ikarus"; fi
  # A folder that the Mac guards, asked from a terminal as a person would do it. Nobody answers here, so the question stays open.
  app=$ours
  if [ "$number" = 1 ]; then run repo add --path "$home/work/demo" --json || bad "the project was not taken"; fi
  run terminal create --worktree "path:$home/work/demo" --json || bad "no terminal"
  handle=$(field result.terminal.handle)
  [ -n "$handle" ] || handle=$(field result.handle)
  mark="$home/mark-$number"
  sleep 3
  run terminal send --terminal "$handle" --text "echo here > '$mark'; ls /Users/$USER/Documents > /dev/null 2>&1; echo \$? >> '$mark'" --enter --json || bad "nothing could be typed"
  sleep 5
  if [ -s "$mark" ]; then echo "the terminal took the text, the guarded folder answered with $(sed -n 2p "$mark" | grep . || echo 'an open question')"; else bad "the typed text did not arrive"; fi
  windows
  for folder in "Library/Application Support/orca" .orca; do
    [ -z "$(open_in "$ours" "$home/$folder")" ] || bad "Ikarus has a file of Orca open in $folder"
  done
  [ -z "$(open_in "$orca" "$home/Library/Application Support/$inner")" ] || bad "Orca has a file of Ikarus open"
  echo "neither has a file of the other open"
  if outside; then bad "the block did not hold to the end"; else echo "still closed after $((SECONDS - closed)) s"; fi
  stop_app
  open_again
  for _ in $(seq 10); do outside && break; sleep 2; done
  say "what the system asked for build $number"
  asked "$begun"
}

round 1 "${builds[0]}"
as_one_team
round 2 "${builds[1]}"
say "Orca after it"
if [ "$(print_of "$orca")" = "$untouched" ] && codesign --verify --deep --strict -R "$theirs" "$orca"; then echo "Orca is byte for byte the same"; else bad "the app of Orca was changed"; fi
exit "$fault"

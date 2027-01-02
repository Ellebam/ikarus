#!/bin/bash
# Makes a second build of the packed app with a higher build number, as an update would bring it: fork/mac/second.sh <Ikarus.app> <new folder>
set -euo pipefail
app=$(cd "$1" && pwd)
mkdir "$2"
cp -Rc "$app" "$2/"
number=$(plutil -extract CFBundleVersion raw -o - "$app/Contents/Info.plist")
for plist in "$2/Ikarus.app/Contents/Info.plist" "$2/Ikarus.app/Contents/Helpers/Ikarus Agents.app/Contents/Info.plist"; do
  plutil -replace CFBundleVersion -string "$number.2" "$plist"
done
echo "the second build is $number.2"

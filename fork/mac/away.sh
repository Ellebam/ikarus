#!/bin/bash
# Moves what the build used to another place, so the app that starts next finds nothing of it: fork/mac/away.sh <new folder> <folder>...
# On the Mac that built it an app could otherwise take a file from the build folder, and it would fail only on the Mac of a person.
set -euo pipefail
new=$1
shift
mkdir "$new"
number=0
for one in "$@"; do
  number=$((number + 1))
  mkdir "$new/$number"
  mv "$one" "$new/$number/"
done
echo "$number folders of the build are out of the way"

#!/bin/bash
# Says whether a change needs the build for the Mac, and the start beside Orca: fork/scope.sh <event> <true when the change is from this repository>
# A pull request from outside gets only the checks on Linux. So does a change that no program of the app reads, and a merge to main.
# The start beside Orca takes one more Mac, so a pull request gets it only when it changes that part.
set -euo pipefail
say() { echo "build=$1"; echo "beside=$2"; exit 0; }
if [ "$2" != true ] || [ "$1" = push ]; then say no no; fi
if [ "$1" != pull_request ]; then say yes yes; fi
# In a variable first, so a fault of git stops here and does not look like an empty change.
changed=$(git diff --name-only --no-renames HEAD^1 HEAD)
build=no
while IFS= read -r path; do
  case "$path" in
    # Also a page of the release, because the app names the tree of all its files.
    orca/* | orca.lock) build=yes ;;
    fork/mac/*.md) ;;
    fork/mac/* | fork/brand.json | .github/workflows/fork-mac.yml) say yes yes ;;
    # The programs for the phone and for a Linux server build nothing of this app. What they put into the release does, and that lies in own and seam.
    # The guides are text beside the app.
    fork/test/* | fork/phone/* | fork/linux/* | fork/guides.mjs | fork/guides/* | *.md) ;;
    fork/*) build=yes ;;
  esac
done <<<"$changed"
say "$build" no

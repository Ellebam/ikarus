#!/bin/bash
# Says whether a change needs the build for the Mac: fork/scope.sh <event> <true when the change is from this repository>
# A pull request from outside gets only the checks on Linux. So does a change that no program of the app reads, and a merge to main.
set -euo pipefail
if [ "$2" != true ] || [ "$1" = push ]; then echo build=no; exit 0; fi
if [ "$1" != pull_request ]; then echo build=yes; exit 0; fi
while IFS= read -r path; do
  case "$path" in
    # The programs for the phone and for a Linux server build nothing of this app. What they put into the release does, and that lies in own and seam.
    fork/test/* | fork/phone/* | fork/linux/* | *.md) ;;
    fork/* | .github/workflows/fork-mac.yml) echo build=yes; exit 0 ;;
  esac
done <<<"$(git diff --name-only HEAD^1 HEAD)"
echo build=no

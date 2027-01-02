#!/bin/bash
# Says whether a change needs the build for the Mac, and the start beside Orca: fork/scope.sh <event> <true when the change is from this repository>
# A pull request from outside gets only the checks on Linux. So does a change that no program of the app reads, and a merge to main.
# The start beside Orca takes several minutes more on the Mac, so a pull request gets it only when it changes that part.
set -euo pipefail
say() { echo "build=$1"; echo "beside=$2"; exit 0; }
if [ "$2" != true ] || [ "$1" = push ]; then say no no; fi
# A start by hand that would do nothing stops here, before it costs a Mac.
if [ "$1" = workflow_dispatch ]; then
  stop() { echo "Stopped: $1" >&2; exit 1; }
  [ "${SIGN:-trial}" != real ] || [ "${REF:-}" = refs/heads/main ] || stop "sign=real works only on main"
  [ "${PUBLIC:-false}" != true ] || [ -n "${RELEASE:-}" ] || stop "public=true needs a version in release"
  [ -z "${RELEASE:-}" ] || [ "${SIGN:-trial}" = real ] || stop "a release needs sign=real"
  # As in fork/mac/pack.sh, and git takes each of these as the name of a tag.
  [[ -z ${RELEASE:-} || $RELEASE =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9a-z]+(\.[0-9a-z]+)*)?$ ]] || stop "a version has the form 1.2.3"
fi
if [ "$1" != pull_request ]; then say yes yes; fi
# In a file first, so a fault of git stops here and does not look like an empty change.
# A moved file counts at both places, and a name comes as it is, without quotes around other letters.
changed=$(mktemp)
trap 'rm -f -- "$changed"' EXIT
git diff --no-renames --name-only -z HEAD^1 HEAD >"$changed"
build=no
while IFS= read -r -d '' path; do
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
done <"$changed"
say "$build" no

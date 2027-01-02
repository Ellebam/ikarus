#!/bin/bash
# Lists the files of this repository that changed since a commit: app-tests/changed.sh <commit>
# New files that git does not know yet count where the container gets them.
# When a change of ours went to another file of the release, it also prints "moved". Nobody knows that word, so all tests run.
set -euo pipefail
cd "$(dirname "$0")/.."
git diff --name-only --no-renames "$1" --
git ls-files --others --exclude-standard -- fork app-tests
if [ -n "$(git diff --no-renames --diff-filter=M -U0 "$1" -- fork/seam | grep -E '^-[[:space:]]*"file":' || true)" ]; then
    echo moved
fi

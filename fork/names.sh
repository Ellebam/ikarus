#!/bin/bash
# Changes the visible name and the pictures in a release with our changes and checks the result, on any computer: fork/names.sh <release>
# The checks of the release itself say whether its programs still fit together and each language file still fits the code.
set -euo pipefail
tree=$(cd "$1" && pwd)
fork=$(cd "$(dirname "$0")" && pwd)
export CI=1 DO_NOT_TRACK=1
. "$fork/steps.sh"
cd "$tree"

step dependencies bash .github/scripts/install-desktop-dependencies.sh
step names node "$fork/names.mjs" "$tree"
step pictures node "$fork/pictures.mjs" "$tree"
# Each of these says something of its own, so a red one does not hide the next.
red=0
step our-tests env IKARUS_TREE="$tree" node --test "$fork/test/names.test.mjs" "$fork/test/pictures.test.mjs" "$fork/test/star.test.mjs" || red=1
step languages pnpm run verify:localization-catalog || red=1
step first-language pnpm run verify:localization-runtime-catalog || red=1
step types pnpm run typecheck || red=1
exit "$red"

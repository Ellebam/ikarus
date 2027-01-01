#!/bin/bash
# Changes the visible name in a release with our changes and checks the result, on any computer: fork/names.sh <release>
# The checks of the release itself say whether its programs still fit together and each language file still fits the code.
set -euo pipefail
tree=$(cd "$1" && pwd)
fork=$(cd "$(dirname "$0")" && pwd)
export CI=1 DO_NOT_TRACK=1
. "$fork/steps.sh"
cd "$tree"

step dependencies bash .github/scripts/install-desktop-dependencies.sh
step names node "$fork/names.mjs" "$tree"
step our-tests env IKARUS_TREE="$tree" node --test "$fork/test/names.test.mjs"
step languages pnpm run verify:localization-catalog
step first-language pnpm run verify:localization-runtime-catalog
step types pnpm run typecheck

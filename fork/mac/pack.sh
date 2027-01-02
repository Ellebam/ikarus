#!/bin/bash
# Packs the signed app for a release: fork/mac/pack.sh <Ikarus.app> <version> <new folder>
# It looks at the signature itself and refuses one of a trial, so no way around the signing leads into a release.
set -euo pipefail
stop() { echo "Stopped: $*" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
app=$(cd "$1" && pwd)
version=$2
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9a-z.]+)?$ ]] || stop "$version is no version"
apple="=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists"
node "$here/sign.mjs" check "$app" "$apple" || stop "the app is not signed for a release"
xcrun stapler validate -q "$app" || stop "the app has no answer of Apple"
spctl --assess --type execute "$app" || stop "a Mac would not open this app"
mkdir "$3"
ditto -c -k --keepParent "$app" "$3/Ikarus-$version-mac-arm64.zip"
# The box that a person gets is opened once more, because a broken zip would break the signature.
look=$(mktemp -d)
trap 'rm -rf "${look:?}"' EXIT
ditto -x -k "$3/Ikarus-$version-mac-arm64.zip" "$look"
codesign --verify --deep --strict "$look/Ikarus.app"
echo "Ikarus-$version-mac-arm64.zip is packed"

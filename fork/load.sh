#!/bin/bash
# Downloads what a build of the release needs, so that the build can run without a network: fork/load.sh <release> <folder> [<Rust target>...]
# It runs no program of the release. pnpm and cargo see only the lists of the packages and a few settings, in a folder of their own, because a file beside
# the lists, such as config/pnpmfile.cjs or .cargo/config.toml, can name a program that they would start. Each list holds the checksum of each package.
# With a Rust target it also gets Rust and the crates of our two programs. The build reads <folder>/env first and must see the folder at the same path.
set -euo pipefail
[ "$#" -ge 2 ] || { echo "usage: fork/load.sh <release> <folder> [<Rust target>...]" >&2; exit 1; }
tree=$(cd "$1" && pwd)
mkdir -p "$2"
folder=$(cd "$2" && pwd)
shift 2
programs=(corepack)
[ "$#" = 0 ] || programs+=(rustup cargo)
for program in "${programs[@]}"; do
  command -v "$program" >/dev/null || { echo "$program is missing on this computer" >&2; exit 1; }
done
. "$(dirname "$0")/steps.sh"
lists=$(mktemp -d)
trap 'rm -r -- "${lists:?}"' EXIT
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
# No settings and no login of the person who starts this.
export HOME=$lists/home COREPACK_HOME=$folder/corepack CARGO_HOME=$folder/cargo CI=true DO_NOT_TRACK=1
mkdir "$HOME"

manager=$(sed -n 's/^  "packageManager": "\(.*\)",\{0,1\}$/\1/p' "$tree/package.json")
[[ $manager =~ ^pnpm@[0-9.]+\+sha512\.[0-9a-f]{128}$ ]] || { echo "package.json of the release names no pnpm with its checksum" >&2; exit 1; }

packages() {
  cd "$lists/$1"
  corepack "$manager" fetch --ignore-scripts --ignore-pnpmfile --store-dir "$folder/packages" --cache-dir "$folder/cache"
}

crates() {
  cd "$lists/crates/$1"
  cargo "+$rust" fetch --locked
}

# pnpm compares these settings with the list, or checks by them how old and how well proven each package is. All others stay out, and a line break of an old Mac cannot hide one.
settings='addMissingPeerTypes|ignoredOptionalDependencies|minimumReleaseAge|minimumReleaseAgeExclude|overrides|packageExtensions|patchedDependencies|trustPolicy|trustPolicyExclude'
for part in . mobile; do
  mkdir -p "$lists/$part"
  cp "$tree/$part/pnpm-lock.yaml" "$lists/$part/"
  tr '\r' ' ' <"$tree/$part/pnpm-workspace.yaml" | awk -v settings="^($settings):" '/^[^ #]/ { keep = $0 ~ settings } keep' >"$lists/$part/pnpm-workspace.yaml"
  for patches in patches config/patches; do
    [ ! -d "$tree/$part/$patches" ] || { mkdir -p "$lists/$part/$patches" && cp -R "$tree/$part/$patches/." "$lists/$part/$patches/"; }
  done
done
# The phone page has a package of its own in this folder, and its list points there.
[ ! -d "$tree/mobile/packages" ] || cp -R "$tree/mobile/packages" "$lists/mobile/"
# The first call also gets pnpm itself, so the two do not run together.
step load-packages packages .
step load-phone-packages packages mobile

if [ "$#" -gt 0 ]; then
  rust=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$tree/native/rust-toolchain.toml")
  [[ $rust =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "native/rust-toolchain.toml of the release names no version of Rust" >&2; exit 1; }
  targets=()
  for target in "$@"; do targets+=(--target "$target"); done
  step load-rust rustup toolchain install "$rust" --profile minimal --component clippy "${targets[@]}"
  for program in orca-sidecar orca-terminal-host; do
    mkdir -p "$lists/crates/$program/src"
    cp "$tree/native/$program/Cargo.toml" "$tree/native/$program/Cargo.lock" "$lists/crates/$program/"
    # cargo wants to see the program that the list names. An empty one is enough.
    : >"$lists/crates/$program/src/main.rs"
    step "load-crates-$program" crates "$program"
  done
fi

{
  printf 'export COREPACK_HOME=%q COREPACK_ENABLE_NETWORK=0\n' "$COREPACK_HOME"
  # pnpm reads these names only in small letters.
  printf 'export pnpm_config_offline=true pnpm_config_store_dir=%q pnpm_config_cache_dir=%q\n' "$folder/packages" "$folder/cache"
  printf 'export CARGO_HOME=%q CARGO_NET_OFFLINE=true\n' "$CARGO_HOME"
} >"$folder/env"

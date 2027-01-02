#!/bin/bash
# Signs the packed app and looks at each signature: fork/mac/sign.sh <trial|real> <Ikarus.app> [a second build for the trial]
# trial makes a certificate for this run and throws it away. real takes the one of the environment mac-signing and lets Apple check the app.
# It starts nothing of the app and no program of others, only what the Mac itself has. The key lives in a keychain of its own that is gone at the end.
set -euo pipefail
set +x
umask 077
stop() { echo "Stopped: $*" >&2; exit 1; }
[ $# = 2 ] || { [ $# = 3 ] && [ "$1" = trial ]; } || stop "name trial or real, and the app"
kind=$1
builds=()
for one in "${@:2}"; do builds+=("$(cd "$one" && pwd)"); done
app=${builds[0]}
here=$(cd "$(dirname "$0")" && pwd)
# On a computer in use this would change the keychains of a person.
[ "${GITHUB_ACTIONS:-}" = true ] || stop "this runs only on a throwaway Mac of GitHub"

case $kind in
  trial)
    flags=(--trial)
    [ -z "${MAC_CERTIFICATE_KEY:-}" ] || stop "a trial never gets a real key"
    ;;
  real)
    flags=()
    [ "${GITHUB_EVENT_NAME:-}" = workflow_dispatch ] && [ "${GITHUB_REF:-}" = refs/heads/main ] || stop "the real key signs only what is started by hand from main"
    for name in MAC_CERTIFICATE_KEY MAC_CERTIFICATE MAC_TEAM_ID MAC_NOTARY_KEY MAC_NOTARY_KEY_ID MAC_NOTARY_ISSUER; do
      [ -n "${!name:-}" ] || stop "$name is missing in the environment mac-signing"
    done
    [[ $MAC_TEAM_ID =~ ^[A-Z0-9]{10}$ ]] || stop "MAC_TEAM_ID is no team of Apple"
    ;;
  *) stop "name trial or real" ;;
esac

work=$(mktemp -d)
keychain=$work/sign.keychain-db
before=$(security list-keychains -d user | tr -d '"' | sed 's/^ *//')
clean() {
  local all=()
  while IFS= read -r one; do [ -z "$one" ] || all+=("$one"); done <<<"$before"
  security list-keychains -d user -s ${all[@]+"${all[@]}"} || true
  security delete-keychain "$keychain" 2>/dev/null || true
  rm -rf "${work:?}"
}
trap clean EXIT

if [ "$kind" = trial ]; then
  cat >"$work/request" <<'R'
[req]
distinguished_name = name
x509_extensions = use
prompt = no
[name]
CN = Ikarus trial, thrown away after this run
[use]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
R
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config "$work/request" -keyout "$work/key" -out "$work/certificate" 2>/dev/null
else
  printf '%s\n' "$MAC_CERTIFICATE_KEY" >"$work/key"
  printf '%s\n' "$MAC_CERTIFICATE" >"$work/certificate"
  unset MAC_CERTIFICATE_KEY MAC_CERTIFICATE
fi
[ "$(/usr/bin/openssl x509 -in "$work/certificate" -noout -pubkey)" = "$(/usr/bin/openssl rsa -in "$work/key" -pubout 2>/dev/null)" ] || stop "the certificate belongs to another key"
mark=$(/usr/bin/openssl x509 -in "$work/certificate" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')
rule="=certificate leaf = H\"$mark\""
# The marks of Apple for an app outside its store: the authority, the kind of certificate and the team.
[ "$kind" = trial ] || rule="$rule and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$MAC_TEAM_ID\""

password=$(/usr/bin/openssl rand -hex 24)
printf '%s' "$password" >"$work/password"
/usr/bin/openssl pkcs12 -export -inkey "$work/key" -in "$work/certificate" -out "$work/both.p12" -passout "file:$work/password"
rm -- "$work/key"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/both.p12" -k "$keychain" -f pkcs12 -P "$password" -T /usr/bin/codesign >/dev/null
rm -- "$work/both.p12"
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
# codesign builds the way to the authority from the keychains of this list.
security list-keychains -d user -s "$keychain" /Library/Keychains/System.keychain

for one in "${builds[@]}"; do node "$here/sign.mjs" sign "$one" "$mark" --keychain "$keychain" ${flags[@]+"${flags[@]}"}; done
security delete-keychain "$keychain"
for one in "${builds[@]}"; do node "$here/sign.mjs" check "$one" "$rule" ${flags[@]+"${flags[@]}"}; done
if [ "$kind" = trial ]; then echo "signed with a certificate of this run, which is gone now"; exit 0; fi

printf '%s\n' "$MAC_NOTARY_KEY" >"$work/notary.p8"
ditto -c -k --keepParent "$app" "$work/app.zip"
apple=(--key "$work/notary.p8" --key-id "$MAC_NOTARY_KEY_ID" --issuer "$MAC_NOTARY_ISSUER")
xcrun notarytool submit "$work/app.zip" "${apple[@]}" --wait --timeout 40m --output-format json >"$work/answer" || true
answer=$(plutil -extract status raw -o - "$work/answer" 2>/dev/null) || answer="no answer"
if [ "$answer" != Accepted ]; then
  if id=$(plutil -extract id raw -o - "$work/answer" 2>/dev/null); then xcrun notarytool log "$id" "${apple[@]}" || true; fi
  stop "Apple did not accept the app: $answer"
fi
xcrun stapler staple "$app"
spctl --assess --type execute --verbose=2 "$app"
node "$here/sign.mjs" check "$app" "$rule"
echo "signed with the real key and accepted by Apple"

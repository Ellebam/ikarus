#!/bin/bash
# Makes the keys of this run and the database of the relay, then runs one part.
set -euo pipefail
cp /t/proof/phone.ts /t/orca/phone.ts
gcc -O2 -shared -fPIC -o /t/clock.so /t/proof/clock.c
cd /t/run
new="-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes"
# shellcheck disable=SC2086
{
  openssl req -x509 $new -days 400 -not_before 20200101000000Z -not_after 20400101000000Z -keyout ca.key -out ca.crt -subj "/CN=proof"
  openssl req $new -keyout tls.key -out tls.csr -subj "/CN=ikarus.test"
  openssl x509 -req -in tls.csr -CA ca.crt -CAkey ca.key -CAcreateserial -not_before 20200101000000Z -not_after 20400101000000Z -out tls.crt \
    -extfile <(echo "subjectAltName=DNS:login.ikarus.test,DNS:relay.ikarus.test,DNS:private.ikarus.test,DNS:project.ikarus.test")
} 2>openssl.log || { cat openssl.log; exit 1; }
chmod 644 tls.key
bin=$(echo /usr/lib/postgresql/*/bin)
su postgres -c "$bin/initdb -A trust -D /t/pg >/dev/null && $bin/pg_ctl -D /t/pg -o '-c listen_addresses=127.0.0.1 -c fsync=off' -l /t/pg/log -w start >/dev/null"
exec node /t/proof/proof.mjs "$@"

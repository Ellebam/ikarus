# The closed room of the proof. It fetches what the proof needs while it is built.
# Afterwards the container runs without any network. Nothing of Orca lies in this repository.
FROM node:24.24.0-trixie
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq postgresql openssl procps strace libunwind8 >/dev/null \
  && npm install -g --ignore-scripts pnpm@12.18.0 >/dev/null
ARG TAG COMMIT
RUN git clone -q --depth 1 --branch "$TAG" https://github.com/stablyai/orca.git /t/orca && test "$(git -C /t/orca rev-parse HEAD)" = "$COMMIT"
RUN mkdir -p /t/srv /t/dl && cd /t/dl && base="https://github.com/stablyai/orca/releases/download/$TAG" \
  && curl -fsSLO "$base/orca-server-linux-x64.tar.gz" && curl -fsSLO "$base/orca-server-sha256sums.txt" \
  && sha256sum -c --ignore-missing orca-server-sha256sums.txt && tar -C /t/srv -xzf orca-server-linux-x64.tar.gz && rm -r /t/dl
RUN cd /t/orca/cloud && pnpm install --frozen-lockfile --ignore-scripts --filter @orca-cloud/relay... >/dev/null \
  && for part in postgres-schema relay-contract relay; do pnpm --config.verify-deps-before-run=false --filter "@orca-cloud/$part" build || exit 1; done \
  && mkdir -p ../node_modules && for part in ws zod tweetnacl hono jose; do ln -sfn "$(readlink -f "apps/relay/node_modules/$part")" "../node_modules/$part"; done
RUN for user in acct fopen fprivate frelay project pc1 pc2 pc3; do useradd -m "$user"; done && mkdir -p /t/run /t/pg /t/proof && chown postgres /t/pg
ENTRYPOINT ["bash", "/t/proof/inside.sh"]

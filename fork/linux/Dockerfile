# A closed Linux with systemd, the official server of Orca and the server of Ikarus, built from the release in orca/ and our changes.
# run.sh hands the release and the values of this build in as the folders `release` and `made`.
# Nobody gets the image. The steps up to COPY do not depend on our changes, so a second build is quick.
# The release is somebody else's code. load.sh and pins.mjs fetch what it needs and run nothing of it. Each step that runs it has no network.
FROM node:24.24.0-trixie AS build
SHELL ["/bin/bash", "-c"]
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends rustup musl-tools >/dev/null && corepack enable
ENV CI=1 DO_NOT_TRACK=1
COPY load.sh steps.sh linux/pins.mjs /src/load/
COPY --from=release . /src/orca
RUN /src/load/load.sh /src/orca /load x86_64-unknown-linux-musl && node /src/load/pins.mjs /src/orca /load
# Each bash below reads this file first.
ENV BASH_ENV=/load/env ORCA_NODE_RUNTIME_CACHE_DIR=/load/node
RUN --network=none ! curl -s --max-time 20 https://registry.npmjs.org >/dev/null || { echo "the build reaches the network" >&2; exit 1; }
WORKDIR /src/orca
ARG TREE
# Some steps of Orca ask Git for its files. The tree shows that nothing got lost on the way in.
RUN --network=none git init -q && git add -Af && git -c user.name=build -c user.email=build commit -qm release && test "$(git rev-parse 'HEAD^{tree}')" = "$TREE"
COPY steps.sh /usr/local/lib/steps.sh
COPY linux/step.sh /usr/local/bin/step
RUN --network=none step dependencies bash .github/scripts/install-desktop-dependencies.sh
RUN --network=none step phone-dependencies pnpm -C mobile install --frozen-lockfile
RUN --network=none step packages pnpm run build:packages && step phone-page pnpm run build:mobile-web \
 && mkdir -p out/.orcad-watchers && cp -r /load/watchers/. out/.orcad-watchers/ \
 && step native node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON config/scripts/orcad-distribution/prebuilds/build-orcad-prebuilds.mjs --slot=linux-x64-glibc
COPY . /src/fork
COPY --from=made source.json /src/source.json
RUN --network=none node /src/fork/apply.mjs /src/orca && cp /src/source.json src/shared/ikarus/source.json && step names node /src/fork/names.mjs /src/orca \
 && step command sh -c 'node config/scripts/cli-build/build-cli.mjs && pnpm run prepare:cli-output' \
 && step app node config/scripts/development/launch/run-electron-vite-targets-in-parallel.mjs \
 && step web-pages node config/scripts/development/web-client/project-renderer-web-client.mjs --manifest-only \
 && step server pnpm run build:orcad-template --targets linux-x64-glibc \
 && step pack node config/scripts/orcad-distribution/server-artifact/pack-orcad-server-artifact.mjs --template out/orcad-template --target linux-x64-glibc --expected-runtime node --out-dir out/orca-server \
 && mkdir /srv/version && cp -r --parents config/scripts config/dark-build-switches.cjs src/shared/remote-runtime/orcad-distribution /srv/version \
 && cp -rL node_modules/tweetnacl /srv/version

FROM ubuntu:26.04
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
      ca-certificates curl dbus-user-session git iproute2 libpam-systemd openssh-client openssh-server procps python3 ripgrep strace systemd systemd-sysv >/dev/null \
 && systemctl mask -q systemd-networkd.service systemd-resolved.service
COPY brand.json /srv/brand.json
RUN mkdir -p /srv/packages && cd /srv/packages \
 && from=$(python3 -c 'import json; b = json.load(open("/srv/brand.json"))["base"]; print(b["repository"].removesuffix(".git") + "/releases/download/" + b["tag"])') \
 && curl -fsSLO "$from/orca-server-linux-x64.tar.gz" && curl -fsSL "$from/orca-server-sha256sums.txt" | grep 'orca-server-linux-x64.tar.gz$' | sha256sum -c - \
 && mv orca-server-linux-x64.tar.gz orca.tar.gz
COPY --from=build /src/orca/out/orca-server/orca-server-linux-x64.tar.gz /srv/packages/ikarus.tar.gz
COPY --from=build /usr/local/bin/node /usr/local/bin/node
# Only for the tests: how a changed package gets its version, and how a paired computer talks.
COPY --from=build /srv/version /srv/version
COPY . /src/fork
COPY --from=made source.json /srv/source.json
CMD ["/sbin/init"]

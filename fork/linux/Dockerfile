# A closed Linux with systemd, the official server of Orca and the server of Ikarus, built from Orca's public release and our changes.
# Nobody gets the image. The steps up to COPY do not depend on our changes, so a second build is quick.
FROM node:24.24.0-trixie AS build
SHELL ["/bin/bash", "-c"]
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends rustup musl-tools >/dev/null \
 && rustup toolchain install 1.101.0 --profile minimal --component clippy --target x86_64-unknown-linux-musl >/dev/null 2>&1 \
 && npm install -g --silent pnpm@12.18.0 bun@1.5.0
ENV CI=1 DO_NOT_TRACK=1
COPY brand.json /src/brand.json
RUN read -r url tag commit <<<"$(node -p 'const b=require("/src/brand.json").base; [b.repository,b.tag,b.commit].join(" ")')" \
 && git init -q /src/orca && cd /src/orca && git fetch -q --depth 1 "$url" "refs/tags/$tag" \
 && test "$(git rev-parse 'FETCH_HEAD^{commit}')" = "$commit" && git checkout -q --detach FETCH_HEAD
WORKDIR /src/orca
COPY steps.sh /usr/local/lib/steps.sh
COPY linux/step.sh /usr/local/bin/step
RUN step dependencies pnpm install --frozen-lockfile
RUN step phone-dependencies pnpm -C mobile install --frozen-lockfile
RUN step packages pnpm run build:packages && step phone-page pnpm run build:mobile-web \
 && step native node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON config/scripts/orcad-distribution/prebuilds/build-orcad-prebuilds.mjs --slot=linux-x64-glibc
COPY . /src/fork
RUN node /src/fork/apply.mjs /src/orca && step names node /src/fork/names.mjs /src/orca \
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
CMD ["/sbin/init"]

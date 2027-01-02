# The release of Orca from orca/ with everything its own tests need, and our changes beside it. Nobody gets the image.
# The steps up to COPY fork do not depend on our changes, so a second build is quick.
FROM node:24.24.0-trixie
SHELL ["/bin/bash", "-c"]
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends fish git-lfs jq openssh-client openssh-server ripgrep unzip xvfb zip zsh >/dev/null \
 && npm install -g --silent pnpm@12.18.0 bun@1.5.0 node-gyp@11.5.0 \
 && rm -rf /tmp/* && mkdir /work /out && chown node: /work /out
# Without an address of its own Ikarus listens nowhere, and no test of pairing could run.
ENV IKARUS_BIND_ADDRESS=127.0.0.1 CI=1 DO_NOT_TRACK=1 npm_config_node_gyp=/usr/local/lib/node_modules/node-gyp/bin/node-gyp.js
COPY app-tests/step.sh /usr/local/bin/step
COPY orca.lock /app/orca.lock
COPY --chown=node:node orca /work/orca
USER node
WORKDIR /work/orca
# Without gc.auto=0 git starts to tidy up in the background, is cut off with this step and leaves its lock here.
RUN git init -q && git config gc.auto 0 && git add -Af && git -c user.name=build -c user.email=build commit -qm release \
 && { test "$(git rev-parse 'HEAD^{tree}')" = "$(sed -n 's/^tree = "\(.*\)"$/\1/p' /app/orca.lock)" || { echo "the folder orca/ here is not the release that orca.lock names"; exit 1; }; }
RUN step dependencies pnpm install --frozen-lockfile --ignore-scripts && step bun pnpm rebuild bun
RUN step packages pnpm run build:packages \
 && step native node config/scripts/native-build/node-addons/ensure-native-runtime.mjs --runtime=node \
 && step electron node config/scripts/electron-installation/platform-layout/install-electron-package-binary.mjs \
 && rm -rf ~/.cache ~/.local/share/pnpm && test -z "$(git status --porcelain)"
COPY fork /app/fork
COPY app-tests /app/app-tests

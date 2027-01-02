# The part that is the same for every computer, built without a network. fork/closed.sh starts it and takes the result out.
# The release is somebody else's code. load.sh fetches what it needs and runs nothing of it. Each step that runs it has no network.
FROM node:24.24.0-trixie AS build
SHELL ["/bin/bash", "-c"]
RUN corepack enable
COPY load.sh steps.sh /src/load/
COPY --from=release . /src/orca
RUN /src/load/load.sh /src/orca /load
# Each bash below reads this file first.
ENV BASH_ENV=/load/env
RUN --network=none ! curl -s --max-time 20 https://registry.npmjs.org >/dev/null || { echo "the build reaches the network" >&2; exit 1; }
WORKDIR /src/orca
# Some steps of Orca ask Git for its files. The Git folder that came along points to a place outside.
RUN --network=none rm -rf .git && git init -q && git add -Af && git -c user.name=build -c user.email=build commit -qm release
COPY . /src/fork
RUN --network=none mkdir /out && GITHUB_OUTPUT=/out/sums /src/fork/common.sh /src/orca /out/common

FROM scratch
COPY --from=build /out /

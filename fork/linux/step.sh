#!/bin/bash
# One named step of the build for the Dockerfile: step <name> <command...>
. /usr/local/lib/steps.sh
step "$@"

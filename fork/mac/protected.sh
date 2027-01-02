#!/bin/bash
# Reads the settings of GitHub that keep the real key safe, before the key is used: fork/mac/protected.sh <owner/repository>
# A name of an environment that does not exist would be made by GitHub without any protection, so the job asks first.
set -euo pipefail
stop() { echo "Stopped: $*" >&2; exit 1; }
place="repos/$1/environments/mac-signing"
people=$(gh api "$place" --jq '[.protection_rules[] | select(.type == "required_reviewers") | .reviewers | length] | add // 0') || stop "the environment mac-signing cannot be read"
branches=$(gh api "$place/deployment-branch-policies" --jq '[.branch_policies[] | "\(.type) \(.name)"] | join(",")') || stop "the environment mac-signing is open for every branch"
[ "$branches" = "branch main" ] || stop "the environment mac-signing must allow only the branch main"
[ "$people" -gt 0 ] || stop "nobody has to approve a run of the environment mac-signing"
echo "the environment mac-signing allows only main, and a person approves each run"

#!/usr/bin/env bash
# Tells the app which versions of a channel remain on maven after the prune, so it stops offering the others.
# Lists the bucket, adds the versions the app offers right now, and refuses to report a listing that lacks the version this job just published: the app prunes every version left out, so a bad listing must not reach it.
# usage: ci-report-available.sh <channel> <version>
# MAVEN_PREFIX is read from the environment, as in the job.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "::error::usage: ci-report-available.sh <channel> <version>" >&2
  exit 1
fi
CHANNEL="$1"
VERSION="$2"

LAUNCHER_PUBLISH_URL=$(bash scripts/ci-secret.sh LAUNCHER_PUBLISH_URL "$CHANNEL")
LAUNCHER_PUBLISH_TOKEN=$(bash scripts/ci-secret.sh LAUNCHER_PUBLISH_TOKEN "$CHANNEL")
echo "::add-mask::$LAUNCHER_PUBLISH_TOKEN"
export LAUNCHER_PUBLISH_URL LAUNCHER_PUBLISH_TOKEN

RELEASED=$(node scripts/released-versions.mjs "$CHANNEL" "$VERSION")
REMAINING=$(mktemp)
bash scripts/ci-maven.sh "$CHANNEL" versions "$REMAINING"
if ! grep -qx "$VERSION" "$REMAINING"; then
  echo "::error::The maven listing does not contain $VERSION, which this job just published, so the app is not told anything" >&2
  exit 1
fi

# shellcheck disable=SC2046
node scripts/announce-release.mjs available "$CHANNEL" $(cat "$REMAINING") $RELEASED

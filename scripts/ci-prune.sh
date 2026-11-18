#!/usr/bin/env bash
# Keeps only the newest versions of a channel on maven, and never removes one the app still offers: it asks the app first and does not prune when the app does not answer.
# usage: ci-prune.sh <channel> <keep> <version>
# MAVEN_PREFIX is read from the environment, as in the job.
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "::error::usage: ci-prune.sh <channel> <keep> <version>" >&2
  exit 1
fi
CHANNEL="$1"
KEEP="$2"
VERSION="$3"

LAUNCHER_PUBLISH_URL=$(bash scripts/ci-secret.sh LAUNCHER_PUBLISH_URL "$CHANNEL")
export LAUNCHER_PUBLISH_URL

RELEASED=$(node scripts/released-versions.mjs "$CHANNEL" "$VERSION")
echo "Offered on $CHANNEL now: ${RELEASED:-nothing}"
# shellcheck disable=SC2086
bash scripts/ci-maven.sh "$CHANNEL" prune "$KEEP" $RELEASED

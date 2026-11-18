#!/usr/bin/env bash
# Runs announce-release.mjs with the publish address and token of a channel read from Infisical, so they only exist in the step that talks to the app.
# usage: ci-announce.sh <channel> check <version>
#        ci-announce.sh <channel> publish <version> <platform> <download url> <signature file>
set -euo pipefail

if [ $# -lt 3 ]; then
  echo "::error::usage: ci-announce.sh <channel> <check | publish> <version> <arguments>..." >&2
  exit 1
fi
CHANNEL="$1"
COMMAND="$2"
shift 2

LAUNCHER_PUBLISH_URL=$(bash scripts/ci-secret.sh LAUNCHER_PUBLISH_URL "$CHANNEL")
LAUNCHER_PUBLISH_TOKEN=$(bash scripts/ci-secret.sh LAUNCHER_PUBLISH_TOKEN "$CHANNEL")
echo "::add-mask::$LAUNCHER_PUBLISH_TOKEN"
export LAUNCHER_PUBLISH_URL LAUNCHER_PUBLISH_TOKEN

node scripts/announce-release.mjs "$COMMAND" "$CHANNEL" "$@"

#!/usr/bin/env bash
# Builds the launcher with the build-time values of a channel, read from Infisical one by one: the publish token and the signing key never reach the step that compiles. A new build-time value gets its line here.
# usage: ci-build.sh <channel> <tauri build argument>...
set -euo pipefail

if [ $# -lt 1 ]; then
  echo "::error::usage: ci-build.sh <channel> <tauri build argument>..." >&2
  exit 1
fi
CHANNEL="$1"
shift

LAUNCHER_CHANNEL=$(bash scripts/ci-secret.sh LAUNCHER_CHANNEL "$CHANNEL")
LAUNCHER_API_BASE_URL=$(bash scripts/ci-secret.sh LAUNCHER_API_BASE_URL "$CHANNEL")
MSA_CLIENT_ID=$(bash scripts/ci-secret.sh MSA_CLIENT_ID "$CHANNEL")
DISCORD_CLIENT_ID=$(bash scripts/ci-secret.sh DISCORD_CLIENT_ID "$CHANNEL")
LAUNCHER_UPDATER_PUBLIC_KEY=$(bash scripts/ci-secret.sh LAUNCHER_UPDATER_PUBLIC_KEY "$CHANNEL")
export LAUNCHER_CHANNEL LAUNCHER_API_BASE_URL MSA_CLIENT_ID DISCORD_CLIENT_ID LAUNCHER_UPDATER_PUBLIC_KEY

if [ "$LAUNCHER_CHANNEL" != "$CHANNEL" ]; then
  echo "::error::LAUNCHER_CHANNEL must be $CHANNEL in the Infisical $CHANNEL environment"
  exit 1
fi
echo "Channel $LAUNCHER_CHANNEL, API $LAUNCHER_API_BASE_URL"

pnpm tauri build "$@"

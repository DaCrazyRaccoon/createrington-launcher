#!/usr/bin/env bash
set -euo pipefail

NAME="$1"
ENVIRONMENT="$2"

VALUE=$(pnpm exec infisical secrets get "$NAME" \
  --projectId="$INFISICAL_PROJECT_ID" \
  --env="$ENVIRONMENT" \
  --plain --silent)

if [ -z "$VALUE" ]; then
  echo "::error::$NAME is missing in the Infisical $ENVIRONMENT environment" >&2
  exit 1
fi

printf '%s' "$VALUE"

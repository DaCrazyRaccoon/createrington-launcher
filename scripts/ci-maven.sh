#!/usr/bin/env bash
# Runs maven.mjs with the R2 credentials of a channel read from Infisical, so they only exist in the step that publishes.
# usage: ci-maven.sh <channel> <publish | unpublish | unpublished> <version> <file>...
#        ci-maven.sh <channel> prune <keep> [version]...
#        ci-maven.sh <channel> versions <file>
# MAVEN_PREFIX (launcher/<channel>) is read from the environment, as in the job.
set -euo pipefail

if [ $# -lt 3 ]; then
  echo "::error::usage: ci-maven.sh <channel> <command> <arguments>..." >&2
  exit 1
fi
CHANNEL="$1"
shift

if [ -z "${MAVEN_PREFIX:-}" ]; then
  echo "::error::MAVEN_PREFIX is not set" >&2
  exit 1
fi

R2_ACCOUNT_ID=$(bash scripts/ci-secret.sh R2_ACCOUNT_ID "$CHANNEL")
R2_ACCESS_KEY_ID=$(bash scripts/ci-secret.sh R2_ACCESS_KEY_ID "$CHANNEL")
R2_SECRET_ACCESS_KEY=$(bash scripts/ci-secret.sh R2_SECRET_ACCESS_KEY "$CHANNEL")
R2_BUCKET=$(bash scripts/ci-secret.sh R2_BUCKET "$CHANNEL")
echo "::add-mask::$R2_ACCESS_KEY_ID"
echo "::add-mask::$R2_SECRET_ACCESS_KEY"
export R2_ACCOUNT_ID R2_ACCESS_KEY_ID R2_SECRET_ACCESS_KEY R2_BUCKET

COMMAND="$1"
shift
node scripts/maven.mjs "$COMMAND" "$MAVEN_PREFIX" "$@"

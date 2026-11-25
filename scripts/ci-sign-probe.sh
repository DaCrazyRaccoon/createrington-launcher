#!/usr/bin/env bash
# Signs a throwaway file with the signing key of a channel and verifies the signature, so a key that does not work fails the job before anything is built.
# usage: ci-sign-probe.sh <channel> <version>
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "::error::usage: ci-sign-probe.sh <channel> <version>" >&2
  exit 1
fi
CHANNEL="$1"
VERSION="$2"

PROBE="$(mktemp -d)/signing-probe"
echo "$VERSION" > "$PROBE"
bash scripts/ci-sign.sh "$PROBE" "$VERSION" "$CHANNEL"

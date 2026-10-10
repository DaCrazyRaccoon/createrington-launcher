#!/usr/bin/env bash
# Deletes the named files of a version from the package registry, each with its .sha256 and .sig, so the job can be run again. A file that is not there is fine.
# usage: PACKAGES_TOKEN=... ci-unpublish.sh <version> <file>...
# GITHUB_REPOSITORY_OWNER (matejhozlar) and PACKAGE_NAME (createrington-launcher) are read from the environment, as in the job; GITHUB_SERVER_URL defaults to the public address.
set -euo pipefail

if [ $# -lt 2 ]; then
  echo "::error::usage: ci-unpublish.sh <version> <file>..." >&2
  exit 1
fi
VERSION="$1"
shift

for NAME in PACKAGES_TOKEN GITHUB_REPOSITORY_OWNER PACKAGE_NAME; do
  if [ -z "${!NAME:-}" ]; then
    echo "::error::$NAME is not set" >&2
    exit 1
  fi
done
SERVER="${GITHUB_SERVER_URL:-https://gitea.matejhoz.com}"

BASE="$SERVER/api/packages/$GITHUB_REPOSITORY_OWNER/generic/$PACKAGE_NAME/$VERSION"
for FILE in "$@"; do
  for NAME in "$FILE" "$FILE.sha256" "$FILE.sig"; do
    STATUS=$(curl -sS -o /dev/null -w '%{http_code}' -X DELETE -H "Authorization: token $PACKAGES_TOKEN" "$BASE/$NAME")
    case "$STATUS" in
      204) echo "Deleted $BASE/$NAME" ;;
      404) echo "$NAME was not published" ;;
      *)
        echo "::error::Package registry answered HTTP $STATUS deleting $BASE/$NAME" >&2
        exit 1
        ;;
    esac
  done
done

#!/usr/bin/env bash
# Fails when one of the named files of this version is already in the package registry.
# usage: ci-unpublished.sh <version> <file>...
set -euo pipefail

VERSION="$1"
shift

if [ -z "${PACKAGES_TOKEN:-}" ]; then
  echo "::error::The PACKAGES_TOKEN secret is not set on this repository"
  exit 1
fi

BASE="$GITHUB_SERVER_URL/api/packages/$GITHUB_REPOSITORY_OWNER/generic/$PACKAGE_NAME/$VERSION"
for FILE in "$@"; do
  URL="$BASE/$FILE"
  STATUS=$(curl -sS -o /dev/null -w '%{http_code}' -I -H "Authorization: token $PACKAGES_TOKEN" "$URL")
  case "$STATUS" in
    404) echo "$FILE is not published yet" ;;
    200)
      echo "::error::$FILE is already published. Staging releases need a new version"
      exit 1
      ;;
    *)
      echo "::error::Package registry answered HTTP $STATUS for $URL"
      exit 1
      ;;
  esac
done

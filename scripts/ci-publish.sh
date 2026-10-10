#!/usr/bin/env bash
# Uploads the named files from release/, each with its .sha256 and .sig, to the package registry. When it fails halfway, ci-unpublish.sh removes what it did upload.
# usage: ci-publish.sh <version> <file>...
set -euo pipefail

VERSION="$1"
shift

BASE="$GITHUB_SERVER_URL/api/packages/$GITHUB_REPOSITORY_OWNER/generic/$PACKAGE_NAME/$VERSION"
for FILE in "$@"; do
  for NAME in "$FILE" "$FILE.sha256" "$FILE.sig"; do
    curl --fail-with-body -sS -X PUT \
      -H "Authorization: token $PACKAGES_TOKEN" \
      --upload-file "release/$NAME" \
      "$BASE/$NAME"
    echo "Published $BASE/$NAME"
  done
done

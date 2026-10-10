#!/usr/bin/env bash
# Deletes the named files of a version from the package registry, each with its .sha256 and .sig, so the job can be run again. A file that is not there is fine.
# usage: ci-unpublish.sh <version> <file>...
set -euo pipefail

VERSION="$1"
shift

BASE="$GITHUB_SERVER_URL/api/packages/$GITHUB_REPOSITORY_OWNER/generic/$PACKAGE_NAME/$VERSION"
for FILE in "$@"; do
  for NAME in "$FILE" "$FILE.sha256" "$FILE.sig"; do
    STATUS=$(curl -sS -o /dev/null -w '%{http_code}' -X DELETE -H "Authorization: token $PACKAGES_TOKEN" "$BASE/$NAME")
    case "$STATUS" in
      204) echo "Deleted $BASE/$NAME" ;;
      404) echo "$NAME was not published" ;;
      *)
        echo "::error::Package registry answered HTTP $STATUS deleting $BASE/$NAME"
        exit 1
        ;;
    esac
  done
done

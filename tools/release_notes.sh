#!/usr/bin/env bash
# Writes the notes of a release from CHANGELOG.md. Stops if the tag, the version
# and the changelog don't fit together.
#
# Usage: bash tools/release_notes.sh <file>
set -euo pipefail
file=$(realpath -m "$1")
cd "$(dirname "$0")/.."

version=$(bash tools/version.sh)
if [ "${GITHUB_REF_TYPE:-}" = tag ] && [ "$GITHUB_REF_NAME" != "v$version" ]; then
  echo "::error::The tag is $GITHUB_REF_NAME, but the version in Cargo.toml is $version."
  exit 1
fi

# The part between this version's heading and the next one.
changes=$(awk -v heading="## [$version]" '
  /^## / { found = index($0, heading) == 1; next }
  found
' CHANGELOG.md)
if [ -z "${changes//[[:space:]]/}" ]; then
  echo "::error::CHANGELOG.md has no changes for version $version."
  exit 1
fi

repository=https://github.com/DinarW/dbd-overlay
cat > "$file" <<NOTES
$changes

**Install or update:** download \`dbd-overlay-$version-setup.exe\` below and follow [these steps]($repository#install). [Check your download]($repository/blob/v$version/SECURITY.md#check-your-download) shows how to make sure that GitHub built it.
NOTES

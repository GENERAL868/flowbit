#!/usr/bin/env bash
# Writes the text of a release: what CHANGELOG.md says about the version, what to
# download, and the merged pull requests, grouped by label (see .github/release.yml).
# Usage: release-notes.sh <version> <commit>
set -euo pipefail
version="$1"
commit="$2"
cd "$(dirname "$0")/../.."

awk -v start="## [$version]" '
  index($0, start) == 1 { on = 1; next }
  on && (/^## / || /^\[.*\]: /) { exit }
  on
' CHANGELOG.md
sed "s/{version}/$version/g" .github/release-notes.md
echo
gh api "repos/$GITHUB_REPOSITORY/releases/generate-notes" \
  -f tag_name="v$version" -f target_commitish="$commit" --jq .body

#!/usr/bin/env bash
# Writes the text of a release: what CHANGELOG.md says about the version, what to
# download, and a link to every change since the version before.
# Usage: release-notes.sh <version> <commit>
set -euo pipefail
version="$1"
commit="$2"
cd "$(dirname "$0")/../.."

# Releases show every line break, so wrapped lines are joined first
awk -v start="## [$version]" '
  index($0, start) == 1 { on = 1; next }
  on && (/^## / || /^\[.*\]: /) { exit }
  on && /^  [^ ]/ { sub(/^ +/, " "); line = line $0; next }
  on { if (started) print line; line = $0; started = 1 }
  END { print line }
' CHANGELOG.md
sed "s/{version}/$version/g" .github/release-notes.md
echo
gh api "repos/$GITHUB_REPOSITORY/releases/generate-notes" \
  -f tag_name="v$version" -f target_commitish="$commit" --jq .body \
  | grep '^\*\*Full Changelog\*\*' || true

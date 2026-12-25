#!/usr/bin/env bash
# The version of the next release, from the commits since the last tag: "feat: …" raises the
# middle number, "feat!: …" the first, anything else the last. The first release is 1.0.0.
set -euo pipefail
last="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)"
[ -n "$last" ] || { echo 1.0.0; exit; }
IFS=. read -r major minor patch <<< "${last#v}"
subjects="$(git log --format=%s "$last..HEAD")"
if grep -qE '^[a-z]+(\([^)]*\))?!: ' <<< "$subjects"; then echo "$((major + 1)).0.0"
elif grep -qE '^feat(\([^)]*\))?: ' <<< "$subjects"; then echo "$major.$((minor + 1)).0"
else echo "$major.$minor.$((patch + 1))"; fi

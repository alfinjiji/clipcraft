#!/usr/bin/env bash
# Release notes as Markdown: what changed since the last tag, and how to install.
# Usage: packaging/release-notes.sh 1.2.3 [debug]   ("debug": the APK has no lasting key)
set -euo pipefail
version="${1:?version}"
last="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)"
echo "## What changed"
if [ -n "$last" ]; then
  git log --no-merges --format='- %s' "$last..HEAD" | sed -E 's/^- [a-z]+(\([^)]*\))?!?: (.)/- \u\2/'
else
  echo "First release of the new ClipCraft, rebuilt from scratch. The README lists what it can do."
fi
cat <<NOTES

## Install
- **Android 10 or newer (64-bit):** open \`clipcraft_$version.apk\` on the phone.
- **Ubuntu 24.04:** \`sudo apt install ./clipcraft_${version}_amd64.deb\`

The README has the full steps. \`SHA256SUMS\` lets you check the downloads.
NOTES
if [ "${2:-}" = debug ]; then cat <<'NOTES'

> **This APK is signed with a temporary key**, so the next version cannot be installed over it:
> the app has to be uninstalled first, which deletes its projects. To end this, add a signing key
> once, as described under "Signing" in the README.
NOTES
fi

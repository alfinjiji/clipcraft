#!/usr/bin/env bash
# Release notes as Markdown: what changed since the last tag, and how to install.
# Usage: packaging/release-notes.sh 1.2.3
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
- **Android 10 or newer (64-bit):** open \`clipcraft_$version.apk\` on the phone. It installs over version 1.12 or
  newer. Version 1.11 or older has to be uninstalled first, **which deletes its projects**: see the README.
- **Ubuntu 24.04:** \`sudo apt install ./clipcraft_${version}_amd64.deb\`
- **Windows 10 or 11 (64-bit):** run \`clipcraft_${version}_windows_setup.exe\`. Windows does not know
  the publisher: choose **More info**, then **Run anyway**.
- **Mac with an Apple chip, macOS 12 or newer:** open \`clipcraft_${version}_macos_arm64.dmg\` and drag
  ClipCraft to Applications. The first start needs a step in System Settings; see the README.

The README has the full steps. \`SHA256SUMS\` lets you check the downloads.
NOTES

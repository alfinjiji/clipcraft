#!/usr/bin/env bash
# Fails unless an APK is signed with ClipCraft's own key and nothing else: with any other, Android
# refuses to install it over the version people have.
# Usage: packaging/check-apk.sh clipcraft_1.2.3.apk
set -euo pipefail
apk="${1:?apk}"
# SHA-256 of the certificate, which is in every APK and no secret. It must never change.
ours=3da9b2e9fcdf1e6e7b72552fd2aa53e782eb7ffc673401104b86bf926e4e0273
tools="$(find "${ANDROID_HOME:?}/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)"
certs="$("$tools/apksigner" verify --print-certs "$apk")"
found="$(sed -nE 's/.*certificate SHA-256 digest: ([0-9a-f]{64})$/\1/p' <<< "$certs" | sort -u)"
if [ "$found" != "$ours" ]; then
  echo "::error::$apk is signed with ${found:-no known key}, not with ClipCraft's key $ours. See Signing in README.md." >&2
  exit 1
fi
echo "$apk is signed with ClipCraft's key."

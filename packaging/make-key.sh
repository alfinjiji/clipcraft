#!/usr/bin/env bash
# Makes the key that signs the Android app and hands it to GitHub as repository secrets.
# Run once on your own computer; needs a Java JDK (keytool), and gh signed in to GitHub.
set -euo pipefail
repo=alfinjiji/clipcraft
file="${1:-$HOME/clipcraft-key.jks}"
[ ! -e "$file" ] || { echo "$file already exists; not touching it." >&2; exit 1; }
gh auth status > /dev/null
password="$(head -c 24 /dev/urandom | base64 | tr -d '/+=')"
umask 077
CLIPCRAFT_KEY="$password" keytool -genkeypair -keystore "$file" -storetype PKCS12 -alias clipcraft \
  -keyalg RSA -keysize 3072 -validity 20000 -dname "CN=ClipCraft" \
  -storepass:env CLIPCRAFT_KEY -keypass:env CLIPCRAFT_KEY
printf '%s\n' "$password" > "$file.password"
base64 -w0 "$file" | gh secret set CLIPCRAFT_KEYSTORE_BASE64 --repo "$repo"
printf '%s' "$password" | gh secret set CLIPCRAFT_KEYSTORE_PASSWORD --repo "$repo"
echo "Done. Keep copies of $file and $file.password somewhere safe:"
echo "without them no later version can be installed over the app."

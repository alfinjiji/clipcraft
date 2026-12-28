#!/usr/bin/env bash
# Makes the key that signs the Android app, and hands it to GitHub as repository secrets.
# Run once on your own computer. Needs only openssl, which Ubuntu and Macs have. With gh signed
# in to GitHub the secrets are stored for you; without, two files are left to paste from.
set -euo pipefail
repo=alfinjiji/clipcraft
file="${1:-$HOME/clipcraft-key.jks}"
[ ! -e "$file" ] || { echo "$file already exists; not touching it." >&2; exit 1; }
# Another key would end updates for everyone who has the app. Stops, too, if GitHub does not answer.
if command -v gh > /dev/null && gh auth status > /dev/null 2>&1; then
  secrets="$(gh secret list --repo "$repo")"
  if grep -q '^CLIPCRAFT_KEYSTORE_' <<< "$secrets"; then
    echo "GitHub has a key already. With another one no phone could update the app; not touching it." >&2
    exit 1
  fi
fi
umask 077
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
password="$(openssl rand -hex 24)"
openssl req -x509 -newkey rsa:3072 -sha256 -days 20000 -nodes -subj "/CN=ClipCraft" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2> /dev/null
CLIPCRAFT_KEY="$password" openssl pkcs12 -export -name clipcraft -passout env:CLIPCRAFT_KEY \
  -inkey "$work/key.pem" -in "$work/cert.pem" -out "$file"
printf '%s' "$password" > "$file.password"
if command -v gh > /dev/null && gh auth status > /dev/null 2>&1; then
  openssl base64 -A -in "$file" | gh secret set CLIPCRAFT_KEYSTORE_BASE64 --repo "$repo"
  printf '%s' "$password" | gh secret set CLIPCRAFT_KEYSTORE_PASSWORD --repo "$repo"
  echo "Done. Both secrets are on GitHub."
else
  openssl base64 -A -in "$file" > "$file.base64"
  cat << TEXT
The key is made. Now open
  https://github.com/$repo/settings/secrets/actions/new
and add two secrets there, each with the whole text of a file:
  CLIPCRAFT_KEYSTORE_BASE64    $file.base64
  CLIPCRAFT_KEYSTORE_PASSWORD  $file.password
TEXT
fi
echo "Keep copies of $file and $file.password somewhere safe, and show them to nobody:"
echo "without them no later version can be installed over the app."
echo "Then put this fingerprint into packaging/check-apk.sh:"
openssl x509 -in "$work/cert.pem" -outform DER | openssl dgst -sha256 -r | cut -d' ' -f1

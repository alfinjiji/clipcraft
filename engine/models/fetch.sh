#!/usr/bin/env bash
# Downloads the speech model for automatic captions and checks that it is the expected file.
set -euo pipefail
cd "$(dirname "$0")"
SHA=422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898
URL=https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin
check() { echo "$SHA  $1" | shasum -a 256 --check --status; }
if [ -f speech.bin ] && check speech.bin; then exit 0; fi
curl -sSfL --retry 4 "$URL" -o speech.part
check speech.part || { echo "The downloaded speech model is not the expected file." >&2; rm speech.part; exit 1; }
mv speech.part speech.bin

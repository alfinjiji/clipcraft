#!/usr/bin/env bash
# Downloads the models that are too large for the repository, for automatic captions, for taking voices
# and music apart, for filling in what was taken out of a picture, and the colour emoji font for Android,
# and checks that they are the expected files.
set -euo pipefail
cd "$(dirname "$0")"
get() { # file, sum, address: on huggingface.co unless it says where
  local from="$3"
  [[ $from == https://* ]] || from="https://huggingface.co/$from"
  if [ -f "$1" ] && echo "$2  $1" | shasum -a 256 --check --status; then return; fi
  curl -sSfL --retry 4 "$from" -o "$1.part"
  echo "$2  $1.part" | shasum -a 256 --check --status || { echo "The downloaded $1 is not the expected file." >&2; rm "$1.part"; exit 1; }
  mv "$1.part" "$1"
}
get speech.bin 422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898 \
  ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin
get voice.onnx 24cef84aedcd1fe87c0b743ef3370ad34dc1fabf6c9014d6128a75a538c7b668 \
  csukuangfj/sherpa-onnx-spleeter-2stems-fp16/resolve/93ba771920ade509f8cbd6825b1a90856c797e08/vocals.fp16.onnx
get fill.onnx 593eba0b7e04730f1b61c0a3cbca68d97d8d6a7ff5c6a44a7b9d7fcd880fc5ae \
  andraniksargsyan/migan/resolve/406830d0fa60666da0071c342ad2fbc8f30c5c64/migan.onnx
# Recent phones only have emoji drawn as shapes, which the text drawing here cannot do.
get emoji.ttf 39ee3c587e10e89669b9ff32703261d10d5f9c4dd5ad147b6b5a1c5200591817 \
  https://raw.githubusercontent.com/googlefonts/noto-emoji/v2.047/fonts/NotoColorEmoji.ttf

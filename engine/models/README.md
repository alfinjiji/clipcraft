# Models

- `person.onnx`: finds people. MediaPipe Selfie Segmenter (general, 256 × 256) by Google,
  Apache License 2.0, from
  `https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_segmenter/float16/latest/selfie_segmenter.tflite`
  (SHA-256 `191ac9529ae506ee0beefa6b2c945a172dab9d07d1e802a290a4e4038226658b`),
  converted without changes to the weights by `convert.py`. Outputs differ from the original by
  at most 0.00002.
- `speech.bin`: hears speech. Whisper base (5-bit, from `ggerganov/whisper.cpp`) by OpenAI, MIT licence. Not in the repository;
  `fetch.sh` downloads it and checks it. Without it the app builds, without automatic captions.

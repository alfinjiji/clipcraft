# Models

- `person.onnx`: finds people. MediaPipe Selfie Segmenter (general, 256 × 256) by Google,
  Apache License 2.0, from
  `https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_segmenter/float16/latest/selfie_segmenter.tflite`
  (SHA-256 `191ac9529ae506ee0beefa6b2c945a172dab9d07d1e802a290a4e4038226658b`),
  converted without changes to the weights by `convert.py`. Outputs differ from the original by
  at most 0.00002.
- `face.onnx`: finds faces. MediaPipe BlazeFace (full range) by Google, Apache License 2.0, from
  `https://huggingface.co/litert-community/MediaPipe-FaceDetector-BlazeFace-Full-Range`
  (SHA-256 `3698b18f063835bc609069ef052228fbe86d9c9a6dc8dcb7c7c2d69aed2b181b`), converted by `convert.py`.
- `mesh.onnx`: finds the places in a face. MediaPipe Face Landmarker by Google, Apache License 2.0:
  `face_landmarks_detector.tflite` in `face_landmarker.task` from
  `https://huggingface.co/litert-community/MediaPipe-FaceLandmarker`
  (SHA-256 `64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff`), converted by `convert.py`.
  Both give the originals' results to within 0.001 of the numbers they return.
- `pose.onnx`: finds the places of a body. MediaPipe Pose Landmarker by Google, Apache License 2.0, from
  `https://huggingface.co/opencv/pose_estimation_mediapipe`
  (SHA-256 `9d89c599319a18fb7d2e28451a883476164543182bafca5f09eb2cf767ed2f3f`), unchanged.
- `voice.onnx`: takes voices out of music. Spleeter (two parts) by Deezer, MIT licence, from
  `https://huggingface.co/csukuangfj/sherpa-onnx-spleeter-2stems-fp16`, unchanged. Not in the repository;
  `fetch.sh` downloads it and checks it. Without it the app builds, without "Voice or music only".
- `fill.onnx`: makes up what was behind something that was taken out. MI-GAN by Picsart AI Research, MIT licence, from
  `https://huggingface.co/andraniksargsyan/migan`, unchanged. Not in the repository; `fetch.sh` downloads it and
  checks it. Without it the app builds, without "Remove".
- Indian languages, `more` languages and translation: files that users add themselves. `language.py` and
  `translate.py` make them and
  `.github/workflows/languages.yml` publishes them; sources and authors are named there.
- `speech.bin`: hears speech. Whisper base (5-bit, from `ggerganov/whisper.cpp`) by OpenAI, MIT licence. Not in the repository;
  `fetch.sh` downloads it and checks it. Without it the app builds, without automatic captions.
- `emoji.ttf`: Noto Color Emoji 2.047 by Google, SIL Open Font License, from `googlefonts/noto-emoji`,
  unchanged. Only the Android app carries it: recent phones have no emoji that can be drawn here. Not in
  the repository; `fetch.sh` downloads it and checks it.

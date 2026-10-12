# Synthetic media fixture

`blue-vp8.webm` is original generated test media: ten 160×90 frames at 10 FPS, one second, no audio. Every frame has a #3366cc field and a small #d5ee86 marker moving along the bottom. It uses no external footage, fonts or artwork. These synthetic fixture bytes are dedicated to the public domain under [CC0-1.0](https://creativecommons.org/publicdomain/zero/1.0/); this does not select a license for the application code.

The JSON sidecar records expected dimensions, duration, codec, byte size, SHA-256 and generator browser. Committed SHA-256: `994a5a115e9fc9a2d4b7e02b23b9ddc671a9a4192e8ba72ca89f4858f49c1174`. Tests use these checked-in bytes, not a freshly encoded file at every run.

To regenerate, run the dev server on 4173 and then:

```sh
npm run dev -- --port 4173
# in another terminal, using installed Playwright Chromium:
npm run fixtures:generate
# alternatively, with installed Google Chrome in a POSIX shell:
PLAYWRIGHT_CHANNEL=chrome npm run fixtures:generate
```

The script imports the isolated Vite-served generator at `/qualification/fixture.ts`; it intentionally requires a development server, not the built production preview. The frame recipe is deterministic. Encoded bytes can differ across codec/browser versions; regeneration updates the JSON hash/browser and must be reviewed with decode/pixel tests. The current fixture was generated using Chrome 154.0.8037.97 and Mediabunny 1.61.3 with VP8 at 200,000 bit/s and an initial keyframe. Never replace it with private or proprietary video.

## M3 originals

The six additional originals share the same CC0 dedication. `av-vp8-opus.webm` is three seconds of 320×180 VP8 at 24 FPS plus stereo 48 kHz Opus. `colors-avc.mp4` is 320×180 H.264 at 30 FPS. `colors-vfr.mp4` and `colors-vfr.webm` use 160×90 variable presentation times: 0, .04, .16, .24, .44, .5, .75, 1, 1.2, 1.6, 2, 2.1, 2.8, 3 seconds. The last listed timestamp is the explicit endpoint, not another frame. VFR WebM lacks a reliable terminal duration and is a deliberate rejection fixture.

Video fields are #ee2222 before one second, #22dd22 before two seconds, then #2222ee. A white 6×6 marker starts at x=4+(frameIndex mod 12)×10, y=height−14. `mono-44100.wav` and `stereo-48000.wav` are three-second signed 16-bit PCM at their named rates. Original sine tones begin at exactly one second, 440 Hz left/mono and 660 Hz right. Opus uses the same input PCM. Expected frame identity and onset derive from this input recipe, not the editor output.

Recipe: [preview-fixtures.ts](../../apps/web/qualification/preview-fixtures.ts). Sizes, SHA-256, actual decoder configurations, timestamps and generator Chrome version: [qualification JSON](../../docs/implementation/MILESTONE_3_QUALIFICATION.json). Regenerate with a dev server on 4173 and `PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-preview.mjs`; inspect resulting binary/hash changes and rerun fidelity tests. Browser encoder output can vary by version; routine tests consume committed bytes.

## M3.1 originals and large I/O fixtures

`pal-sdr-avc.mp4` is the owned `colors-avc.mp4` with H.264 metadata changed to BT.470BG primaries/matrix and SMPTE 170M transfer by FFmpeg’s `h264_metadata` bitstream filter. Compressed picture samples are retained, and the same CC0 dedication applies. It covers an SDR false rejection found during owner-media testing. The generator includes its recipe; [compatibility.json](compatibility.json) records the checked-in bytes/hash. Browser tests verify first/last field colors, playback and reopening; unit tests retain rejection of HDR/P3 configurations. Native browser conversion handles these SDR tags; this does not introduce HDR tone mapping or arbitrary color grading.

The same CC0-1.0 dedication covers all M3.1 synthetic bytes. `av-h264-aac.mp4` copies the owned H.264 color/marker video and encodes the owned stereo PCM to AAC-LC at 128 kbit/s. `tone.mp3` uses libmp3lame at 128 kbit/s from that same PCM. `av-h264-alac.mp4` pairs the owned H.264 with ALAC for the deliberately unsupported-audio/video-only choice. `red-4k.mp4` is one second of synthetic 3840×2160 red at 30 FPS; `long-601s.mp4` is a synthetic blue 160×90, 1 FPS, 601-second source. [Sizes and SHA-256](compatibility.json). No external footage/music is used.

Regenerate with optional native FFmpeg 6.1.1 (the recorded Ubuntu build includes libx264/libmp3lame):

```sh
node scripts/generate-compatibility-fixtures.mjs
# CLIPCRAFT_FFMPEG may select another installed binary.
# CLIPCRAFT_LARGE_FIXTURES selects the generated large-file directory.
```

The script also generates a 12-second 1280×720 H.264 testsrc2 at CRF 10/ultrafast (~19.95 MiB), plus a three-second original H.264 MP4 extended to exactly 2 GiB by a legal `free` box. Large files stay outside Git. The padded fixture validates large-file byte handling, not two GiB of compressed footage. Browser regressions generate a smaller 16-MiB padded MP4 from the committed original without FFmpeg; that import-only regression needs no FFmpeg/download. M4 export browser tests now require development-only FFmpeg/ffprobe for independent validation. Changes to encoder versions may change bytes and require hash/fixture review. Native FFmpeg decoded AAC/MP3 reference audio is recorded in [independent evidence](../../docs/implementation/MILESTONE_3_1_AUDIO_REFERENCE.json). The editor ships no FFmpeg binary or transcoding service.

M5 owned fixtures: `overlay-alpha.png` is a generated 160×90 RGBA red/green checker with transparent borders/half alpha; `oriented.jpg` is an owned red/blue 80×40 JPEG with EXIF orientation 6 (display 40×80), generated using development-only FFmpeg; `manual-captions.srt` contains two original plain-text cues. Regenerate with `node scripts/generate-static-fixtures.mjs` (FFmpeg/CLIPCRAFT_FFMPEG required). No private media or copied creator content is present. Bundled Noto Sans font test inputs retain their separate OFL license/provenance in `apps/web/src/assets/fonts`.

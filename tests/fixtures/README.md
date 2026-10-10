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

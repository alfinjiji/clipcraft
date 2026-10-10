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

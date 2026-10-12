# M6 qualification with Chrome and the user's system GPU

When no GPU cloud host is provided, the owner authorized **installed desktop Chrome using the user's system GPU** as the default qualification environment. This runs the same approved shared WebGL2 worker used for preview and encoder ingestion. The browser selects its GPU through its normal graphics configuration; no cloud rendering service, different export renderer or forced GPU/blocklist override is introduced.

This is a qualification workflow for the isolated prototype. Full M6 effects are still blocked by the recorded cloud SwiftShader throughput failures. Local hardware performance has not been measured. A successful local initial study must still be followed by the original changing-media/audio/export/lifecycle and complete native/Docker application gates before completed-feature publication. The owner separately authorized a draft PR containing the qualification study so it can be tested on local hardware. Existing non-effect projects retain the supported M4/M5 rendering path.

## Requirements

- A checkout of `feature/milestone-6-effects-transitions` from the draft qualification PR, or the prepared source bundle. Latest main alone does not contain this prototype.
- Installed desktop Google Chrome, a graphical desktop session and a supported system GPU/driver. Enable Chrome's "Use graphics acceleration when available" setting and restart Chrome if changed. `chrome://gpu` is useful for diagnosis; the runner records the actual test browser's renderer and driver, so a setting alone does not prove hardware use.
- The pinned Node 24.13.1/npm 11.8.0 toolchain, GNU Make, and development-only FFmpeg/ffprobe with H.264 fixture encoding. Follow [setup](SETUP.md). These qualification tools are not end-user application dependencies.

The commands below use a POSIX shell on Linux/macOS. Run them on the GPU-equipped desktop itself. A browser in the managed cloud workspace cannot use a separate user's GPU automatically. Browser tests create their own temporary browser context; do not attach a personal Chrome profile or use private media.

## Run the unchanged study

From the repository root, install locked dependencies with `make setup`. Generate the four owned fixtures; these are the same sources used in the preserved native/Docker studies:

```sh
mkdir -p /tmp/clipcraft-m6-media
ffmpeg -y -v error -f lavfi -i testsrc2=size=1280x720:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-720.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=720x1280:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-720-portrait.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-1080.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=1080x1920:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-1080-portrait.mp4
make dev DEV_ARGS='--port 5273 --strictPort'
```

Keep the server running. In a second terminal at the repository root:

```sh
node scripts/qualify-m6-webgl.mjs
```

With no selectors, the runner chooses `user-system`, Playwright's installed `chrome` channel and **headed** mode. It prints those selections, records the actual Chrome version/GPU/driver/capabilities, runs all four canonical profiles and preserves raw references/timings/encoder/cleanup evidence. It does not fall back silently to headless Chromium or software rendering when Chrome is unavailable. Chrome may itself select a software renderer; that is reported rather than labeled hardware acceleration.

Default report: `/tmp/clipcraft-m6-webgl-user-system.json`. Actual encoded files: `/tmp/clipcraft-m6-webgl-output`. Report/output/media/base-URL selectors remain available as documented in [WebGL status](../implementation/MILESTONE_6_WEBGL_STATUS.md). Preserve the report and command exit status. Stop the development server you started when finished. Share the report for evidence review; no credentials or personal media are needed.

## Gate and environment distinctions

The study keeps 720p/1080p portrait/landscape, radius 24, all seven modes, 20 measured frames per mode after five warmups, >28.5 sustained FPS, <=1/255 uncompressed maximum channel error, <=8/255 decoded mean error, <=96 MiB nominal scratch and <=128 MiB owned input. Worker ping P95 remains <=50 ms. No quality or frame-rate change accompanies the local default. The strict existing playback/audio requirements remain separate mandatory full qualification.

`PASS_INITIAL_GATE` is necessary initial evidence, not M6 completion. Any failed capability, correctness, resource or performance gate still stops full implementation. Unknown acceleration metadata remains unknown. Non-Linux `/proc` RSS sampling is unavailable and must not be interpreted as zero memory use; full memory/lifecycle qualification needs appropriate native instrumentation.

To reproduce the prior cloud/pinned-browser study explicitly:

```sh
CLIPCRAFT_M6_GPU_ENVIRONMENT=native node scripts/qualify-m6-webgl.mjs
```

`CLIPCRAFT_M6_GPU_ENVIRONMENT=docker` also defaults to pinned headless Chromium. Neither mode establishes user-GPU support. A supplied GPU cloud host can use explicit `PLAYWRIGHT_CHANNEL`/`CLIPCRAFT_HEADED` selections appropriate to its installed browser and display. Retain each environment's results separately; the existing CPU, native and Docker failure records remain unchanged.

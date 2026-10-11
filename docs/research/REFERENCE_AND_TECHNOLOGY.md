# Public reference and technology research

Reviewed 2026-10-10. Sources below are public primary product, specification, project and API documentation. No signed-in editor inspection, proprietary code, private assets, runtime benchmark or hands-on compatibility test was performed. Marketing descriptions inform scope, not verified parity or pricing guarantees.

## Public reference workflow

CapCut's public web-editor page describes upload, timeline editing, text/audio/effects and configurable export. ClipCraft adopts these broad workflow categories and translates them into independently specified acceptance criteria. This is not an assertion that all advertised functions are available free, locally, or in every region. [CapCut online video editor](https://www.capcut.com/tools/online-video-editor).

The reference motivates a workspace with media organization, transport, timeline, properties and export; precise behavior and original visual design will be determined by ClipCraft's contracts. Templates, stock assets and direct social publishing are outside MVP. See PRODUCT for requirement IDs.

## Browser media and file I/O

- WebCodecs: low-level timed video/audio primitives with secure-context/configuration/resource requirements. Select for deterministic processing; probe per device rather than promise every codec. [W3C specification](https://www.w3.org/TR/webcodecs/).
- Mediabunny: selected container I/O adapter; its documented reading/writing and WebCodecs integration reduce bespoke demux/mux work. Browser codec availability remains external to library support. Validate selected version, lazy I/O, timing and cancellation with fixtures. [Introduction](https://mediabunny.dev/guide/introduction), [supported formats/codecs](https://mediabunny.dev/guide/supported-formats-and-codecs). It is MPL-2.0; record notices and review covered-source modifications. [License](https://github.com/Vanilagy/mediabunny/blob/main/LICENSE).
- FFmpeg native: use as development oracle and fixture generator; a future optional render service is possible but must not become an MVP requirement. Enabled libraries determine build licensing obligations. [Project licensing](https://ffmpeg.org/legal.html).
- FFmpeg.wasm: optional future compatibility adapter. Its FAQ reports substantial native-performance differences and input-size limitations for its current implementation; do not generalize those figures to every possible Wasm runtime/build. Measure a pinned build before adopting. [FAQ](https://ffmpegwasm.netlify.app/docs/faq/), [performance notes](https://ffmpegwasm.netlify.app/docs/performance/).
- MediaRecorder: format probes exist, but resource failures remain possible. Real-time recording is not the selected offline export strategy. [API documentation](https://developer.mozilla.org/en-US/docs/Web/API/MediaRecorder/isTypeSupported_static).
- IndexedDB/OPFS: choose structured snapshots plus local byte storage; quota/persistence/clearing semantics require backups and relink. [Storage quotas](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria), [OPFS](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system).

Canvas 2D and Web Audio are selected for the baseline; WebGL2 will be evaluated for effects, and WebGPU remains an optional experiment. These architectural choices are engineering judgments, not performance results. Check API documentation again when implementing the chosen interfaces.

## Optional AI investigation

- Speech recognition/captions: investigate whisper.cpp CPU-first local inference, accuracy by language, model size, transcript word timing and cancellation. No model is downloaded in M0. [whisper.cpp project](https://github.com/ggml-org/whisper.cpp).
- Background removal: rembg is a candidate for still-image masks, not proof of temporally stable video segmentation. Its repository distinguishes wrapper licensing from weight licensing; avoid adopting an unreviewed default weight set. Validate mask quality, per-frame flicker and inference cost before proposing video use. [rembg project](https://github.com/danielgatis/rembg).
- Speech enhancement: investigate DeepFilterNet as a separate optional worker/service; benchmark quality, latency and model/build terms. [DeepFilterNet license](https://github.com/Rikorose/DeepFilterNet/blob/main/DeepFilterNet/LICENSE).
- Video analysis: begin with deterministic scene/silence analysis before optional heavier models. Generated suggestions are reviewable commands, not destructive automatic timeline changes.

No AI dependency or paid service is selected for MVP. Implementation plans must inventory model weights separately, allow CPU operation, document downloads and avoid automatic uploads.

## Toolchain implications

Choose React/TypeScript/Vite/Tailwind/Zustand for maintainable UI and npm workspaces for low operational overhead. Pin exact versions at M1 using current official requirements and an active Node LTS; Vite's current guide states minimum Node versions, not a promise about future releases. [Vite guide](https://vite.dev/guide/).

Recheck sources at each relevant milestone. The selected stack and model are concrete design decisions; codec support, performance, browser matrix and optional inference quality remain measured qualification tasks.

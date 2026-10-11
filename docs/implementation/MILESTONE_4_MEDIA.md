# M4 media compatibility

Recorded environment: Chrome 154.0.8037.97/Linux, native WebCodecs through pinned Mediabunny 1.61.3. These are measured combinations, not universal browser or container guarantees. Existing [M3.1 input qualification](MILESTONE_3_1_MEDIA.md) remains applicable; an input decoder does not imply an output encoder.

## Input to qualified output

- H.264/AAC MP4 → VP9/Opus WebM: real import, timeline composition, retained embedded audio, independent output decode and native downloaded-file playback.
- VP8/Opus WebM → VP9/Opus WebM: real decoded video/audio preserved; the VP8 **output** exclusion does not disable existing VP8 input support.
- MP3 and signed 16-bit mono 44.1 kHz PCM WAV → VP9/Opus WebM with black video where no visual clip is active: shared 48 kHz stereo mixing, audible independently decoded output.
- H.264 video-only MP4 → H.264 video-only MP4: actual native output with no invented/missing audio track; sampled opacity parity.
- Landscape and actual portrait H.264 sources → corresponding WebM profiles: orientation, source crop/transforms and output shape preserved. Owned encoded 720p source above ten MiB qualifies import/export beyond the former size bound.

## Offered output configurations

- WebM VP9 + Opus (when active audio is present): 1280×720, 720×1280, 720×720; 1920×1080, 1080×1920, 1080×1080; fixed 30 FPS. Target video bitrate 5 Mb/s for 720 profiles, 8 Mb/s for 1080; active audio 128 kb/s, 48 kHz stereo. Codec/profile probe outputs decode independently at each shape and size. Layered pixel/audio parity and separate landscape benchmarks further qualify the implementation.
- MP4 H.264 without audio: the same dimensions/FPS, where a native configuration roundtrip succeeds. Audibly active projects require AAC as well; AAC encoding is unavailable in this environment, so those MP4 configurations are blocked explicitly.
- WebM VP8 output: actual encoding/mux/decode availability succeeds, but mixed-color fidelity fails independent default decoding (RGB MAE 17.50 against limit 8). Not offered. VP9 passes the unchanged test (maximum measured MAE 1.21).

Every live job rechecks the selected configuration and validates finalized output. No unsupported audio is silently removed and no format is silently substituted. Unsupported/missing content, quota errors and codec/worker failures block success/download.

## Qualification boundary

Two simultaneous video layers and four active audio sources; current safety ceilings ten minutes/500 clips/one-GiB output. These are bounds, not measured long-project throughput guarantees. Only the documented sixty-second owned-source workload has performance evidence. Still images/static titles/fonts, HDR/wide-gamut/unusual camera timing, other browsers, AAC output and arbitrary codecs remain unavailable or unqualified. OPFS/Web Locks are required; no runtime FFmpeg or remote upload.

[Full results and reproduction](MILESTONE_4_STATUS.md), [codec artifact](MILESTONE_4_CODECS.json), [performance artifact](MILESTONE_4_PERFORMANCE.json), [ADR 0012](../decisions/0012-offline-video-audio-export.md).

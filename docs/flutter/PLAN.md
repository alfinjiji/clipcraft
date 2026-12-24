# ClipCraft fresh start: Flutter implementation plan

Status: **draft for owner review. No application code is authorized by this document.**
Primary targets: Android and desktop. Secondary: iOS, then web.

## 1. What we are building

A fast multi-track short-form video editor with the capabilities creators expect from
the category CapCut belongs to. It is an **original product**: its own name, visual
design, icons, layout details, effects, templates, fonts and music.

We do not decompile the CapCut APK or copy its code, shaders, models, assets or screens.
That material belongs to someone else, and shipping it risks store removal and legal
claims. It would also help little: the hard parts are device-specific media plumbing
that we need to own. References we do use: owner-described workflows, public help pages,
platform documentation, and general editing conventions (timeline, trim handles, layers).

## 2. Why the current version falls short

| Evidence in this repo | Consequence |
| --- | --- |
| Effects run per pixel on the CPU in browser workers | A 60 s effects export took 18-22 minutes on the software test host |
| Smooth effects playback depends on an approximate preview with a 240 px short edge | Preview does not look like the export |
| The qualification host had no hardware GPU; support is recorded for Linux Chrome only | No evidence for phones or typical desktops |
| Available codecs depend on the browser (AAC encode was missing, so MP4 was video-only) | The normal MP4 workflow is unreliable |
| Milestones validated infrastructure in depth before broad workflows | Much test evidence, few creator features |

Source: `docs/implementation/MILESTONE_6_APPLICATION_STATUS.md`, `docs/PRODUCT.md`.

**Keep as ideas and test cases:** integer-frame timeline, rational source time,
non-destructive commands with undo, versioned project validation, one render path for
preview and export, missing-media relink. **Replace:** all TypeScript/React code.

## 3. Architecture

Flutter draws the interface. It must never carry video frames through Dart.

```text
Flutter UI (Dart)       timeline, inspector, media browser, gestures, shortcuts
     | commands / state snapshots (typed FFI)       ^ GPU texture handle
Rust engine             project model, undo, scheduler, audio mixer, render graph
     | GPU compositor (wgpu)      | codec interface
Platform adapters       Android: MediaCodec, AAudio, HardwareBuffer
                        Windows: Media Foundation/D3D11, WASAPI
                        macOS/iOS: VideoToolbox, CoreAudio
                        Linux: VA-API plus LGPL FFmpeg, PipeWire
                        Web: WebCodecs, WebGPU, WebAudio (engine as WASM)
```

| Decision | Recommendation | Alternative and why not |
| --- | --- | --- |
| Engine language | Rust | C++ has more media examples, but parsing untrusted media favours memory safety |
| GPU layer | wgpu, one shader set in WGSL | Separate Vulkan/Metal/D3D renderers multiply effects and parity work |
| Codecs | OS hardware codecs behind one interface | FFmpeg everywhere costs battery, size and speed |
| Android engine | Same Rust engine | Media3 Transformer is a good fallback for export, but its `CompositionPlayer` was introduced as experimental and is Android-only |
| FFmpeg | LGPL build, dynamically linked, desktop only | GPL components such as x264 would impose GPL terms on the app |
| Flutter state | Riverpod; engine owns the project | A second project model in Dart would drift |
| Project storage | SQLite index plus a versioned project file, atomic writes | One large JSON is fragile for autosave |

The main unproven link is hardware frame -> wgpu -> Flutter texture without a CPU copy.
Phase 0 exists to settle it. Fallback: a native renderer per platform behind the same
render-graph interface, starting with Vulkan/GLES on Android.

### Proposed layout

```text
app/                Flutter application: features, design system, platform shells
engine/crates/      model, timeline, render, audio, media, export, ffi
engine/platform/    android, windows, apple, linux, web
engine/fuzz/        project and media parser fuzz targets
testdata/           small owned fixtures and golden frames
```

The React app stays in Git history and is removed only after the Phase 1 gate.

## 4. Features by release

**R1, editor core:** import, multi-track timeline, trim/split/reorder/ripple, snapping,
transforms, crop, canvas ratios, speed, volume and fades, music, voice-over, text,
stickers, transitions, filters, adjustments, undo, autosave, hardware MP4 export.

**R2, creator tools:** keyframes, speed curves, masks, blend modes, chroma key, text
animation, beat markers, reverse, freeze frame, stabilization, proxies, HEVC and 4K.

**R3, AI, on-device first:** auto captions, background removal, noise reduction,
silence removal, text to speech, auto reframe.

**R4, connected:** original template library, licensed music and assets, accounts,
sync, collaboration. This needs a backend, content licensing and moderation.

## 5. Phases and gates

Each phase ends with an installable build and an owner review.

| Phase | Deliver | Gate to continue |
| --- | --- | --- |
| 0. Feasibility | Throwaway app: two hardware-decoded 1080p layers, one blur and one text layer, shown in Flutter and exported with audio | Budgets in section 6 met on a real mid-range Android phone and a Windows PC |
| 1. Vertical slice | Import, one video track, trim, split, text, music, undo, autosave, export on Android and Windows | A new user edits and shares a 30 s clip unaided |
| 2. R1 complete | Multi-track, transitions, filters, audio tools, adaptive phone and desktop layouts; macOS/Linux builds | R1 scenario passes on the device matrix; preview matches export |
| 3. Beta | Crash and thermal work, accessibility, localization, store packaging, security review | Stability target met with beta testers |
| 4. R2 and iOS | Creator tools; VideoToolbox adapter and iOS build | Same R1 test suite passes on iOS |
| 5. R3 | On-device AI, one feature at a time | Quality, model licence, size and battery approved per model |
| 6. Web | WASM engine with an explicit supported subset | Chromium first; unsupported features stated in the UI |
| 7. R4 | Connected services | Separate business, legal and security approval |

If Phase 0 fails, we change the render path before writing product features.

## 6. Performance budgets

Targets, not measurements. Phase 0 will confirm or revise them.

| Metric | Mid-range Android | Desktop with integrated GPU |
| --- | --- | --- |
| Preview, 2 x 1080p30 layers plus text and one effect | 30 fps, under 1% drops | 60 fps UI, under 1% drops |
| Seek to visible frame, p95 | 150 ms | 80 ms |
| Audio/video offset | under 40 ms | under 40 ms |
| Export, same 1080p30 project | real time or faster | 2x real time or faster |
| Cold start to project list | 2 s | 2 s |
| Peak app memory while editing | 600 MB | 1.5 GB |

Methods: zero-copy frames, bounded decoder pool, frame cache sized by device tier,
proxies for 4K, preview resolution that adapts and says so, thermal back-off, and
export always at original quality. Tests run on physical devices, not only emulators.

## 7. Security and privacy

- Media, fonts, subtitles, LUTs and project files are untrusted: size, dimension, count
  and time limits; path-traversal checks; continuous fuzzing of our parsers.
- Third-party demuxing runs in a separate low-privilege process where the OS allows it.
- Editing works offline with no account. No upload without an explicit user action.
- Android uses the system photo picker and scoped storage. Microphone access is
  requested only when recording. Exports strip location metadata by default.
- Platform keystore for tokens, TLS for any service, no secrets in the app or repo.
- Pinned dependencies, licence and vulnerability checks, SBOM, signed builds and updates.
- Downloaded effects are data interpreted by our engine, never executable code.
- Crash reports are opt-in and exclude media, file names and project text.
- A MASVS-based review is part of the Phase 3 gate.

## 8. Testing

Unit and property tests for timeline commands; golden frames for every effect on each GPU
backend; decoded comparison of preview and export; audio sync tests; kill-during-save
recovery; corrupt-file corpus; long sessions checking memory and heat. Minimum hardware:
one low-end, one mid-range and one flagship Android phone from different chip vendors,
plus Windows machines with Intel, AMD and NVIDIA graphics.

## 9. Main risks

| Risk | Response |
| --- | --- |
| Zero-copy path fails on some Android GPUs | Phase 0 on real devices; native renderer fallback; device deny-list |
| Hardware codecs behave differently by vendor | Runtime probing, tested fallbacks, clear errors |
| Scope: CapCut reflects years of work by a large team | Strict releases; R1 before AI or templates |
| Codec patents and content licences | Prefer OS encoders; legal review before commercial launch |
| Web cannot match native | Web is a declared subset and ships late |

## 10. Open owner decisions

1. What failed for you in the current app: speed, missing features, interface, or bugs?
2. Personal, open-source or commercial product? Budget for assets, devices and legal?
3. Must-have features for the first release, if they differ from R1?
4. First desktop OS? *Default: Windows.*
5. Lowest Android version and an example phone? *Default: Android 10, 6 GB RAM.*
6. Offline without accounts at launch? *Default: yes.*
7. AI on-device only, or are cloud services and running costs acceptable? *Default: on-device.*
8. Who builds and tests, and which physical devices are available?
9. Same repository or a new one? *Default: this repository, React app retired after Phase 1.*
10. Product name and visual direction? *Default: keep ClipCraft, dark, own design system.*

On approval, `AGENTS.md` must be rewritten: its current milestones, boundaries and gates
describe the React application.

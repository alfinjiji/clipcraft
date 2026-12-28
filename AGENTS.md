# Working on ClipCraft

An original video editor. Do not copy code, assets or screens from CapCut or any other app.
Scope and status: `docs/flutter/PLAN.md`.

## Layout

- `engine/`: Rust. `model` and `edit` are pure and hold all editing rules. `media`, `render`,
  `player`, `record` and `export` own native resources. `sound` prepares cleaned and stretched
  sound ahead of playback, `hard` decodes with the graphics chip, `strain` heeds heat and memory, `voice` changes voices and lowers music, `study` finds people and
  measures camera motion, `flow` works out moments between frames, `scopes` measures colours for charts, `follow` follows objects, `face` finds, reshapes and makes up faces, `body` finds and reshapes bodies, `erase` takes things out of pictures, `plane` leans pictures, `tone` improves colours, `stickers` draws moving stickers,
  `split` parts voices from music, `screen` records the screen, `align` lines up cameras by their sound, `find` finds pauses, new shots and loudness,
  `draft` makes first cuts, `music` composes tunes, `lut` keeps colour looks from files, `speech` writes captions, `translate` translates them, `proxy`
  makes light copies for the preview, `reader` reads media in processes of their own on Linux, Android and Macs. `api` and `ffi` are the only boundary.
- `app/`: Flutter. `session.dart` mirrors the engine's state; every change goes through
  `Session.edit`. The interface never decides editing rules.
- `app/lib/words.dart`: the menus' texts in Hindi and Malayalam; `keys.dart`: keyboard shortcuts.
- `app/lib/platform.dart`: everything that differs between phone and desktop.
- `app/linux/runner/preview.cc`, `app/android/app/src/main/cpp/preview.cpp`,
  `app/windows/runner/preview.cpp`, `app/macos/Runner/MainFlutterWindow.swift`: show engine
  frames as a Flutter texture. `screen.cc` (Wayland) and `ScreenRecorder.kt` record the screen.
- `app/lib/gallery.dart`: the phone's videos and photos to choose several from (`Pictures.kt` reads them); `guide.dart`: the guide and the hints for beginners.
- `app/lib/stickers.dart`: draws the app's own stickers; `maker.dart`: making them; `sticker_search.dart`: finding them and those of GIPHY.
- `app/lib/keep.dart`: saving all projects, the problem report, coming back; `Folders.kt`, `Updates.kt`, `Problems.kt` do that on Android. `Receive.kt` takes what other apps share.
- `app/lib/update.dart`: the update button; `online.dart`: searching music, GIFs and stickers, and links to songs. Never take sound from YouTube. Nothing else goes online.
- `app/lib/search.dart`: the panels for that, and the sheet of gallery apps (`Galleries.kt`).
- `engine/android.sh`, `windows.sh` (on Linux), `macos.sh` (on a Mac): build FFmpeg, as
  `ffmpeg.sh` says, and the engine. `.github/workflows/desktop.yml` tests and packs the last two.
- `engine/models/`: the models; `fetch.sh` downloads those that are not in git.
  `language.py` and `translate.py` make the files users add; `languages.yml` publishes them once. The app takes
  only files whose hash is in `speech.rs`.
- `packaging/`, `.github/workflows/release.yml`: every merge to `main` is released. Start commit
  subjects with `feat:` or `fix:`; they set the version and are the release notes.

## Rules

- An edit maps one valid project to another; invalid edits change nothing.
- Preview and export use the same renderer. Never add an effect to only one.
  In HDR exports colours go above 1: split that off with `beyond` before changing colours.
- Nothing slow on the interface thread, and nothing that waits in the audio callback.
- Treat media, captions and project files as hostile. Keep the limits.
- Kotlin called by name from C++ needs `@Keep`; release builds strip it otherwise.
- Open media only through `VideoDecoder`, `probe` and `cache_audio`. What `clipcraft-reader` answers is as
  untrusted as the file; what it may do is in `reader::cage`, and grows only for a reason.
- No network access but `update.dart` and `online.dart`, and only when the person asks for it. Only to the sites listed there. No control in the interface before it works.
- A new filter, effect, transition or shape goes in the list in `model.rs`, then the shader or
  raster code, then regenerate its picture with the `looks` example. Same for a new template.
- Exports never use light copies. After changing dependencies run `engine/licences.py`.

- New or changed texts of the interface go in `words.dart`, too; its test finds stale ones.
- Whatever a graphics driver may refuse needs a way that always works.

## Checks

```sh
engine/models/fetch.sh                  # once
cd engine && cargo test                 # needs ffmpeg tools, espeak-ng and a Vulkan device
cd engine && CC_SOUND=1 cargo test voice     # recording; needs a speaker and a microphone hearing something
cd engine && cargo build --release --lib --bins
cd engine && cargo run --example corrupt -- 60 tests/media/ramp.mp4 tests/media/tone.mp3   # after parser changes
cd engine && cargo run --example soak -- 300 tests/media/*.*   # after changes to threads or memory
cd app && flutter analyze && flutter test   # uses the release engine
cd app && flutter build linux --release
engine/android.sh arm64-v8a && cd app && flutter build apk --release --target-platform android-arm64
```

# Working on ClipCraft

An original video editor. Do not copy code, assets or screens from CapCut or any other app.
Scope and status: `docs/flutter/PLAN.md`.

## Layout

- `engine/`: Rust. `model` and `edit` are pure and hold all editing rules. `media`, `render`,
  `player` and `export` own native resources. `api` and `ffi` are the only boundary.
- `app/`: Flutter. `session.dart` mirrors the engine's state; every change goes through
  `Session.edit`. The interface never decides editing rules.
- `app/linux/runner/preview.cc`: shows engine frames as a Flutter texture.

## Rules

- An edit maps one valid project to another; invalid edits change nothing.
- Preview and export use the same renderer. Never add an effect to only one.
- Nothing slow on the interface thread, and nothing that waits in the audio callback.
- Treat media, captions and project files as hostile. Keep the limits.
- No network access. No control in the interface before it works.
- A new filter, effect, transition or shape goes in the list in `model.rs`, then the shader or
  raster code, then regenerate its picture with the `looks` example.

## Checks

```sh
cd engine && cargo test                 # needs ffmpeg tools and a Vulkan device
cd engine && cargo build --release --lib
cd app && flutter analyze && flutter test   # uses the release engine
cd app && flutter build linux --release
```

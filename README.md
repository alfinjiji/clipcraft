# ClipCraft

A private, offline video editor for Linux, with Android next. Flutter interface, Rust engine.

## Build on Ubuntu or Debian

Install Flutter 3.50 and Rust 1.97 or newer, then:

```sh
sudo apt install clang cmake ninja-build pkg-config libgtk-3-dev libasound2-dev \
  libavcodec-dev libavformat-dev libavutil-dev libavfilter-dev libavdevice-dev \
  libswscale-dev libswresample-dev ffmpeg mesa-vulkan-drivers
cd app
flutter build linux --release
./build/linux/x64/release/bundle/clipcraft
```

You can also pass files: `clipcraft one.mp4 two.mp4 song.mp3`.

## Shortcuts

Space plays. S splits. Delete removes. Arrows step a frame, with Shift ten. Ctrl+Z and
Ctrl+Shift+Z undo and redo. Ctrl+D duplicates. Ctrl+E exports. Ctrl+wheel zooms the timeline.

Projects are in `~/.local/share/clipcraft`; previews and waveforms, which can be deleted, are
in `~/.cache/clipcraft`.

Fonts: Inter and Space Grotesk (SIL OFL), Roboto (see `engine/assets`).

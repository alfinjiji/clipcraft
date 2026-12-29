# ClipCraft

A private video editor for Android, Linux, Windows and Mac. No account, no uploads, no watermark:
everything, including the speech and people recognition, runs on your own device. The app goes online
only when you search for music, GIFs or stickers, or press **Check for updates**. It sends the words you search for, never
your films or anything about you.
Flutter interface, Rust engine.

**[Download the latest version](https://github.com/alfinjiji/clipcraft/releases/latest)**, then
[install it on Android](#install-on-android), [Ubuntu](#install-on-ubuntu),
[Windows](#install-on-windows) or [a Mac](#install-on-a-mac).

![The editor on a desktop](docs/editor.png)

## What it does

- **Edit:** several tracks of video, photos, sound, text and stickers. Trim, split, snap,
  duplicate, freeze, reverse, speed curves, keyframes with a choice of easing or a curve you draw, undo, autosave.
  Slip a clip to show another part of its file at the same moment, or move the cut between two clips
  while the rest of the film stays.
  Select several clips to move, copy or delete them together, join them so that they stay
  together, and set markers. Copy only a
  clip's look, and replace a file while keeping its edits. Show two to four clips at once, as a
  split screen or small in the corners, and change which track is in front. Combine clips into one, to
  place, trim and animate them together, go inside to change them, and take them apart again.
- **Cut faster:** take the pauses out of speech, cut a clip by tapping its words, mark every “um”
  at once, split a film at every new shot, and end clips on the beat of the music.
- **Several cameras:** select videos of the same moment, and they are lined up by their sound. Then
  switch between them, also while playing.
- **Start fast:** let the app make a first cut: it picks the best moments of your videos and lays them on the beat of a tune.
  Or fill one of 14 templates with your own files, or make templates of your own.
- **Picture:** crop, masks to move and turn or to draw by hand, 14 blend modes, 16 filters, 37 effects, 34 transitions, slow
  motion with the moments between frames worked out, perspective to lean a picture or pin its corners to a screen or sign,
  entrance, exit and continuous movement, with motion blur if you like. Round corners, an outline and a shadow for pictures,
  cut-out people and stickers. Take out a green screen, or any colour you tap in the picture, with soft edges and without its green
  light on people. Let a video show only inside a text or shape. Adjust light and colour, by itself or like another clip if you wish, with curves, colour wheels, looks from
  `.cube` files, or one colour by itself; sharpen, smooth skin, and fill empty edges with the
  blurred picture. Charts show brightness, levels and hues while you do. HDR video looks right beside ordinary video.
- **Layers:** put a filter, effect, blur or colour change over the whole film or a part of the
  picture, such as a blur that stays on a face or a number plate.
- **Follow:** text, stickers and overlays can stay on a thing that moves in the video, grow and turn
  with it, and find it again after it was hidden.
- **Remove:** paint over a thing or a passer-by, still or moving, and it is taken out of the picture. Works best with a calm background.
- **People:** cut them out of the background, blur what is behind them, or keep them in view when a wide video becomes a
  tall one. Make faces slimmer, eyes bigger, noses smaller, or add a smile. Add lipstick, blush
  and eye shadow in any colour, and whiten teeth. Make bodies slimmer, taller or
  stronger. Shaky footage can be steadied.
- **Text:** 21 styles, fonts, letter and line spacing, two-colour fills, glow, text on an arc, single words in another colour, text that types itself, comes word by word
  or lights up each word, letters that rise, fall or gather, stickers that move, colour emoji, captions written from speech, SRT and VTT files,
  other words for some in all captions at once, captions translated into 44 languages, reading aloud with the device's own voices.
- **Music:** search for songs that are free to use and listen before adding them, or search the songs on your phone. The credits their
  makers ask for are collected, ready to copy. Also 8 tunes composed on the device to the length of your film.
- **Stickers:** over 80 that come with the app, or make your own: cut a person or thing out of a photo, write words, add a place, time,
  date, name or hashtag, or draw. Yours stay in the app for all projects. One search finds them as you type, together with moving stickers from GIPHY.
- **Free music:** look through moods, search, or paste the link of a song on Openverse, Jamendo, Freesound or Wikimedia Commons. For a
  link to YouTube, the app reads only the title and looks for free songs like it: it never takes sound from there. Or use only the sound of a video of yours.
- **For beginners:** a short guide at the first start, and hints in the editor until you have used what they are about.
- **Sound:** only the voices or only the music of a song or film, voice-over with your text moving past to read out, several takes to choose from, clearer speech with one tap, 13 voice changers, music that lowers itself under speech, clips made
  equally loud, a loudness meter that warns of distortion, 27 sound effects, noise removal, an equaliser, beat marks, fades, natural pitch at any speed, sound that
  moves between left and right, one track heard alone, listening before adding.
- **Share:** on Android, share videos, photos and sounds from any app into ClipCraft, or open a `.clipcraft` file with it. If the
  phone closes the app behind another one, it comes back to the same place.
- **Favourites:** keep songs, stickers and GIFs to find them again. Before an export the app says about how large the file gets.
- **Problem report:** Settings shows what went wrong lately. It stays on the device unless you pass it on.
- **Gallery:** on Android, choose each time which app to pick videos and photos from: the gallery, Google Photos, the phone's photo picker or files.
- **Record:** on Android, film with the phone's own camera straight into a project. Record the screen,
  with a microphone if you like, on Android, Linux and Windows.
- **Export:** MP4 in H.264 or HEVC, 720p to 4K, 24 to 60 frames a second, or in HDR (HLG, ten bits)
  on devices that can make it, which Windows cannot; the preview can show what is brighter than white. Also a GIF, only the
  sound (M4A, or WAV without loss), or one picture (PNG). Pictures, and on computers videos (ProRes 4444), can leave out the background. Everything or a part, with your own bit rate if you like,
  a cover you choose, or several projects one after the other.
- **Fast:** videos are decoded by the graphics chip or the phone's video hardware where that works, and otherwise
  without it. On a phone that gets hot or short of memory, the preview gets smaller; exports never do.
- **Safe:** on Linux, Android and Macs, each media file is opened by a small process of its own that can read this one file of yours,
  and can neither write, go online nor start programs. A broken file does not take the app down; on Linux, neither does
  a graphics driver that crashes while decoding. On Android and Macs the app itself reads a video once the device's video hardware plays it.
- **Your way:** menus in English, Hindi or Malayalam, and keyboard shortcuts you can change.
- **Keep:** copy a project to try something else. Save a project with all its files as one `.clipcraft` file, as a backup or to go on
  with it on another device, or save all projects into a folder at once and bring them back from there. Lines on the preview show what other apps cover.

Captions can be written from speech in Chinese, Dutch, English, French, German, Indonesian, Italian,
Japanese, Korean, Polish, Portuguese, Russian, Spanish and Turkish. Names and numbers need a check.

### Keys for music, GIFs and stickers

People who use the app are not asked for a GIPHY key; whoever publishes it adds one. Log in on
[developers.giphy.com](https://developers.giphy.com), choose **Create an API Key**, then **API**, and store the key as the secret
`GIPHY_KEY` of the repository (**Settings > Secrets and variables > Actions**). The next release contains it, and GIPHY appears among
the stickers. A new key allows about 100 searches an hour for all users together; apply to GIPHY for a production key before many
people use the app. `JAMENDO_KEY` does the same for songs. Whoever takes the app apart can read such keys, so use them for nothing else.
For a build of your own: `flutter build … --dart-define=GIPHY_KEY=…`.

Music works without a key, through Openverse, but only for about ten searches a day. With a free key you search Jamendo as often as
you like: sign up on [devportal.jamendo.com](https://devportal.jamendo.com), add an application, and paste its **Client ID** under
**Audio > Songs > Search more often**. It is for films you do not earn money with.

Film and chart songs are in neither, as only their record companies may give them out. Keys that you enter stay on your device.

### More languages, and translating captions

These need an extra file, added once:

| For | File | Size |
| --- | --- | --- |
| Arabic, Bulgarian, Catalan, Croatian, Czech, Danish, Finnish, Greek, Hungarian, Norwegian, Romanian, Slovak, Swedish, Ukrainian, Vietnamese | `clipcraft-captions-more.bin` | 190 MB |
| Hindi, Malayalam, Tamil, Telugu, Kannada, Gujarati | `clipcraft-captions-hi.bin`, `-ml`, `-ta`, `-te`, `-kn` or `-gu` | 190 MB each |
| Translating captions between 44 languages | `clipcraft-translation.bin` | 336 MB |

1. Download the file from [Language files](https://github.com/alfinjiji/clipcraft/releases/tag/languages-2).
2. In ClipCraft open **Captions** and choose the language under **Spoken language**, or go to
   **Translate**. Press **Add …** and pick the download. It can be deleted afterwards.

Expect to correct what is written: in small trials between 2 and 17 of 100 letters were wrong, depending
on the language. Translations are first drafts. The app accepts only these exact files.

## Install on Android

For Android 10 or newer on a 64-bit phone.

1. On the phone, open the [latest release](https://github.com/alfinjiji/clipcraft/releases/latest)
   and download `clipcraft_<version>.apk`.
2. Open the file. The first time, Android asks to allow your browser or file app to install
   apps: allow it, then go back and tap **Install**.
3. If Play Protect says it does not know the developer, choose **More details**, then
   **Install anyway**. The app is not in the Play Store.

From a computer with USB debugging on: `adb install --user 0 -r clipcraft_<version>.apk`.
Without `--user 0` it is installed for every user of the phone, and removing it later leaves the others' copies.

**"App not installed" or "Something went wrong":** an older ClipCraft is on the phone that was
signed with another key, so Android refuses to replace it.

1. In the old app, save what you want to keep: from version 1.12 on the start page with **Save or
   bring back projects**; before that, open each project and save it as one file.
2. Uninstall ClipCraft. If it is still refused, another user of the phone, a private space, a secure folder
   or a cloned app has a copy, too: uninstall it there. From a computer, `adb uninstall dev.clipcraft.clipcraft`
   removes it for all of them, **with their projects**.
3. Open the new file again, then bring the projects back.

If no ClipCraft is installed, the phone may have a 32-bit Android, or too little free space: 600 MB
are enough.

**Update:** in the app, open **Settings** (the gear on the start screen) and choose **Check for
updates**, or install the newer file over the old one; projects stay. This works from version 1.12 on.
Each version up to 1.11 was signed with a key of its own, which no longer exists, so Android refuses to
replace it: uninstall it one last time, **which deletes its projects**, so save them before as
described above.

**Remove:** uninstall it like any app. Its projects go with it; exported files stay on the phone.

## Install on Ubuntu

For Ubuntu 24.04 on a 64-bit PC (x86_64). The package uses that version's FFmpeg libraries, so
other releases of Ubuntu or Debian may refuse it; [build it](#build) there instead.

```sh
cd ~/Downloads
base=https://github.com/alfinjiji/clipcraft/releases/latest/download
curl -fLO "$base/SHA256SUMS"
deb=$(grep -o 'clipcraft_.*_amd64.deb' SHA256SUMS)
curl -fLO "$base/$deb"
sha256sum --check --ignore-missing SHA256SUMS
sudo apt install "./$deb"
```

Start **ClipCraft** from the app grid, or type `clipcraft`. You can also pass files:
`clipcraft one.mp4 two.mp4 song.mp3`.

**Update:** in the app, open **Settings** (the gear on the start screen) and choose **Check for updates**, or run the same commands again;
projects stay.

**Remove:** `sudo apt remove clipcraft`. Projects stay in `~/.local/share/clipcraft` until you
delete that folder.

## Install on Windows

For 64-bit Windows 10 (1809 or newer) and 11.

1. Download `clipcraft_<version>_windows_setup.exe` from the
   [latest release](https://github.com/alfinjiji/clipcraft/releases/latest) and open it.
2. Windows does not know the publisher and shows a warning: choose **More info**, then **Run anyway**.
   No administrator is needed.

**Update:** in the app, open **Settings** (the gear on the start screen) and choose **Check for updates**, or run the newer installer;
projects stay. **Remove:** in Settings → Apps. Projects stay in
`%LOCALAPPDATA%\ClipCraft` until you delete that folder.

## Install on a Mac

For Macs with an Apple chip and macOS 12 or newer.

1. Download `clipcraft_<version>_macos_arm64.dmg` from the
   [latest release](https://github.com/alfinjiji/clipcraft/releases/latest), open it and drag
   **ClipCraft** to **Applications**.
2. Open ClipCraft once. macOS refuses, because the app is not registered with Apple. Go to
   **System Settings → Privacy & Security**, scroll down and choose **Open Anyway**. (Before macOS 15:
   right-click the app and choose **Open**.)

**Update:** in the app, open **Settings** (the gear on the start screen) and choose **Check for updates**, or replace the app with the
newer one; projects stay. **Remove:** delete the app. Projects
stay in `~/Library/Application Support/ClipCraft` until you delete that folder.

The Windows and Mac versions are new and have so far run only on test machines.

## Shortcuts on the desktop

On a Mac, use Cmd in place of Ctrl. These are the keys at first; change them under
**Settings → Keyboard shortcuts**.

Space plays. S splits. Delete removes. Arrows step a frame, with Shift ten. Ctrl+Z and
Ctrl+Shift+Z undo and redo. Ctrl+D duplicates. Ctrl+C and Ctrl+V copy and paste a clip;
Ctrl+Shift+V pastes only its look. Ctrl+A selects everything; Ctrl or Shift with a click adds
one clip. Ctrl+G joins the selected clips, with Shift it parts them. M sets or removes a marker, and the up and down arrows jump between markers. In a clip with several cameras, 1 to 9 switch between them. Ctrl+E exports. Ctrl+wheel zooms the timeline.

On Linux projects are in `~/.local/share/clipcraft`; previews and waveforms, which can be deleted,
are in `~/.cache/clipcraft`.

## Build

### On Ubuntu or Debian

Install Flutter 3.50 and Rust 1.97 or newer. `engine/models/fetch.sh` downloads three models
(109 MB); without them everything builds except automatic captions, parting voices from music and removing things. Then:

```sh
sudo apt install clang cmake ninja-build pkg-config libgtk-3-dev libasound2-dev \
  libavcodec-dev libavformat-dev libavutil-dev libavfilter-dev libavdevice-dev \
  libswscale-dev libswresample-dev libpipewire-0.3-dev ffmpeg mesa-vulkan-drivers \
  fonts-noto-color-emoji espeak-ng
engine/models/fetch.sh
cd app
flutter build linux --release
./build/linux/x64/release/bundle/clipcraft
```

You can also pass files: `clipcraft one.mp4 two.mp4 song.mp3`.

### For Android

With `ANDROID_HOME` set and NDK 28.2, cmake and ninja installed:

```sh
rustup target add aarch64-linux-android
engine/android.sh arm64-v8a
cd app && flutter build apk --release --target-platform android-arm64
```

### For Windows

The engine is built on Ubuntu 24.04, the app on Windows with Visual Studio's C++ tools:

```sh
sudo apt install g++-mingw-w64-x86-64-posix libz-mingw-w64-dev nasm clang cmake ninja-build
rustup target add x86_64-pc-windows-gnu
engine/windows.sh   # then copy app/windows/engine to the same place on Windows
```

```sh
cd app && flutter build windows --release
```

### For a Mac

```sh
engine/macos.sh
cd app && flutter build macos --release && cd ..
engine/macos.sh app/build/macos/Build/Products/Release/ClipCraft.app   # puts the engine inside
```

## Releases

Every merge to `main` becomes a version by itself. When CI has passed on `main`,
`.github/workflows/release.yml` builds the APK, the `.deb`, the Windows installer and the Mac
disk image (without running the tests again), starts the desktop apps once, then makes the tag `v<version>` and a release with all
files and `SHA256SUMS`.

The version follows the commit messages since the last tag: `feat: …` raises the middle number,
`feat!: …` the first, anything else the last. `packaging/next-version.sh` shows the next one.
**Actions → Release → Run workflow** builds the files, and releases them only with **publish** ticked.
When GitHub has no computer for a job of CI or Release, `.github/workflows/retry.yml` runs it again once.

### Signing

Android only updates an app signed with the same key as before. The key of ClipCraft exists since
version 1.12, as repository secrets. A release stops without it, and `packaging/check-apk.sh` stops it if the APK is
signed with any other. Builds of CI and of your own computer have other keys: they and the released app do not install over each other.

A copy of ClipCraft with releases of its own needs its own key. Run this once on your own computer,
and put the key's fingerprint into `packaging/check-apk.sh`:

```sh
packaging/make-key.sh
```

It creates `~/clipcraft-key.jks` with its password beside it. With the GitHub CLI signed in it stores
both as repository secrets; otherwise it says which two files to paste on which page. The secrets are `CLIPCRAFT_KEYSTORE_BASE64` and `CLIPCRAFT_KEYSTORE_PASSWORD`. **Keep a copy of both files
somewhere safe**, never in the repository: without them no later version can update the app.

## Parts made by others

FFmpeg (LGPL 2.1; the Android, Windows and Mac apps contain version 6.1.7 unchanged, built as
`engine/ffmpeg.sh` says), the
MediaPipe selfie segmenter, face detector, face landmarks and pose landmarks (Apache 2.0), Deezer's Spleeter (MIT), Picsart's MI-GAN (MIT), OpenAI's Whisper through whisper.cpp (MIT), the fonts
Inter, Space Grotesk (SIL OFL) and Roboto, and Rust and Flutter packages. The app lists every
licence under **Settings → Licences**. The Ubuntu package uses the system's own FFmpeg.

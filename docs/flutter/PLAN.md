# ClipCraft fresh start: Flutter implementation plan

Status: **approved and under way.** Personal use, no accounts; online only to search music, GIFs and stickers and for updates. Order of targets:
Linux desktop, Android 10 with 6 GB RAM, other desktops, iOS, web.
Design: https://claude.ai/artifact/Bm2yJtGtpvJjsNF1zeuDiP (private to the owner).

## 1. What we are building

A fast multi-track short-form video editor with the capabilities creators expect from
the category CapCut belongs to. It is an **original product**: its own name, visual
design, icons, layout details, effects, templates, fonts and music.

We do not decompile the CapCut APK or copy its code, shaders, models, assets or screens.
That material belongs to someone else, and shipping it risks store removal and legal
claims. It would also help little: the hard parts are device-specific media plumbing
that we need to own. References we do use: owner-described workflows, public help pages,
platform documentation, and general editing conventions (timeline, trim handles, layers).

## 2. Where it stands

| Area | Works today | Not built yet |
| --- | --- | --- |
| Timeline | Multi-track, trim, slip, moving a cut between two clips, split screens, the order of tracks, split, move, snap, selecting several clips to move, copy, delete or join, markers, layers that change what is beneath them, duplicate, copy and paste of clips and looks, replacing files, cutting out pauses, cutting by words, splitting at new shots, combining clips into one, several cameras lined up by their sound, cutting to the beat, freeze, reverse, speed curves, undo, autosave, 14 templates, a first cut made by itself, light copies of videos above 1080p, changing the clips inside combined ones | |
| Picture | Scale, move, rotate, crop, flip, 14 blend modes, round corners, outline, shadow, motion blur, perspective, removing things that stand still or move, colours improved by themselves or matched to another clip, 5 masks and drawn ones that move and turn, key colour picked from the picture with a soft edge and spill taken off, videos inside texts and shapes, people cut-out or a blur behind them, person in view, following objects that turn, change size or are hidden for a while, reshaping faces and bodies, make-up, steadying, 16 filters, 11 adjustments with sharpening and skin smoothing, looks from `.cube` files, tone curves, a mixer for 6 colours, wheels for shadows, middle and highlights, blur, blurred picture behind, 37 effects, 34 transitions, 12 entrance and exit animations, 9 continuous ones, keyframes with 5 easings or a drawn curve for place, mask, light, colour and strength, smooth slow motion, guides, colour charts, HDR input and a preview of its bright light | |
| Text | 21 styles, fonts, letter and line spacing, two-colour fills, single words in another colour, finding and replacing in captions, glow, arcs, outline, shadow, backing, typewriter, word by word, highlighted words, letters that rise, drop, appear or gather, SRT and VTT import, SRT export, 12 shape stickers, 16 that move, over 80 stickers of the app, stickers from photos, words, tags and drawings, one search over them and GIPHY, repeating GIFs, emoji, captions from speech in 14 languages, in 21 more and translated between 44 with files the user adds, reading aloud | |
| Sound | Tracks, one heard alone, volume and left-right keyframes, fades, detach, waveforms, voice-over with a text to read out, beat markers, noise removal, a three-part equaliser, 13 voice changers, clearer speech, several takes, a loudness meter, lowering under other sound, equal loudness, natural pitch, 27 sound effects, 8 composed tunes of any length, searching free songs online and the songs on a phone, with credits, listening before adding, taking voices and music apart | |
| Output | MP4 in H.264 or HEVC with AAC, 720p to 4K, 24 to 60 fps; HDR (HEVC, 10 bits, HLG) where the encoder allows; GIF, M4A and WAV sound, PNG picture; on computers also MOV with ProRes 4444 and no background; everything or a part, own bit rate, a chosen cover, several projects in a row | |
| Projects | Choosing from any gallery app of the phone, filming with the phone's camera app, recording the screen on Android, Linux and Windows, atomic saves with a backup, one file that holds a project and its media, saving all projects into a folder and back, taking what other Android apps share, coming back to the same place, a report of problems, reopen, relink, copying a project, recently deleted for 30 days, settings and storage, menus in three languages, changeable keys, updating from inside the app, except on an Android signed with another key | Recording the screen on a Mac |
| Platforms | Linux; Android 10 and newer, run so far only in an emulator; Windows 10 and newer and Macs with Apple chips, run so far only on test machines | iOS: needs a paid Apple developer account to install. Web: needs another engine, as browsers cannot run this one |

The design shows some of the unbuilt items. The app must not show a control before it works.

**Not measured:** real graphics cards, phones, and audio output. The build machine has only
a software renderer and no sound card, so section 5 is still a list of targets.

## 3. Architecture

Flutter draws the interface. Video frames never pass through Dart.

```text
app/     Flutter: home, editor, timeline, panels, export
           | JSON commands and state (C interface)     ^ texture
engine/  Rust: model, edits and undo, media (FFmpeg), GPU compositor (wgpu),
         audio mixer, player, exporter, project files
```

| Decision | Reason |
| --- | --- |
| Rust engine | It parses untrusted media settings and project files; memory safety matters |
| On Linux, media files are read by processes that may do nothing else, one for each | A file made to break FFmpeg gets nothing, and a crash costs one clip instead of the app |
| One wgpu renderer for preview and export | What you see is what you export |
| FFmpeg on every native platform, using its wrappers for hardware codecs | One code path to test. Replaces the earlier idea of an adapter per platform |
| Engine owns the project; Dart holds a snapshot | Two models would drift |
| Time in integer flicks, snapped to frames | No rounding drift at any frame rate |
| One JSON file per project, written atomically with a backup | Simple to inspect and recover |
| On Android with Vulkan the preview goes from graphics memory straight to the screen; elsewhere it is copied through memory | Copying works on every driver, so it is also the fallback |
| The graphics chip decodes videos only after it gave the same pictures as the processor in full size, and is dropped if it ever crashes | Such drivers differ by vendor and cannot all be tested |

The Ubuntu package links to the system's FFmpeg, a GPL build that includes x264, and does not
contain it. The Android, Windows and Mac apps contain an LGPL build without it.

## 4. Order of work

1. **Linux, first slice:** done, see section 2.
2. **Android:** build, preview, file chooser and gallery done. Decoding with the phone's
   hardware and a preview straight to the screen are built. Next: tests on the owner's phone.
3. **Measure** on real hardware and fix what misses section 5: GPU-side colour conversion,
   decoded pictures that never leave the graphics memory, shared textures on the desktop.
4. **Creator tools:** done, see section 2.
5. **On-device AI:** done with small models: people and faces (MediaPipe) and speech (Whisper base). Later also bodies, parting voices from
   music (Spleeter) and, with a file the user adds, translating (SMaLL-100).
6. **Windows and macOS:** built and tested by CI. iOS and web are open, see section 2.

## 5. Performance budgets

Targets, not measurements. Measurements on real devices will confirm or revise them.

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

## 6. Security and privacy

In place:
- No accounts, analytics or uploads. The app goes online in two places, and only when asked to:
  - The desktop app's update button: HTTPS to GitHub alone, nothing about the user is sent, and a download is installed
    only if its size and SHA-256 match what the release states.
  - Searching music, GIFs and stickers (`online.dart`): HTTPS to Openverse, Jamendo, Wikimedia Commons and GIPHY and the places their files are kept,
    checked again at every redirect. Only the words searched for, pasted links to those sites and the key are sent. While the sticker search is open, GIPHY is asked whenever typing pauses.
    YouTube is asked for the title of a pasted link, at one address, and nothing is ever downloaded from it. Answers are
    untrusted and their sizes limited; what is downloaded is read like any other media file.
- The Android app hands a new version to the system only after its bytes and its signer were checked; the system asks
  the person. The answer goes to a receiver that other apps cannot reach.
- Other apps can share files with the Android app only as `content`, never as a path. Each is copied and then read like any
  other file. Project files are known by their first bytes, not their name.
- Problems are noted in a file on the device. Nothing sends it; the person reads it and passes it on.
- The Android app may read the songs on the phone only once the person looks for them there. Videos and photos
  are read only if the person allows it, to show them in the app's own picker; allowing some of them is enough. Without that, other galleries
  hand over what was chosen. Only what is chosen is copied.
- FFmpeg may open local files only, and playlist formats that point at other files are refused.
- Picture sizes, sound length, project size, clip counts and all numbers have limits.
- Project ids and export names cannot leave their folders, nor can anything in a project file from
  someone else: names inside it are never used as paths.
- A damaged project falls back to its backup; a failed or cancelled export leaves no file.
- Source metadata, including location, is not copied to exports.
- Filming is done by the phone's own camera app, which writes into one gallery entry the app made
  for it; ClipCraft itself never gets access to the camera.
- The screen is recorded only after the system has asked, on Android and Wayland, and always with a visible sign.
- The Android app asks for the microphone only when sound is first recorded, and for the screen every
  time. It is left out of cloud backups.
- Effects flash at most twice a second.
- The models are fixed files checked by hash, built into the engine; none is downloaded by the app.
  Files for more languages and for translating are added by hand and refused unless their hash is known.
- Damaged media and project files are run through the parsers with the `corrupt` example. Thousands of random edits
  run in the tests, and the `soak` example uses the whole engine at random while watching memory.
- On Linux each media file is read by a small process of its own. It may read that one file and system
  libraries, and can neither write, reach a network, start programs nor signal others (Landlock and seccomp).
  Its answers are checked, a file that makes it stop again and again is reported, and if the driver of a graphics chip
  takes it down, software goes on at the same place. The app itself never loads such a driver to decode.

- On Android and Macs there is such a process, too. It gets the file already open and can then open nothing
  at all (seccomp on Android, a sandbox profile on Macs). It cannot use the video hardware, which is reached
  through services of the system: once a video plays on that, the app itself reads the file.

To do: the same on Windows, where files are still read inside the app, and on Android and Macs reading apart
while the video hardware decodes.

## 7. Testing

See `AGENTS.md` for the commands. The engine tests check frame-exact decoding, colour
through decode, render and export, that every look draws, edits and undo, saving and
recovery, hostile input, and a full import-to-reopen journey. The app tests drive the real
interface and engine at desktop, laptop and phone sizes.

## 8. Main risks

| Risk | Response |
| --- | --- |
| Memory-copied preview is too slow on the phone | The preview size adapts, also to heat and little memory; with Vulkan nothing is copied |
| Hardware codecs behave differently by vendor | Each is opened before use, with software fallbacks |
| Scope: CapCut reflects years of work by a large team | The order in section 4 |

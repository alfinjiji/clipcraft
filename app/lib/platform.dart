import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:path/path.dart' as p;

/// What differs between a phone and a desktop: folders, choosing files, saving results.
const _runner = MethodChannel('clipcraft/preview');

Future<T?> _ask<T>(String method, [Object? arguments]) async {
  try {
    return await _runner.invokeMethod<T>(method, arguments);
  } on MissingPluginException {
    return null;
  } on PlatformException catch (e) {
    throw FileSystemException(e.message ?? 'The system refused');
  }
}

/// How much of the chosen files a phone has copied into the app, 0 to 100, or null.
final copying = ValueNotifier<int?>(null);

/// Ends that; nothing is imported then.
void stopCopying() => unawaited(_ask<void>('stop_copying'));

/// Asks other apps of a phone to be quiet while a film plays.
Future<void> showPlaying(bool on) async {
  if (Platform.isAndroid) await _ask<void>('playing', on);
}

/// Called when a film should stop playing: for a call, or because headphones were pulled out.
void Function() onQuiet = () {};

/// Called when another app shares something, or opens a project file with this one.
void Function() onArrived = () {};

/// Called when the system did not install a new version, with what it said about that.
void Function(String?) onNotInstalled = (_) {};

/// Hears from the phone when it gets hot, from 0 to 2, or wants memory back.
void onStrain(void Function({int? heat, bool memory}) then) {
  if (!Platform.isAndroid) return;
  _runner.setMethodCallHandler((call) async {
    switch (call.method) {
      case 'heat':
        then(heat: call.arguments as int, memory: false);
      case 'memory':
        then(heat: null, memory: true);
      case 'quiet':
        onQuiet();
      case 'arrived':
        onArrived();
      case 'not_installed':
        onNotInstalled(call.arguments as String?);
      case 'copying':
        copying.value = call.arguments as int;
    }
  });
}

/// The texture the engine draws into.
Future<int?> attachTexture() => _ask<int>('attach');

/// Folders for projects and for previews that can be made again.
Future<(String, String)> folders() async {
  if (Platform.isAndroid) {
    final dirs = await _runner.invokeListMethod<String>('paths');
    return (dirs![0], dirs[1]);
  }
  final env = Platform.environment;
  if (Platform.isWindows) {
    // One stays on this computer with the other: projects name files on it.
    final local = p.join(env['LOCALAPPDATA']!, 'ClipCraft');
    return (p.join(local, 'data'), p.join(local, 'cache'));
  }
  final home = env['HOME'] ?? Directory.systemTemp.path;
  if (Platform.isMacOS) {
    final library = p.join(home, 'Library');
    return (
      p.join(library, 'Application Support', 'ClipCraft'),
      p.join(library, 'Caches', 'ClipCraft'),
    );
  }
  return (
    p.join(
      env['XDG_DATA_HOME'] ?? p.join(home, '.local', 'share'),
      'clipcraft',
    ),
    p.join(env['XDG_CACHE_HOME'] ?? p.join(home, '.cache'), 'clipcraft'),
  );
}

/// Exports pass through the app's own storage on phones. Removes what an app that was
/// closed halfway left behind, and a new version that was installed; call before anything can be exported.
Future<void> clearUnfinished() async {
  if (!Platform.isAndroid) return;
  final update = Directory(p.join((await folders()).$2, 'update'));
  if (await update.exists()) await update.delete(recursive: true);
  final dir = Directory(await videosFolder());
  await for (final f in dir.list()) {
    await f.delete(recursive: true);
  }
}

/// Stops the phone's screen from sleeping during playback and export.
Future<void> keepAwake(bool on) async {
  if (Platform.isAndroid) await _ask<void>('awake', on);
}

/// Keeps an export going on a phone while another app is in front, and says there how far it
/// is, 0 to 100. Null once it is over.
Future<void> showExporting(String title, int? percent) async {
  if (Platform.isAndroid) await _ask<void>('exporting', [title, percent]);
}

/// Whether fingers do the work of a mouse, and need more room.
final touch = Platform.isAndroid;

/// Hides the bars of a phone's system, which a swipe brings back.
Future<void> hideBars(bool on) async {
  if (!touch) return;
  await SystemChrome.setEnabledSystemUIMode(
    on ? SystemUiMode.immersiveSticky : SystemUiMode.edgeToEdge,
  );
}

/// Turns a phone's screen on its side, or lets it follow the phone again.
Future<void> turnScreen(bool wide) async {
  if (!touch) return;
  await SystemChrome.setPreferredOrientations([
    if (wide) ...[
      DeviceOrientation.landscapeLeft,
      DeviceOrientation.landscapeRight,
    ],
  ]);
}

/// Asks for the microphone the first time it is needed.
Future<bool> allowMicrophone() async =>
    !Platform.isAndroid || (await _ask<bool>('microphone') ?? false);

/// Opens the phone's camera. Answers with the video, or null if none was made.
Future<List<String>> film() => _copied('film');

/// Copies of what another app shared with this one, or nothing.
Future<List<String>> takeArrived() async =>
    Platform.isAndroid ? await _copied('take_arrived') : const [];

/// Whether the phone had closed the app behind another one, and it is opened again now.
Future<bool> isReturning() async =>
    Platform.isAndroid && (await _ask<bool>('returning') ?? false);

/// A folder the person chooses, or null.
Future<String?> pickFolder() async =>
    Platform.isAndroid ? await _ask<String>('folder') : getDirectoryPath();

/// Makes a folder in one that was chosen.
Future<String> newFolder(String inside, String name) async {
  if (Platform.isAndroid) {
    return (await _ask<String>('new_folder', [inside, name]))!;
  }
  return (await Directory(p.join(inside, name)).create()).path;
}

/// Moves a file into such a folder.
Future<void> putInto(String folder, String file) async {
  if (Platform.isAndroid) return _ask<void>('put', [folder, file]);
  if (p.dirname(file) != folder) {
    await File(file).copy(p.join(folder, p.basename(file)));
  }
}

/// The project files in a chosen folder, or in the newest save inside it: where and name.
Future<List<(String, String)>> savedIn(String folder) async {
  if (Platform.isAndroid) {
    return [
      for (final x in await _ask<List<Object?>>('saved', folder) ?? const [])
        if (x case [final String at, final String name]) (at, name),
    ];
  }
  List<(String, String)> files(String at) => [
    for (final f in Directory(at).listSync().whereType<File>())
      if (f.path.endsWith('.clipcraft'))
        (f.path, p.basenameWithoutExtension(f.path)),
  ]..sort((a, b) => a.$2.compareTo(b.$2));
  final here = files(folder);
  if (here.isNotEmpty) return here;
  final saves = [
    for (final d in Directory(folder).listSync().whereType<Directory>())
      if (p.basename(d.path).startsWith('ClipCraft ')) d.path,
  ]..sort();
  for (final d in saves.reversed.take(20)) {
    if (files(d) case final some when some.isNotEmpty) return some;
  }
  return const [];
}

/// A saved project file as one that can be read. A phone copies it into the app.
Future<String?> takeSaved(String at) async =>
    Platform.isAndroid ? (await _copied('take_saved', at)).firstOrNull : at;

/// Whether the phone lets this app install new versions.
Future<bool> mayInstall() async => await _ask<bool>('may_install') ?? true;

/// Hands a new version to the phone. Answers `started`, or `other_key` if it cannot replace
/// this one and lies in the downloads instead.
Future<String> installApp(String path) async =>
    await _ask<String>('install', path) ?? 'started';

/// Opens the phone's setting for that.
Future<void> allowInstalling() => _ask<void>('allow_installing');

/// The device, and how the app ended lately, as far as the system tells.
Future<String> endings() async => Platform.isAndroid
    ? await _ask<String>('problems') ?? ''
    : '${Platform.operatingSystem} ${Platform.operatingSystemVersion}\n';

/// Offers the apps that can send a text.
Future<void> shareText(String text) => _ask<void>('share_text', text);

/// Files the phone copied into the app.
Future<List<String>> _copied(String how, [Object? arguments]) async {
  try {
    return (await _ask<List<Object?>>(how, arguments))?.cast<String>() ?? [];
  } finally {
    copying.value = null;
  }
}

/// Who records the screen: the engine by itself, the desktop by giving it pictures, or the phone.
enum ScreenBy { engine, desktop, phone }

/// How the screen can be recorded here, or null if it cannot. [own]: the engine can see it.
Future<ScreenBy?> screenRecorder(bool own) async {
  if (Platform.isAndroid) return ScreenBy.phone;
  if (own) return ScreenBy.engine;
  if (Platform.isLinux && await _ask<bool>('screen_there') == true) {
    return ScreenBy.desktop;
  }
  return null;
}

/// Asks what may be recorded, and begins. False if the person said no.
Future<bool> startScreen({required bool sound}) async =>
    await _ask<bool>('screen_start', sound) ?? false;

/// Whether the phone still records its screen.
Future<bool> screenRuns() async => await _ask<bool>('screen_running') ?? false;

/// Ends it. A phone answers with the video.
Future<String?> stopScreen({required bool keep}) =>
    _ask<String>('screen_stop', keep);

const videoTypes = [
  'mp4',
  'mov',
  'mkv',
  'webm',
  'avi',
  'm4v',
  '3gp',
  'mts',
  'ts',
  'mpg',
  'mpeg',
  'wmv',
  'flv', //
];
const imageTypes = ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif', 'tif', 'tiff'];
const soundTypes = ['mp3', 'wav', 'm4a', 'aac', 'flac', 'ogg', 'opus', 'wma'];

List<String> _anyCase(List<String> x) => [
  ...x,
  ...x.map((e) => e.toUpperCase()),
];

/// An app of the phone to choose videos and photos from.
class Gallery {
  const Gallery(this.app, this.screen, this.action, this.name, this.icon);
  final String app, screen, action, name;
  final Uint8List icon;

  /// The chooser that is part of newer Androids.
  bool get isSystem => action == 'picker';
}

/// The galleries of a phone. Elsewhere there are none, and files are chosen.
Future<List<Gallery>> galleries() async => [
  if (Platform.isAndroid)
    for (final x in await _ask<List<Object?>>('galleries') ?? const [])
      if (x case [
        final String app,
        final String screen,
        final String action,
        final String name,
        final Uint8List icon,
      ])
        Gallery(app, screen, action, name, icon),
];

/// Lets the person choose in [g]. [kind] is `both`, `video` or `image`.
Future<List<String>> pickFrom(Gallery g, String kind) =>
    _copied('pick_from', [g.app, g.screen, g.action, kind]);

/// A video or photo in the phone's library.
class Picture {
  const Picture(
    this.at,
    this.album,
    this.name, {
    required this.isFilm,
    this.length = 0,
  });
  final String at, album, name;

  /// Whether it is a video, and its milliseconds.
  final bool isFilm;
  final int length;
}

/// How much of the phone's videos and photos the app may see.
enum Access { all, some, none }

/// The videos and photos on a phone.
class PhonePictures {
  const PhonePictures();

  /// With [ask], the phone asks the person first if need be.
  Future<Access> access({bool ask = false}) async =>
      switch (await _ask<String>('pictures_access', ask)) {
        'all' => Access.all,
        'some' => Access.some,
        _ => Access.none,
      };

  /// All of them, the newest first.
  Future<List<Picture>> list() async => [
    for (final x in await _ask<List<Object?>>('pictures') ?? const [])
      if (x case [
        final String at,
        final bool film,
        final int length,
        final String album,
        final String name,
      ])
        Picture(at, album, name, isFilm: film, length: length),
  ];

  /// A small picture of one, or null if it has none.
  Future<Uint8List?> small(String at, int side) =>
      _ask<Uint8List>('picture_small', [at, side]);

  /// Copies them into the app, in this order.
  Future<List<String>> take(List<String> all) => _copied('take_pictures', all);

  /// Opens the phone's settings of this app, where a refusal can be taken back.
  Future<void> openSettings() => _ask<void>('app_settings');
}

/// Null where files are chosen in a window of the system instead.
PhonePictures? phonePictures = Platform.isAndroid
    ? const PhonePictures()
    : null;

/// The songs on a phone: where, title, artist and milliseconds. Null if that is not allowed.
Future<List<(Uri, String, String, int)>?> phoneSongs() async {
  final all = await _ask<List<Object?>>('songs');
  return all == null
      ? null
      : [
          for (final x in all)
            if (x case [
              final String at,
              final String title,
              final String by,
              final int length,
            ])
              (Uri.parse(at), title, by, length),
        ];
}

/// Copies a song of the phone into the app.
Future<String?> takeSong(Uri from) async =>
    (await _copied('take_song', '$from')).firstOrNull;

/// Phones copy what is chosen into the app, because the original may be moved or deleted.
Future<List<String>> pickMedia({
  bool soundOnly = false,
  bool picturesOnly = false,
}) async {
  if (Platform.isAndroid) {
    final kinds = [
      if (!soundOnly) ...['video/*', 'image/*'],
      if (!picturesOnly) 'audio/*',
    ];
    return _copied('pick', kinds);
  }
  final files = await openFiles(
    acceptedTypeGroups: [
      if (!soundOnly)
        XTypeGroup(
          label: 'Media',
          extensions: _anyCase([
            ...videoTypes,
            ...imageTypes,
            if (!picturesOnly) ...soundTypes,
          ]),
        ),
      if (!picturesOnly)
        XTypeGroup(label: 'Sound', extensions: _anyCase(soundTypes)),
    ],
  );
  return [for (final f in files) f.path];
}

/// A name for a folder in `media` that no other has.
String randomId() {
  final random = Random.secure();
  return [
    for (var i = 0; i < 16; i++)
      random.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ].join();
}

/// Reads [text] aloud into a sound file, on this device. [language] is a two-letter code.
Future<String> speak(String text, String? language) async {
  final id = randomId();
  // `media` is where the engine clears out files no project uses.
  final dir = Directory(p.join((await folders()).$1, 'media', id));
  await dir.create(recursive: true);
  final to = p.join(dir.path, 'Reading.wav');
  try {
    if (Platform.isAndroid) {
      await _ask<void>('speak', [text, language, to]);
    } else {
      final Process run;
      try {
        run = await _reader(language, to);
      } on ProcessException {
        throw FileSystemException(
          Platform.isLinux
              ? 'Reading aloud needs a voice: sudo apt install espeak-ng'
              : 'This computer has no voices to read aloud with',
        );
      }
      run.stdin.add(utf8.encode(text));
      await run.stdin.close();
      unawaited(run.stdout.drain<void>());
      await run.stderr.drain<void>();
      if (await run.exitCode != 0) {
        throw const FileSystemException('There is no voice for that language');
      }
    }
    return to;
  } catch (_) {
    await dir.delete(recursive: true);
    rethrow;
  }
}

/// Starts the system's own voice, which reads its input into the sound file [to].
Future<Process> _reader(String? language, String to) async {
  if (Platform.isWindows) {
    // The language and file are given as variables, so nothing in them can be a command.
    const script = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$in = New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)
$voice = New-Object Speech.Synthesis.SpeechSynthesizer
if ($env:CC_LANGUAGE) {
  $fit = $voice.GetInstalledVoices() | Where-Object {
    $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $env:CC_LANGUAGE
  } | Select-Object -First 1
  if (-not $fit) { exit 3 }
  $voice.SelectVoice($fit.VoiceInfo.Name)
}
$voice.SetOutputToWaveFile($env:CC_FILE)
$voice.Speak($in.ReadToEnd())
$voice.Dispose()
""";
    return Process.start(
      'powershell.exe',
      ['-NoProfile', '-NonInteractive', '-Command', script],
      environment: {'CC_LANGUAGE': language ?? '', 'CC_FILE': to},
    );
  }
  if (Platform.isMacOS) {
    String? voice;
    if (language != null) {
      // Lines such as "Lekha               hi_IN    # नमस्ते".
      final all = await Process.run('say', ['-v', '?'], stdoutEncoding: utf8);
      voice = RegExp(
        '^(.+?) +${language}_[A-Z]{2} ',
        multiLine: true,
      ).firstMatch(all.stdout as String)?.group(1);
      if (voice == null) {
        throw const FileSystemException('There is no voice for that language');
      }
    }
    return Process.start('say', [
      if (voice != null) ...['-v', voice],
      '-o', to, '--file-format=WAVE', '--data-format=LEI16@22050', '-f', '-', //
    ]);
  }
  return Process.start('espeak-ng', [
    if (language != null) ...['-v', language],
    '-w', to, '--stdin', //
  ]);
}

/// Shows a finished file in the desktop's file manager.
void reveal(String path) {
  final (program, arguments) = switch (Platform.operatingSystem) {
    'windows' => ('explorer.exe', ['/select,', path]),
    'macos' => ('open', ['-R', path]),
    _ => ('xdg-open', [p.dirname(path)]),
  };
  unawaited(Process.run(program, arguments));
}

/// One file of any kind, or null.
Future<String?> pickAny() async {
  if (Platform.isAndroid) {
    return (await _copied('pick', ['*/*'])).firstOrNull;
  }
  return (await openFile())?.path;
}

/// The text of a caption file, or null if none was chosen.
Future<String?> pickCaptions() async =>
    (await _pickText('Captions', ['srt', 'vtt'], 4 << 20))?.$2;

/// The name and text of a colour look, or null if none was chosen.
Future<(String, String)?> pickLook() => _pickText('Looks', ['cube'], 8 << 20);

Future<(String, String)?> _pickText(
  String label,
  List<String> types,
  int limit,
) async {
  if (Platform.isAndroid) {
    final read = await _ask<List<Object?>>('read', limit);
    if (read == null) return null;
    final [name as String, bytes as Uint8List] = read;
    return (p.basenameWithoutExtension(name), textOf(bytes));
  }
  final f = await openFile(
    acceptedTypeGroups: [XTypeGroup(label: label, extensions: _anyCase(types))],
  );
  if (f == null) return null;
  if (await f.length() > limit) throw const FormatException();
  return (p.basenameWithoutExtension(f.name), textOf(await f.readAsBytes()));
}

/// The text of a file that does not say how it is written: many caption files are older than
/// UTF-8, or come from Windows.
String textOf(Uint8List b) {
  if (b.length > 1 &&
      (b[0] == 0xFF && b[1] == 0xFE || b[0] == 0xFE && b[1] == 0xFF)) {
    final (low, high) = b[0] == 0xFF ? (0, 1) : (1, 0);
    return String.fromCharCodes([
      for (var i = 2; i + 1 < b.length; i += 2) b[i + low] | b[i + high] << 8,
    ]);
  }
  try {
    return utf8.decode(b);
  } on FormatException {
    return latin1.decode(b);
  }
}

/// Asks where to save [text]. False if the user changed their mind.
Future<bool> saveText(String name, String text) async {
  if (Platform.isAndroid) {
    return await _ask<bool>('write', [name, utf8.encode(text)]) ?? false;
  }
  final to = await getSaveLocation(suggestedName: name);
  if (to == null) return false;
  await File(to.path).writeAsString(text);
  return true;
}

/// A name with nothing in it that a file may not have.
String plainName(String name) {
  final s = name.replaceAll(RegExp(r'[\x00-\x1f<>:"/\\|?*]'), ' ').trim();
  return s.isEmpty ? 'Video' : s;
}

/// Where to write a project file: the chosen place, or on a phone one of the app's own, from
/// which [deliver] takes it.
Future<String?> packTarget(String name) async {
  final file = '${plainName(name)}.clipcraft';
  if (Platform.isAndroid) return p.join(await videosFolder(), file);
  final to = (await getSaveLocation(suggestedName: file))?.path;
  return to == null || to.endsWith('.clipcraft') ? to : '$to.clipcraft';
}

/// On a phone, asks where a project file goes and moves it there.
Future<bool> deliver(String path) async {
  if (!Platform.isAndroid) return true;
  try {
    return await _ask<bool>('store', [p.basename(path), path]) ?? false;
  } finally {
    await File(path).delete();
  }
}

/// Where finished videos go unless the user picks another folder.
Future<String> videosFolder() async {
  if (Platform.isAndroid) {
    final dir = Directory(p.join((await folders()).$1, 'exports'));
    return (await dir.create(recursive: true)).path;
  }
  final home =
      Platform.environment['HOME'] ??
      Platform.environment['USERPROFILE'] ??
      Directory.systemTemp.path;
  final videos = p.join(home, Platform.isMacOS ? 'Movies' : 'Videos');
  return Directory(videos).existsSync() ? videos : home;
}

/// Opens the file that was published last in another app, or lets one be chosen to share it with.
Future<bool> passOn({required bool open}) async =>
    await _ask<bool>('pass_on', open) ?? false;

/// Moves a finished export to where the phone keeps such files. Returns where it can be found.
Future<String> publish(String path) async =>
    Platform.isAndroid ? await _ask<String>('publish', path) ?? path : path;

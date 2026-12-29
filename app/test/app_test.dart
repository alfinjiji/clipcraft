// Drives the real interface and the real engine together.
// Build the engine first: cargo build --release --lib (in ../engine).
import 'dart:async';
import 'dart:ffi' show DynamicLibrary;
import 'dart:io';

import 'package:clipcraft/captions.dart';
import 'package:clipcraft/engine.dart';
import 'package:clipcraft/gallery.dart';
import 'package:clipcraft/guide.dart';
import 'package:clipcraft/home.dart';
import 'package:clipcraft/keep.dart';
import 'package:clipcraft/main.dart';
import 'package:clipcraft/maker.dart';
import 'package:clipcraft/online.dart';
import 'package:clipcraft/panels.dart';
import 'package:clipcraft/platform.dart';
import 'package:clipcraft/preview.dart';
import 'package:clipcraft/search.dart';
import 'package:clipcraft/session.dart';
import 'package:clipcraft/sticker_search.dart';
import 'package:clipcraft/stickers.dart';
import 'package:clipcraft/timeline.dart';
import 'package:clipcraft/ui.dart';
import 'package:clipcraft/update.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

late Session s;
final dir = Directory.systemTemp.createTempSync('clipcraft_test');

Future<void> pump(WidgetTester t) async {
  s.poll();
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
}

Future<void> tapOn(WidgetTester t, Finder f) async {
  await t.ensureVisible(f.first);
  await t.pump();
  await t.tap(f.first);
  await pump(t);
}

Finder tip(String label) => find.byTooltip(label);

Future<void> start(WidgetTester t, Size size) async {
  t.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(t.view.reset);
  if (s.isOpen) s.close();
  await t.pumpWidget(App(s));
  await pump(t);
}

/// Waits, in real time, for background work in the engine.
Future<void> until(WidgetTester t, bool Function() done) async {
  for (var i = 0; !done(); i++) {
    expect(i < 1200, isTrue, reason: 'the engine did not answer');
    await t.runAsync(() => Future.delayed(const Duration(milliseconds: 50)));
    await pump(t);
  }
}

Future<void> importClips(WidgetTester t) async {
  s.import([
    for (final n in ['one', 'two']) '${dir.path}/$n.mp4',
  ], addToTimeline: true);
  await until(t, () => s.tracks.first.clips.length == 2);
}

/// Answers as the sites would, with files made here.
class _Sites extends Online {
  _Sites() : super(home: () async => '${dir.path}/data');
  int searches = 0;

  /// What GIPHY was asked for.
  final asked = <String>[];

  @override
  Future<(List<Song>, bool)> songs(String words, int page) async {
    searches++;
    if (words == 'offline') throw const OnlineError('Could not connect.');
    return (
      [
        Song(
          title: 'Calm $page',
          by: 'Someone',
          length: const Duration(seconds: 65),
          where: Uri.parse('https://jamendo.com/$page'),
          licence: 'CC BY 4.0',
          credit: '"Calm" by Someone, CC BY 4.0',
        ),
      ],
      page == 1,
    );
  }

  @override
  Future<List<Gif>> gifs(
    String words,
    String key, {
    required bool stickers,
    int from = 0,
  }) async {
    if (from == 0) asked.add(words);
    return [
      if (from == 0)
        Gif(
          'Ball',
          Uri.parse('https://giphy.com/s'),
          Uri.parse('https://giphy.com/f'),
        ),
    ];
  }

  @override
  Future<Uint8List> bytes(Uri from, {int most = 0}) async =>
      File('${dir.path}/ball.gif').readAsBytesSync();

  @override
  Future<String?> fetch(
    Uri from, {
    required String name,
    required String kind,
    String? credit,
    void Function(double)? told,
    bool Function()? wanted,
  }) async {
    final id = from.pathSegments.last.codeUnitAt(0).toRadixString(16);
    final to = Directory('${dir.path}/data/media/${id.padLeft(32, '0')}')
      ..createSync(recursive: true);
    File('${to.path}/credit.txt').writeAsStringSync(credit!);
    return File('${dir.path}/${kind == 'gif' ? 'ball.gif' : 'one.mp4'}')
        .copySync('${to.path}/$name.${kind == 'gif' ? 'gif' : 'mp4'}')
        .path;
  }
}

/// A phone with a gallery.
class _Phone extends PhonePictures {
  Access may = Access.none;
  int settings = 0;
  @override
  Future<Access> access({bool ask = false}) async => may;
  @override
  Future<List<Picture>> list() async => [
    const Picture('a', 'Camera', 'one', isFilm: true, length: 2000),
    const Picture('b', 'Camera', 'two', isFilm: true, length: 2000),
    const Picture('c', 'WhatsApp', 'ball', isFilm: false),
  ];
  @override
  Future<Uint8List?> small(String at, int side) async => null;
  @override
  Future<List<String>> take(List<String> all) async => [
    for (final x in all)
      '${dir.path}/${const {'a': 'one.mp4', 'b': 'two.mp4', 'c': 'ball.gif'}[x]}',
  ];
  @override
  Future<void> openSettings() async => settings++;
}

/// Answers each search only when told to.
class _Slow extends _Sites {
  final waiting = <Completer<void>>[];
  @override
  Future<(List<Song>, bool)> songs(String words, int page) async {
    waiting.add(Completer());
    await waiting.last.future;
    return ((await super.songs(words, page)).$1, true);
  }
}

class _NoUpdates extends Updater {
  int downloads = 0;
  @override
  Future<Release?> look({String mine = version}) async => (
    version: '9.0.0',
    notes: '•  Better',
    file: Uri.parse('https://github.com/x'),
    name: 'x.deb',
    size: 1,
    sha256: '',
  );
  @override
  Future<File> download(
    Release r,
    Directory folder,
    void Function(double) progress,
  ) async {
    downloads++;
    throw const UpdateError('The download is damaged.');
  }
}

void main() {
  setUpAll(() {
    stickerHome = () async => '${dir.path}/data';
    for (final (name, color) in [('one', 'red'), ('two', 'blue')]) {
      final r = Process.runSync('ffmpeg', [
        '-v',
        'error',
        '-f',
        'lavfi',
        '-i',
        'color=$color:s=320x180:r=30:d=2', //
        '-f', 'lavfi', '-i', 'sine=d=2', '-pix_fmt', 'yuv420p', '-shortest',
        '${dir.path}/$name.mp4',
      ]);
      expect(r.exitCode, 0, reason: '${r.stderr}');
    }
    final r = Process.runSync('ffmpeg', [
      '-v', 'error', '-f', 'lavfi', '-i', //
      'testsrc=s=64x64:r=10:d=1', '${dir.path}/ball.gif',
    ]);
    expect(r.exitCode, 0, reason: '${r.stderr}');
    if (Platform.isWindows) {
      // The app has these beside its program, where Windows looks. The test program is
      // elsewhere, so they are loaded first, each after those it needs.
      final files = [
        for (final f in Directory(r'windows\engine').absolute.listSync())
          f.path,
      ];
      for (final part in [
        'libwinpthread',
        'libgcc_s',
        'libstdc++',
        'avutil',
        'swresample',
        'swscale',
        'avcodec',
        'avformat',
      ]) {
        DynamicLibrary.open(
          files.firstWhere((f) => f.split(r'\').last.startsWith(part)),
        );
      }
    }
    s = Session(
      NativeEngine(
        '${dir.path}/data',
        '${dir.path}/cache',
        library: File(switch (Platform.operatingSystem) {
          'windows' => r'windows\engine\clipcraft_engine.dll',
          'macos' => '../engine/target/release/libclipcraft_engine.dylib',
          _ => '../engine/target/release/libclipcraft_engine.so',
        }).absolute.path,
      ),
    );
  });
  tearDownAll(() {
    s.dispose();
    try {
      dir.deleteSync(recursive: true);
    } on FileSystemException {
      // Windows refuses while the engine still has a file open.
    }
  });

  for (final (name, size) in [
    ('desktop', const Size(1440, 900)),
    ('small laptop', const Size(1100, 660)),
    ('phone', const Size(360, 740)),
  ]) {
    final phone = name == 'phone';
    testWidgets('$name: every panel opens without layout errors', (t) async {
      await start(t, size);
      await tapOn(t, find.text('Start empty'));
      expect(s.isOpen, isTrue);
      Future<void> tour() async {
        for (final tool in [
          'Audio',
          'Text',
          'Captions',
          'Stickers',
          'Transitions',
          'Effects',
          'Filters',
        ]) {
          await tapOn(t, find.text(tool));
          if (phone) await tapOn(t, tip('Done'));
        }
      }

      await tour();
      await importClips(t);
      s.selected = null;
      await pump(t);
      await tour();
      s.edit('add_text', {
        'at': 0,
        'style': {'text': 'Hi'},
      });
      final text = s.selected!;
      s.edit('add_shape', {
        'at': 0,
        'shape': 'star',
        'color': [1, 1, 1, 1],
      });
      final shape = s.selected!;
      s.addLayer({'mask': 'circle'});
      for (final id in [
        text,
        shape,
        s.selected!,
        s.tracks.first.clips.first.id,
      ]) {
        s.selected = id;
        await pump(t);
        for (final label in sectionsFor(s, s.clip!).values) {
          await tapOn(t, find.text(label));
          if (phone) await tapOn(t, tip('Done'));
        }
      }
      await tapOn(t, find.text('Export'));
      expect(find.text('Resolution'), findsOneWidget);
      await tapOn(t, tip('Close'));
    });
  }

  testWidgets('desktop: shortcuts edit, and typing does not trigger them', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.seek(flicks);
    s.selected = null;
    await t.sendKeyEvent(LogicalKeyboardKey.keyS);
    await pump(t);
    expect(s.tracks.first.clips.length, 3);
    await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.keyZ);
    await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await pump(t);
    expect(s.tracks.first.clips.length, 2);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    expect(s.playhead.value, flicks + s.frame);

    s.edit('add_text', {
      'at': 0,
      'style': {'text': 'Hi'},
    });
    await pump(t);
    final field = find.byType(TextField).first;
    await t.tap(field);
    await pump(t);
    await t.sendKeyEvent(LogicalKeyboardKey.backspace);
    await t.sendKeyEvent(LogicalKeyboardKey.keyS);
    expect(
      s.clips.length,
      3,
      reason: 'the clip was deleted or split while typing',
    );
    await t.enterText(field, 'Hello');
    await pump(t);
    expect(s.clip!.text!['text'], 'Hello');
  });

  testWidgets('desktop: a slider drag is one undo step and keyframes follow', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    s.seek(0);
    await pump(t);
    final slider = find.descendant(
      of: find.ancestor(of: find.text('Scale'), matching: find.byType(Dial)),
      matching: find.byType(Slider),
    );
    final before = s.clip!.prop('scale');
    await t.timedDrag(
      slider,
      const Offset(60, 0),
      const Duration(milliseconds: 300),
    );
    await pump(t);
    expect(s.clip!.prop('scale'), isNot(before));
    s.undo();
    expect(s.clip!.prop('scale'), before);

    s.toggleKey(s.clip!, 'scale');
    s.seek(flicks);
    s.setProp(s.clip!, 'scale', 2.0);
    expect(s.clip!.keys('scale').length, 2);
    expect(s.clip!.propAt('scale', flicks ~/ 2), closeTo(1.5, 0.01));
  });

  testWidgets('phone: Back undoes one step at a time', (t) async {
    await start(t, const Size(411, 890));
    s.create('Steps', 1920, 1080);
    await pump(t);
    await importClips(t);
    Future<void> back() async {
      await t.binding.handlePopRoute();
      await pump(t);
    }

    await tapOn(t, tip('Full screen'));
    expect(tip('Leave full screen'), findsOneWidget);
    await back();
    expect(tip('Leave full screen'), findsNothing);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Speed'));
    expect(find.text('Steady'), findsOneWidget);
    await back();
    expect(find.text('Steady'), findsNothing);
    expect(s.selected, isNotNull);
    await back();
    expect(s.selected, isNull);
    expect(s.isOpen, isTrue);
    await back();
    expect(s.isOpen, isFalse);
  });

  testWidgets('phone: tracks can be hidden, silenced and locked', (t) async {
    await start(t, const Size(411, 890));
    s.create('Rows', 1920, 1080);
    await pump(t);
    await importClips(t);
    s.edit('add_text', {'at': 0});
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Tracks'));
    await tapOn(t, tip('Mute track'));
    expect(s.tracks.first.muted, isTrue);
    await tapOn(t, tip('Lock track'));
    expect(s.tracks.last.locked, isTrue);
    await tapOn(t, tip('Unlock track'));
    expect(s.tracks.last.locked, isFalse);
  });

  testWidgets('the timeline goes where the playhead jumps', (t) async {
    await start(t, const Size(1440, 900));
    s.create('Far', 1920, 1080);
    await pump(t);
    await importClips(t);
    final view = t.widget<Timeline>(find.byType(Timeline)).view;
    view.update(() => view.perSecond = 900);
    s.seek(s.duration);
    await pump(t);
    expect(view.x, greaterThan(900));
    await tapOn(t, tip('Full screen'));
    await tapOn(t, tip('To the start'));
    await tapOn(t, tip('Leave full screen'));
    await pump(t);
    expect(view.x, 0);
  });

  testWidgets('a new track scrolls into view', (t) async {
    await start(t, const Size(411, 890));
    s.create('Many', 1920, 1080);
    await pump(t);
    await importClips(t);
    final view = t.widget<Timeline>(find.byType(Timeline)).view;
    for (var i = 0; i < 6; i++) {
      s.edit('add_text', {'at': 0});
      await pump(t);
    }
    // The newest texts are on top, the clip of the film below all of them.
    expect(view.y, 0);
    final film = s.tracks.firstWhere((t) => t.kind == 'main').clips.first;
    s.selected = film.id;
    await pump(t);
    expect(view.y, greaterThan(0));
    // Also when it was selected while a sheet covered the timeline.
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Captions'));
    s.edit('add_text', {'at': 0});
    await pump(t);
    await tapOn(t, tip('Done'));
    await pump(t);
    expect(t.widget<Timeline>(find.byType(Timeline)).view.y, 0);
  });

  testWidgets('the list of captions is not one of titles', (t) async {
    await start(t, const Size(411, 890));
    s.create('Titles', 1920, 1080);
    await pump(t);
    s.edit('add_text', {'at': 0});
    s.edit('add_captions', {
      'items': [
        {'start': flicks, 'end': 2 * flicks, 'text': 'Hello there'},
      ],
    });
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Captions'));
    expect(find.text('Hello there'), findsOneWidget);
    expect(find.text('Your text'), findsNothing);
  });

  testWidgets('words are not broken, and long names of files stay readable', (
    t,
  ) async {
    t.view
      ..physicalSize = const Size(400, 400)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    const file = 'Screenshot_2026-12-28-15-15-15_com.example.app.jpg';
    await t.pumpWidget(
      MaterialApp(
        home: Material(
          child: Align(
            child: SizedBox(
              width: 109,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final x in ['Kaleidoscope', file])
                    Tile(label: x, onTap: () {}, child: const SizedBox()),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    // How large a letter is on the screen.
    double drawn(String x) =>
        t.getRect(find.text(x)).height / t.getSize(find.text(x)).height;
    // Letters of the font in tests are as wide as they are high.
    expect(drawn('Kaleidoscope'), greaterThan(0.7));
    expect(drawn(file), 1);
    expect(t.getRect(find.text(file)).width, lessThanOrEqualTo(109));
  });

  for (final large in [1.0, 2.0]) {
    testWidgets('of many captions only those near are made, text x$large', (
      t,
    ) async {
      t.platformDispatcher.textScaleFactorTestValue = large;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await start(t, const Size(411, 890));
      s.create('Long', 1920, 1080);
      await pump(t);
      s.edit('add_captions', {
        'items': [
          for (var i = 0; i < 400; i++)
            {'start': i * flicks, 'end': (i + 1) * flicks, 'text': 'Line $i.'},
        ],
      });
      s.selected = null;
      await pump(t);
      await tapOn(t, find.text('Captions'));
      await pump(t);
      expect(find.byType(EditableText).evaluate().length, lessThan(80));
      final list = find
          .ancestor(
            of: find.byType(LazyRows),
            matching: find.byType(Scrollable),
          )
          .first;
      // What is being typed is kept when it is scrolled out of sight.
      await t.scrollUntilVisible(find.text('Line 3.'), 200, scrollable: list);
      await t.enterText(find.text('Line 3.'), 'Better');
      await t.pump();
      final position = t.state<ScrollableState>(list).position;
      position.jumpTo(position.maxScrollExtent);
      await pump(t);
      await t.scrollUntilVisible(
        find.text('Line 399.'),
        -200,
        scrollable: list,
      );
      expect(find.text('Line 8.'), findsNothing);
      await t.enterText(find.text('Line 399.'), 'The end');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await pump(t);
      expect(
        [for (final c in s.clips) c.words],
        ['Line 0.', 'Line 1.', 'Line 2.', 'Better']
            .followedBy([for (var i = 4; i < 399; i++) 'Line $i.'])
            .followedBy(['The end']),
      );
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('choices go on in another row instead of being cut off', (
    t,
  ) async {
    await start(t, const Size(411, 890));
    s.create('Formats', 1920, 1080);
    await pump(t);
    await importClips(t);
    await tapOn(t, find.text('Export'));
    final long = t.getRect(find.text('Sound without loss'));
    expect(long.top, greaterThan(t.getRect(find.text('HEVC')).bottom));
    expect(long.width, greaterThan(90));
    await tapOn(t, tip('Close'));
  });

  testWidgets('phone: speed curve, clean sound and beats from the sheets', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Speed'));
    final whole = s.clip!.duration;
    await tapOn(t, find.text('Curve'));
    expect(s.clip!.curve, speedCurves.values.first);
    final box = t.getRect(find.byType(CurveEditor));
    await t.timedDragFrom(
      Offset(box.left + 14, box.top + 75 - 61 * 0.398),
      const Offset(0, 40),
      const Duration(milliseconds: 300),
    );
    await pump(t);
    expect(s.clip!.curve.first.$2, lessThan(1.2));
    final points = s.clip!.curve.length;
    await t.tapAt(Offset(box.left + 80, box.top + 120));
    await t.pump(const Duration(milliseconds: 400));
    expect(s.clip!.curve.length, points + 1);
    await tapOn(t, find.text('Remove point'));
    expect(s.clip!.curve.length, points);
    await t.ensureVisible(find.text('Keep the natural pitch'));
    await tapOn(t, find.text('Steady'));
    // Every separate edit rounds to whole frames, which count more at high speed.
    expect((s.clip!.duration - whole).abs(), lessThan(8 * s.frame));
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Sound'));
    await tapOn(
      t,
      find.descendant(
        of: find.ancestor(
          of: find.text('Remove background noise'),
          matching: find.byType(Row),
        ),
        matching: find.byType(Switch),
      ),
    );
    expect(s.clip!.props['denoise'], isTrue);
    // A steady tone has no beat, and the button comes back.
    await until(t, () => !s.preparing.value);
    s.edit('beats', {
      'clip': s.clip!.id,
      'beats': [flicks ~/ 2, flicks],
    });
    await pump(t);
    await tapOn(t, find.text('Remove beat marks'));
    expect(s.clip!.beats, isEmpty);
    await tapOn(t, find.text('Mark beats'));
    await until(t, () => !s.findingBeats.value);
  });

  testWidgets('phone: stickers move, sounds and people tools work', (t) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Stickers'));
    await tapOn(t, find.text('Emoji'));
    await tapOn(t, find.byTooltip('Movement'));
    await tapOn(t, find.text('Swing').last);
    await tapOn(t, find.text('😀'));
    expect(s.clip!.text!['text'], '😀');
    expect(s.clip!.props['anim_loop'], 'swing');
    await tapOn(t, tip('Done'));

    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Effects').last);
    final before = s.clips.length;
    await tapOn(t, tip('Add Whoosh'));
    await until(t, () => s.clips.length > before);
    expect(isSound(s, s.clip!), isTrue);
    await tapOn(t, tip('Done'));

    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Background'));
    await tapOn(
      t,
      find.descendant(
        of: find.ancestor(
          of: find.text('Keep only people'),
          matching: find.byType(Row),
        ),
        matching: find.byType(Switch),
      ),
    );
    expect(s.clip!.props['cutout'], isTrue);
    await tapOn(t, tip('Done'));
    await tapOn(t, find.text('Picture'));
    await tapOn(t, find.text('Keep the person in view'));
    await until(t, () => !s.findingSubject.value);
    // The test pictures hold nobody, so nothing was changed.
    expect(s.clip!.keys('x'), isEmpty);
  });

  Finder dialOf(String label) => find.descendant(
    of: find.ancestor(of: find.text(label), matching: find.byType(Dial)),
    matching: find.byType(Slider),
  );
  Future<void> choose(WidgetTester t, String label, String item) async {
    await tapOn(t, tip(label));
    await tapOn(t, find.text(item).last);
  }

  testWidgets('phone: things follow, text appears, colours mix, music lowers', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);

    // A plain colour offers nothing to follow; the button comes back.
    s.edit('add_text', {
      'at': 0,
      'style': {'text': 'one two'},
    });
    final text = s.clip!.id;
    await pump(t);
    await tapOn(t, find.text('Picture'));
    await tapOn(t, find.text('Follow what is under it'));
    await until(t, () => !s.findingKeys.value);
    expect(t.takeException(), isNull);
    s.edit('set_keys', {
      'clip': text,
      'keys': {
        'x': [
          {'t': 0, 'v': 0.0, 'ease': 'steady'},
          {'t': flicks, 'v': 1.0},
        ],
      },
    });
    await pump(t);
    // The interface moves things as the engine does.
    expect(s.clip!.propAt('x', flicks ~/ 4), closeTo(0.25, 0.001));
    await t.ensureVisible(dialOf('Beside it, across'));
    await t.drag(dialOf('Beside it, across'), const Offset(40, 0));
    await pump(t);
    expect(s.clip!.prop('shift_x'), greaterThan(0));
    expect(s.clip!.keys('x').length, 2);
    await tapOn(t, find.text('Stop moving'));
    expect(s.clip!.keys('x'), isEmpty);
    s.undo();
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Motion'));
    s.seek(0);
    await pump(t);
    await choose(t, 'From this keyframe to the next', 'Stay, then jump');
    expect(s.clip!.easeAt(0), 'hold');
    expect(s.clip!.propAt('x', flicks ~/ 2), 0);
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Text').last);
    await choose(t, 'Appears', 'Highlight each word');
    expect(s.clip!.text!['reveal'], 'highlight');
    if (s.playing.value) s.togglePlay();
    await pump(t);
    await t.ensureVisible(find.text('Word being said'));
    await tapOn(t, tip('Done'));

    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Sound'));
    await choose(t, 'Voice', 'Robot');
    expect(s.clip!.props['voice'], 'robot');
    await until(t, () => !s.preparing.value);
    await tapOn(t, find.text('Lower while others sound'));
    await until(t, () => !s.findingKeys.value);
    // Its neighbour comes after it, so nothing else is heard.
    expect(s.clip!.keys('volume'), isEmpty);
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Mask'));
    await choose(t, 'Shape', 'Circle');
    await t.ensureVisible(dialOf('Rotation'));
    await tapOn(t, tip('Done'));
  });

  testWidgets('desktop: one colour at a time and the picture behind', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Adjust'));
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, tip('Blues').last);
    await t.ensureVisible(dialOf('Blues: strength').last);
    await t.drag(dialOf('Blues: strength').last, const Offset(-40, 0));
    await pump(t);
    final mixer = s.clip!.props['mixer'] as List;
    expect(mixer[4][1], lessThan(0));
    expect(mixer[0], [0, 0, 0]);
    await tapOn(t, find.text('Reset all').last);
    expect((s.clip!.props['mixer'] as List)[4], [0, 0, 0]);

    s.selected = null;
    await pump(t);
    await t.ensureVisible(dialOf('Blurred picture behind').last);
    await t.drag(dialOf('Blurred picture behind').last, const Offset(40, 0));
    await pump(t);
    expect(s.project!['backdrop'], greaterThan(0));
  });

  testWidgets('desktop: copies, curves, shots, pauses and music', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    Future<void> press(LogicalKeyboardKey k, {bool shift = false}) async {
      await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      if (shift) await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await t.sendKeyEvent(k);
      if (shift) await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await pump(t);
    }

    List<Clip> main() => s.tracks.first.clips;
    s.selected = main().first.id;
    s.edit('props', {
      'clip': main().first.id,
      'patch': {'filter': 'noir'},
    });
    await press(LogicalKeyboardKey.keyC);
    s.selected = main().last.id;
    await press(LogicalKeyboardKey.keyV, shift: true);
    expect(s.clip!.props['filter'], 'noir');
    await press(LogicalKeyboardKey.keyV);
    expect(main().length, 3);
    s.undo();
    await tapOn(t, tip('Copy and paste'));
    await tapOn(t, find.text('Paste (Ctrl+V)'));
    expect(main().length, 3);
    s.undo();

    // A curve is dragged as one step and straightened again.
    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Adjust'));
    s.selected = main().first.id;
    await pump(t);
    final curve = find.bySemanticsLabel(RegExp('^All curve'));
    await t.ensureVisible(curve);
    await pump(t);
    await t.dragFrom(t.getCenter(curve), const Offset(0, -40));
    await pump(t);
    List now() => (s.clip!.props['curves'] as List)[0] as List;
    expect(now()[2], greaterThan(0.6));
    expect(now()[1], 0.25);
    s.undo();
    await pump(t);
    expect(now()[2], 0.5);

    await tapOn(t, find.text('Speed'));
    await tapOn(t, find.text('Split at every new shot'));
    await until(t, () => !s.findingKeys.value);
    expect(main().length, 2);
    await tapOn(t, find.text('Sound').last);
    await tapOn(t, find.text('Cut out pauses in speech'));
    await until(t, () => !s.findingKeys.value);
    expect(main().length, 2);
    await tapOn(t, find.text('Even out the whole track'));
    await until(t, () => !s.findingKeys.value);
    final volumes = [for (final c in main()) c.prop('volume')];
    expect(volumes[0], closeTo(volumes[1], 0.02));
    expect(volumes[0], isNot(1));

    s.replace(main().first, '${dir.path}/two.mp4');
    await until(t, () => s.assetOf(main().first)!.name.startsWith('two'));
    expect(main().first.props['filter'], 'noir');

    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Composed'));
    s.seek(0);
    await tapOn(t, tip('Add Neon'));
    await until(t, () => !s.composing.value);
    expect(s.tracks.last.kind, 'audio');
    expect(s.tracks.last.clips.single.start, 0);
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: several clips, markers, looks and the equaliser', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    Future<void> press(LogicalKeyboardKey k, {bool ctrl = true}) async {
      if (ctrl) await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await t.sendKeyEvent(k);
      if (ctrl) await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await pump(t);
    }

    s.edit('add_text', {
      'at': 0,
      'style': {'text': 'one'},
    });
    await press(LogicalKeyboardKey.keyA);
    expect(s.selection.length, 3);
    expect(find.text('3 clips'), findsOne);
    await press(LogicalKeyboardKey.keyC);
    s.seek(s.duration);
    await press(LogicalKeyboardKey.keyV);
    expect(s.clips.length, 6);
    expect(s.selection.length, 3);
    expect(s.tracks.first.clips.length, 4);
    await tapOn(t, find.text('Delete'));
    expect(s.clips.length, 3);
    expect(s.selected, isNull);

    // Control and a click adds to the selection; dragging one moves both.
    s.edit('add_text', {
      'at': 0,
      'style': {'text': 'two'},
    });
    final texts = [
      for (final c in s.clips)
        if (c.text != null) c.id,
    ];
    s.selected = texts.first;
    s.toggle(texts.last);
    await pump(t);
    final lanes = t.getRect(find.byType(Timeline));
    final at = lanes.topLeft + const Offset(112 + 10 + 60, 26 + 4 + 15);
    final g = await t.startGesture(at);
    for (var i = 0; i < 6; i++) {
      await g.moveBy(const Offset(10, 0));
      await t.pump();
    }
    await g.up();
    await pump(t);
    final starts = {for (final id in texts) s.find(id)!.start};
    expect(starts.length, 1);
    expect(starts.first, greaterThan(flicks ~/ 2));
    s.undo();

    s.selected = null;
    s.seek(flicks);
    await press(LogicalKeyboardKey.keyM, ctrl: false);
    s.seek(2 * flicks);
    await press(LogicalKeyboardKey.keyM, ctrl: false);
    expect(s.markers, [flicks, 2 * flicks]);
    await press(LogicalKeyboardKey.arrowUp, ctrl: false);
    expect(s.playhead.value, flicks);
    await press(LogicalKeyboardKey.keyM, ctrl: false);
    expect(s.markers, [2 * flicks]);

    final first = s.tracks.first.clips.first;
    s.selected = first.id;
    s.addLook('Mine', 'LUT_1D_SIZE 2\n1 1 1\n0 0 0', first);
    await tapOn(t, find.text('Filters'));
    expect(s.clip!.props['lut'], isNotEmpty);
    expect(find.text('Mine'), findsOne);
    await tapOn(t, tip('Delete Mine from the app'));
    expect(s.clip!.props['lut'], '');
    expect(find.text('Mine'), findsNothing);

    await tapOn(t, find.text('Sound').last);
    await t.ensureVisible(dialOf('Bass'));
    await t.drag(dialOf('Bass'), const Offset(40, 0));
    await pump(t);
    expect((s.clip!.props['eq'] as List).first, greaterThan(0));
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: several cameras, switched with keys', (t) async {
    String film(String color, double from) {
      const sound =
          'anoisesrc=d=8:seed=5,volume=\'if(gt(sin(t*t*2),0),1,0.03)\':eval=frame';
      final to = '${dir.path}/$color.mp4';
      final r = Process.runSync('ffmpeg', [
        '-v', 'error', '-y', '-f', 'lavfi', '-i', //
        'color=$color:s=320x180:r=30:d=${8 - from}',
        '-f', 'lavfi', '-i', '$sound,atrim=start=$from,asetpts=PTS-STARTPTS',
        '-pix_fmt', 'yuv420p', '-shortest', to, //
      ]);
      expect(r.exitCode, 0, reason: '${r.stderr}');
      return to;
    }

    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    s.import([film('red', 0), film('green', 1)], addToTimeline: true);
    await until(t, () => s.tracks.first.clips.length == 2);
    s.selected = s.tracks.first.clips.first.id;
    s.toggle(s.tracks.first.clips.last.id);
    await pump(t);
    // As on a phone, where it hides the tools of the one clip that comes out.
    s.picking.value = true;
    await tapOn(t, find.text('Use as several cameras'));
    await until(t, () => !s.findingKeys.value);
    expect(s.picking.value, isFalse);
    final all = s.tracks.first.clips;
    expect(all.length, 1);
    expect(all.first.cameras.length, 2);
    expect(s.tracks.last.kind, 'audio');
    expect(find.text('Cameras'), findsOne);

    s.seek(timeOf(3));
    await pump(t);
    await t.sendKeyEvent(LogicalKeyboardKey.digit2);
    await pump(t);
    expect(s.tracks.first.clips.length, 2);
    expect(s.tracks.first.clips.last.media!['asset'], all.first.cameras[1]);
    await tapOn(t, find.textContaining('1. ').last);
    expect(s.tracks.first.clips.last.media!['asset'], all.first.cameras[0]);
    // There is no third one.
    await t.sendKeyEvent(LogicalKeyboardKey.digit3);
    await pump(t);
    expect(s.tracks.first.clips.length, 2);
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: a new version is offered, and nothing before asking', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.byTooltip('Settings'));
    expect(find.text('Check for updates'), findsOne);
    final updater = _NoUpdates();
    showDialog<void>(
      context: t.element(find.text('Check for updates')),
      builder: (_) => UpdateDialog(s, updater: updater),
    );
    await pump(t);
    expect(find.textContaining('Version 9.0.0 is out'), findsOne);
    expect(find.text('•  Better'), findsOne);
    expect(updater.downloads, 0);
    await tapOn(t, find.text('Download and install'));
    expect(updater.downloads, 1);
    expect(find.text('The download is damaged.'), findsOne);
    expect(find.text('Try again'), findsOne);
    await tapOn(t, find.text('Close').last);
    await tapOn(t, find.text('Close').last);
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: clips become one, and come apart again', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.edit('add_text', {
      'at': 0,
      'style': {'text': 'Hello'},
    });
    await pump(t);
    final before = [for (final c in s.clips) c.id];
    s.selectAll();
    await pump(t);
    await tapOn(t, find.text('Combine into one clip'));
    expect(s.clips.length, 1);
    expect(s.clip!.isFilm, isTrue);
    expect(find.text('Combined clip'), findsOne);
    for (final tab in ['Sound', 'Motion', 'Crop', 'Mask', 'Picture']) {
      await tapOn(t, find.text(tab).last);
      expect(t.takeException(), isNull, reason: tab);
    }
    // Inside, its clips are the timeline; what changes there changes the film.
    await tapOn(t, find.text('Change what is inside'));
    expect([for (final c in s.clips) c.id], before);
    expect(find.text('Inside a combined clip'), findsOne);
    final whole = s.duration;
    s.edit('trim', {'clip': before.first, 'end': timeOf(1)});
    await pump(t);
    await tapOn(t, find.text('Back to the film'));
    expect(s.clips.length, 1);
    expect(s.duration, whole - timeOf(1));
    expect(s.inside, isNull);
    s.undo();
    s.selected = s.clips.first.id;
    await pump(t);
    s.seek(timeOf(1));
    s.splitHere();
    expect(s.clips.length, 2);
    s.run('undo');
    s.poll();
    s.selected = s.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Picture'));
    await tapOn(t, find.text('Take it apart'));
    expect([for (final c in s.clips) c.id], before);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: make-up, and a text to read out that moves', (t) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Face'));
    await t.ensureVisible(dialOf('Lipstick'));
    await t.drag(dialOf('Lipstick'), const Offset(60, 0));
    await pump(t);
    expect((s.clip!.props['makeup'] as List)[0], greaterThan(0));
    await tapOn(t, find.bySemanticsLabel(RegExp('Colour ')));
    expect(s.clip!.props['makeup_colors'][0], isNot([0.72, 0.1, 0.2]));
    await tapOn(t, find.text('Reset'));
    expect(s.clip!.props['makeup'], everyElement(0));

    s.edit('script', {'text': 'One two three four five. ' * 30});
    await t.pumpWidget(
      MaterialApp(home: Scaffold(body: Prompter(s.project!['script']))),
    );
    double top() => t.getTopLeft(find.textContaining('One two')).dy;
    final before = top();
    await t.pump(const Duration(seconds: 1));
    await t.pump(const Duration(seconds: 5));
    final slow = before - top();
    expect(slow, greaterThan(20));
    for (var i = 0; i < 13; i++) {
      await t.tap(find.text('Faster'));
    }
    await t.pump();
    final then = top();
    await t.pump(const Duration(seconds: 5));
    expect(then - top(), greaterThan(slow * 1.4));
    // The same beside the microphone's level, on a phone held sideways.
    t.view.physicalSize = const Size(740, 360);
    await t.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) =>
              Btn('Go', onTap: () => showRecorder(context, s)),
        ),
      ),
    );
    await t.tap(find.text('Go'));
    await t.pump(const Duration(seconds: 1));
    expect(find.text('Recording'), findsOne);
    expect(find.byType(Prompter), findsOne);
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: faces, turning, languages and HDR', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Filters').first);
    await tapOn(t, find.text('Face'));
    await t.drag(dialOf('Bigger eyes'), const Offset(40, 0));
    await pump(t);
    expect((s.clip!.props['face'] as List)[1], greaterThan(0));
    await t.ensureVisible(find.text('Reset'));
    await tapOn(t, find.text('Reset'));
    expect(s.clip!.props['face'], everyElement(0));

    // A language that needs its file asks for it; a wrong file is refused.
    await tapOn(t, find.text('Captions'));
    if ((s.options['more_speech'] as List).contains('ml')) {
      spoken.value = 'ml';
      await pump(t);
      expect(find.textContaining('clipcraft-captions-ml.bin'), findsOne);
      s.addLanguage('${dir.path}/one.mp4');
      await until(t, () => !s.adding.value);
      expect(s.adding.value, isFalse);
      expect(find.textContaining('clipcraft-captions-ml.bin'), findsOne);
      spoken.value = '';
      await pump(t);
      expect(find.textContaining('Write captions'), findsOne);
    }

    await tapOn(t, find.text('Export'));
    // Windows cannot make it, so it must not be offered there.
    expect(s.options['hdr'], !Platform.isWindows);
    expect(find.text('HDR'), Platform.isWindows ? findsNothing : findsOne);
    if (!Platform.isWindows) await tapOn(t, find.text('HDR'));
    expect(find.text('Export video'), findsOne);
    await tapOn(t, tip('Close'));
    expect(t.takeException(), isNull);
  });

  testWidgets('desktop: bodies, translating, bright light and the screen', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    // Not tried when the computer has no screen to record.
    if (s.options['screen'] == true) {
      expect(find.text('Record the screen'), findsOne);
    }
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Filters').first);
    await tapOn(t, find.text('Body'));
    await t.drag(dialOf('Slimmer waist'), const Offset(40, 0));
    await pump(t);
    expect((s.clip!.props['body'] as List)[0], greaterThan(0));
    await tapOn(t, find.text('Reset'));
    expect(s.clip!.props['body'], everyElement(0));

    // Translating asks for its file, and appears only when there are captions.
    await tapOn(t, find.text('Captions'));
    expect(find.text('Translate'), findsNothing);
    s.edit('add_captions', {
      'items': [
        {'start': 0, 'end': timeOf(1), 'text': 'Good morning'},
      ],
      'style': captionStyle,
    });
    await pump(t);
    expect(find.text('Translate'), findsOne);
    expect(find.textContaining('clipcraft-translation.bin'), findsOne);
    expect(find.text('Translate these captions'), findsNothing);

    s.selected = null;
    await pump(t);
    final toggle = find.text('Show light brighter than white');
    await tapOn(t, toggle);
    expect(s.dim.value, isTrue);
    await tapOn(t, toggle);
    expect(s.dim.value, isFalse);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: taking the only clip out ends selecting several', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final id = s.tracks.first.clips.first.id;
    s.selected = id;
    await pump(t);
    await tapOn(t, find.text('Select more'));
    expect(s.picking.value, isTrue);
    s.toggle(id);
    await pump(t);
    expect(s.selected, isNull);
    expect(s.picking.value, isFalse);
    expect(find.text('Audio'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: copy and paste, and text that bends and glows', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Text'));
    await tapOn(t, find.text('Neon'));
    await tapOn(t, tip('Done'));
    expect(s.clip!.text!['glow'], greaterThan(0));
    await tapOn(t, find.text('Copy'));
    await tapOn(t, find.text('Paste'));
    expect(s.clips.where((c) => c.text != null).length, 2);
    await tapOn(t, find.text('Select more'));
    s.toggle(s.tracks.first.clips.first.id);
    await pump(t);
    await tapOn(t, find.text('Delete'));
    expect(s.clips.length, 2);
    expect(s.picking.value, isFalse);
    s.undo();
    s.selected = s.clips.last.id;
    await pump(t);
    await tapOn(t, find.text('Text').last);
    await t.ensureVisible(dialOf('Bend'));
    await t.drag(dialOf('Bend'), const Offset(40, 0));
    await pump(t);
    expect(s.clip!.text!['bend'], greaterThan(0));
    await tapOn(t, find.text('Fade to a second colour'));
    await t.ensureVisible(find.text('Second colour'));
    expect((s.clip!.text!['color2'] as List)[3], 1);
    expect(t.takeException(), isNull);
  });

  for (final (name, size) in [
    ('desktop', const Size(1440, 900)),
    ('phone', const Size(360, 740)),
  ]) {
    testWidgets('$name: things are painted away and corners pinned', (t) async {
      await start(t, size);
      await tapOn(t, find.text('Start empty'));
      await importClips(t);
      s.selected = s.tracks.first.clips.first.id;
      await pump(t);
      final clip = s.clip!.id;
      await tapOn(t, find.text('Remove'));
      await tapOn(t, find.text('Paint over something'));
      expect(s.painting.value, clip);
      final box = t.getRect(find.byType(Preview));
      final pic = Alignment.center.inscribe(
        applyBoxFit(
          BoxFit.contain,
          Size(s.width.toDouble(), s.height.toDouble()),
          box.size,
        ).destination,
        box,
      );
      Offset at(double x, double y) =>
          pic.topLeft + Offset(x * pic.width, y * pic.height);
      await t.dragFrom(at(0.4, 0.5), at(0.6, 0.5) - at(0.4, 0.5));
      await pump(t);
      await t.tapAt(at(0.7, 0.4));
      await pump(t);
      expect(s.painted.value.length, 2);
      expect(s.painted.value.last.$2.single.dx, closeTo(0.2, 0.01));
      await tapOn(t, find.text('Undo line'));
      expect(s.painted.value.length, 1);
      await tapOn(t, find.textContaining('Remove it').last);
      expect(s.painting.value, isNull);
      expect(s.clip!.props['erase'], hasLength(1));
      await until(t, () => s.studying.value == null);
      expect(s.status.value.errors, isEmpty);
      await tapOn(t, find.text('Bring everything back'));
      expect(s.clip!.props['erase'], isEmpty);
      if (name == 'phone') await tapOn(t, tip('Done'));

      await tapOn(t, find.text('Picture'));
      await tapOn(t, find.text('Move the corners'));
      expect(s.pinning.value, clip);
      // Known once the clip has been drawn, which takes a while on a slow machine.
      await until(t, () => s.bounds.value.any((b) => b['id'] == clip));
      final b = s.bounds.value.firstWhere((b) => b['id'] == clip);
      double n(String k) => (b[k] as num).toDouble();
      final corner = Offset(n('x') + n('w') / 2, n('y') - n('h') / 2);
      await t.dragFrom(
        at(corner.dx, corner.dy) + const Offset(-4, 4),
        Offset(-pic.width * 0.2, pic.height * 0.1),
      );
      await until(t, () => (s.clip!.props['pin'] as List).isNotEmpty);
      final pin = s.clip!.props['pin'] as List;
      expect(pin[1][0], lessThan(0.9));
      expect(pin[0], [-1, -1]);
      // It would fold over: held back instead of refused.
      expect(s.status.value.errors, isEmpty);
      await tapOn(t, find.text('Done').last);
      expect(s.pinning.value, isNull);
      await tapOn(t, find.text('Straighten'));
      expect(s.clip!.props['pin'], isEmpty);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('phone: colours by themselves, moving stickers, a first cut', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = s.tracks.first.clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Adjust'));
    await tapOn(t, find.text('Improve automatically'));
    await until(t, () => !s.colouring.value);
    expect(s.clip!.props['curves'][0], isNot(Tones.straight));
    await tapOn(t, find.text('Match another clip'));
    await tapOn(t, find.textContaining('At 0').last);
    await until(t, () => !s.colouring.value);
    expect(t.takeException(), isNull);
    await tapOn(t, tip('Done'));
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Stickers'));
    await tapOn(t, find.text('Moving'));
    await tapOn(t, find.text('Beating heart'));
    expect(s.clip!.shape!['shape'], 'beating_heart');
    final files = [for (final a in s.assets.values) a.path];
    s.close();
    s.draft('First', (1080, 1920), files, music: 'neon', seconds: 5);
    expect(s.drafting.value, isTrue);
    await until(t, () => !s.drafting.value);
    expect(s.isOpen, isTrue);
    expect(s.tracks.first.clips.length, greaterThanOrEqualTo(files.length));
    expect(s.tracks.last.kind, 'audio');
  });

  for (final (name, size) in [
    ('desktop', const Size(1440, 900)),
    ('phone', const Size(360, 740)),
  ]) {
    testWidgets('$name: a layer with a mask drawn on the picture', (t) async {
      await start(t, size);
      await tapOn(t, find.text('Start empty'));
      await importClips(t);
      await tapOn(t, find.text('Effects'));
      await tapOn(t, find.text('Add a layer over the film'));
      final layer = s.clip!;
      expect(layer.isLayer, isTrue);
      await tapOn(t, find.text('Hexagons'));
      expect(s.clip!.props['effect'], 'hexagons');
      expect(s.tracks.first.clips.first.props['effect'], 'none');
      if (name == 'phone') await tapOn(t, tip('Done'));

      await tapOn(t, find.text('Mask'));
      await tapOn(t, find.text('Draw a shape'));
      expect(s.drawing.value, layer.id);
      final box = t.getRect(find.byType(Preview));
      final pic = Alignment.center.inscribe(
        applyBoxFit(
          BoxFit.contain,
          Size(s.width.toDouble(), s.height.toDouble()),
          box.size,
        ).destination,
        box,
      );
      Offset at(double x, double y) =>
          pic.topLeft + Offset(x * pic.width, y * pic.height);
      for (final (x, y) in [(0.5, 0.5), (0.9, 0.5), (0.9, 0.8), (0.3, 0.9)]) {
        await t.tapAt(at(x, y));
        await pump(t);
      }
      expect(s.outline.value.length, 4);
      // Tapped, a corner goes; dragged, it moves.
      await t.tapAt(at(0.3, 0.9));
      await pump(t);
      expect(s.outline.value.length, 3);
      await t.dragFrom(at(0.9, 0.8), at(0.5, 0.8) - at(0.9, 0.8));
      await pump(t);
      expect(s.outline.value.last.dx, closeTo(0, 0.05));
      await tapOn(t, find.text('Done').last);
      expect(s.drawing.value, isNull);
      var p = s.clip!.props;
      expect(p['mask'], 'drawn');
      expect(p['x'], closeTo(0.2, 0.02));
      expect(p['y'], closeTo(0.15, 0.02));

      // Drawn again it starts where it is seen; cancelled, nothing has changed.
      final was = '${s.clip!.j}';
      await tapOn(t, find.text('Change the drawing'));
      expect(s.outline.value.first.dx, closeTo(0, 0.05));
      expect(s.outline.value.first.dy, closeTo(0, 0.05));
      expect(s.clip!.props['mask'], 'none');
      await tapOn(t, find.text('Cancel'));
      expect('${s.clip!.j}', was);
      // Drawing is one step to take back.
      s.undo();
      s.undo();
      expect(s.clip!.props['mask'], 'none');
      expect(s.clip!.props['effect'], 'hexagons');
    });
  }

  test('a line drawn freely becomes few corners', () {
    final round = [
      for (var i = 0; i <= 200; i++)
        Offset.fromDirection(i / 200 * 2 * 3.14159, 0.7),
    ];
    final l = fewer(round, 32);
    expect(l.length, inInclusiveRange(12, 32));
    for (final p in round) {
      final off = [
        for (var i = 0; i < l.length; i++)
          distanceToLine(p, l[i], l[(i + 1) % l.length]),
      ].reduce((a, b) => a < b ? a : b);
      expect(off, lessThan(0.06));
    }
  });

  test('neighbouring words are cut as one, up to the next word', () {
    Cue w(double a, double b, String t) => Cue(timeOf(a), timeOf(b), t);
    final words = [
      w(0, 0.4, 'So'),
      w(0.35, 0.6, 'um,'),
      w(0.6, 0.9, 'uh'),
      w(1.0, 1.4, 'hello'),
      w(1.5, 1.8, 'there'),
      w(3.0, 3.4, 'you'),
    ];
    expect(
      [
        for (final (i, x) in words.indexed)
          if (WordCutter.isFiller(x.text)) i,
      ],
      [1, 2],
    );
    expect(WordCutter.isFiller('her'), isFalse);
    expect(WordCutter.isFiller('am'), isFalse);
    expect(WordCutter.spans(words, {1, 2, 4}), [
      [timeOf(0.4), timeOf(1.0)],
      [timeOf(1.5), timeOf(1.8)],
    ]);
    expect(WordCutter.spans(words, {0, 5}), [
      [0, timeOf(0.35)],
      [timeOf(3.0), timeOf(3.4)],
    ]);
  });

  testWidgets('words cut a clip, and joined clips are selected as one', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final [a, b] = s.tracks.first.clips;
    s.heardWords(a, [
      Cue(0, timeOf(0.5), 'Hello'),
      Cue(timeOf(0.5), timeOf(1), 'um'),
      Cue(timeOf(1), timeOf(1.9), 'world'),
    ]);
    await pump(t);
    await tapOn(t, find.textContaining('Mark “um”'));
    await tapOn(t, find.text('Cut out'));
    expect(find.text('Cut by its words'), findsNothing);
    expect(s.tracks.first.clips.length, 3);
    expect(secondsOf(s.duration), closeTo(3.5, 0.05));
    s.undo();

    s.selected = a.id;
    s.toggle(b.id);
    await pump(t);
    await tapOn(t, find.textContaining('Join them'));
    s.selected = null;
    s.selected = b.id;
    await pump(t);
    expect(s.selection.length, 2);
    await tapOn(t, find.text('Select only one'));
    expect(s.selection.length, 1);
    s.setProp(s.clip!, 'opacity', 0.5);
    expect(s.selection.length, 1, reason: 'an edit must not select more');
    s.selected = a.id;
    s.part();
    s.selected = a.id;
    expect(s.selection.length, 1);

    // Colour changes over time.
    s.seek(0);
    s.toggleKey(s.clip!, 'brightness');
    s.seek(timeOf(1));
    s.setProp(s.clip!, 'brightness', 0.5);
    expect(s.clip!.keys('brightness').length, 2);
  });

  testWidgets('a project saved as one file opens again', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final id = s.project!['id'], file = '${dir.path}/film.clipcraft';
    s.run('pack', {'path': file});
    s.packing.value = 0;
    await until(t, () => s.packing.value == null);
    expect(File(file).lengthSync(), greaterThan(1000));
    // From the start page, as with the button there.
    await tapOn(t, tip('Back to projects'));
    s.run('unpack', {'path': file});
    s.making.value = true;
    await until(t, () => s.isOpen);
    expect(s.project!['id'], isNot(id));
    expect(s.tracks.first.clips.length, 2);
    expect(s.missing, isEmpty);
  });

  testWidgets('own curves, charts, a cover, and several exports at once', (
    t,
  ) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final c = s.tracks.first.clips.first;
    s.selected = c.id;
    s.edit('key', {'clip': c.id, 'prop': 'scale', 'at': 0, 'value': 0.5});
    s.edit('key', {'clip': c.id, 'prop': 'scale', 'at': flicks, 'value': 1.0});
    s.edit('ease', {
      'clip': c.id,
      'at': 0,
      'ease': {
        'own': [0.3, 1.5, 0.6, 1],
      },
    });
    Clip now() => s.clips.firstWhere((x) => x.id == c.id);
    expect(now().easeAt(0), 'own');
    expect(now().propAt('scale', flicks ~/ 2), greaterThan(1.0));
    s.seek(flicks ~/ 4);
    await pump(t);
    await tapOn(t, find.text('Motion'));
    expect(find.byType(HandleEditor), findsOneWidget);
    await t.ensureVisible(find.byType(HandleEditor));
    await pump(t);
    final before = handlesOf(now().keyBefore(0));
    final box = t.getRect(find.byType(HandleEditor));
    // The second handle is at (0.6, 1).
    final at = Offset(
      box.left + 14 + 0.6 * (box.width - 28),
      box.bottom - 14 - 0.75 * (box.height - 28),
    );
    await t.dragFrom(at, const Offset(20, 30));
    await pump(t);
    final after = handlesOf(now().keyBefore(0));
    expect(after.sublist(0, 2), before.sublist(0, 2));
    expect(after[2], greaterThan(0.62));
    expect(after[3], lessThan(1));
    await tapOn(t, find.text('Wind up'));
    expect(handlesOf(now().keyBefore(0))[1], -0.5);

    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Adjust'));
    await tapOn(t, find.text('Show colour charts'));
    await until(t, () => s.scopes.value != null);
    await pump(t);
    expect(find.text('Hues'), findsOneWidget);
    await tapOn(t, find.text('Show colour charts'));
    expect(s.scopes.value, isNull);

    s.seek(3 * flicks);
    s.edit('cover', {'at': 3 * flicks});
    expect(s.project!['cover'], 3 * flicks);
    s.edit('rename', {'name': 'Same name'});
    s.close();
    await pump(t);

    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.edit('rename', {'name': 'Same name'});
    s.close();
    await pump(t);
    await tapOn(t, find.text('Export several'));
    expect(find.text('Same name, 0:04'), findsNWidgets(2));
    await t.tap(find.byTooltip('Close'));
    await pump(t);
    final two = [
      for (final p in (s.run('projects') as List).cast<Map>())
        if (p['name'] == 'Same name') p['id'] as String,
    ];
    s.exportSeveral([
      for (final (i, id) in [...two, '0' * 32].indexed)
        (
          id: id,
          name: 'film $i',
          settings: {
            'path': '${dir.path}/several$i.mp4',
            'short': 180,
            'fps': 30,
            'quality': 'small',
            'codec': 'h264',
          },
        ),
    ]);
    await until(t, () => s.exportPhase.value != ExportPhase.running);
    expect(s.exportPhase.value, ExportPhase.done, reason: s.exportNote);
    expect(File('${dir.path}/several0.mp4').lengthSync(), greaterThan(1000));
    expect(File('${dir.path}/several1.mp4').lengthSync(), greaterThan(1000));
    expect(s.exportNote, contains('Not made:\nfilm 2'));
    s.exportPhase.value = ExportPhase.idle;
  });

  testWidgets('phone: corners, outlines, sides, slipping and motion blur', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final id = s.tracks.first.clips.first.id;
    s.selected = id;
    await pump(t);
    Future<void> drag(String label, [double by = 60]) async {
      await t.ensureVisible(dialOf(label));
      await pump(t);
      await t.drag(dialOf(label), Offset(by, 0));
      await pump(t);
    }

    double now(String prop) => s.clip!.prop(prop);
    await tapOn(t, find.text('Picture'));
    expect(find.text('Outline colour'), findsNothing);
    for (final (label, prop) in [
      ('Round corners', 'round'),
      ('Outline', 'outline'),
      ('Shadow', 'shade'),
    ]) {
      await drag(label);
      expect(now(prop), greaterThan(0), reason: label);
    }
    expect(find.text('Outline colour'), findsOneWidget);
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Sound'));
    await drag('Left or right', -60);
    expect(now('pan'), lessThan(0));
    expect(find.textContaining('Left '), findsWidgets);
    await tapOn(t, find.text('Hear only this track'));
    expect(s.tracks.first.solo, isTrue);
    await tapOn(t, find.text('Hear only this track'));
    expect(s.tracks.first.solo, isFalse);
    await tapOn(t, tip('Done'));

    await tapOn(t, find.text('Motion'));
    await drag('Motion blur');
    expect(now('motion_blur'), greaterThan(0));
    await tapOn(t, tip('Done'));

    // Nothing to choose from while the whole file is shown.
    await tapOn(t, find.text('Speed'));
    expect(find.text('Begins in the file at'), findsNothing);
    s.edit('trim', {'clip': id, 'end': flicks});
    await pump(t);
    final (start_, length) = (s.clip!.start, s.clip!.duration);
    await drag('Begins in the file at', 300);
    expect(s.clip!.sourceTime(start_), greaterThan(flicks ~/ 2));
    expect((s.clip!.start, s.clip!.duration), (start_, length));
    s.undo();
    expect(s.clip!.sourceTime(start_), 0);
    expect(t.takeException(), isNull);
  });

  testWidgets('every export format offers what it needs', (t) async {
    for (final size in [const Size(360, 740), const Size(1440, 900)]) {
      await start(t, size);
      await tapOn(t, find.text('Start empty'));
      await importClips(t);
      await tapOn(t, find.text('Export'));
      for (final (format, button, rate, resolution) in [
        ('GIF', 'Export GIF', 'Pictures a second', true),
        ('Sound', 'Export sound', '', false),
        if (s.options['clear'] == true)
          ('Transparent', 'Export video', 'Frame rate', true),
        ('Picture', 'Export picture', '', true),
        ('Video', 'Export video', 'Frame rate', true),
      ]) {
        await tapOn(t, find.text(format).last);
        expect(find.text(button), findsOneWidget);
        expect(find.text('Resolution').evaluate().isNotEmpty, resolution);
        if (rate.isNotEmpty) expect(find.text(rate), findsOneWidget);
        expect(
          find.text('What to export').evaluate().isNotEmpty,
          format != 'Picture',
        );
        // How ProRes looks is fixed.
        if (format == 'Transparent') expect(find.text('Quality'), findsNothing);
        if (format == 'Picture') {
          expect(find.text('Leave out the background'), findsOneWidget);
        }
        if (format == 'Video') {
          await tapOn(t, find.text('Own'));
          expect(find.textContaining('about 7 MB'), findsOneWidget);
          await tapOn(t, find.text('A part'));
          expect(find.byType(RangeSlider), findsOneWidget);
        }
      }
      await tapOn(t, tip('Close'));
    }
  });

  testWidgets('a first cut asks for music and length', (t) async {
    await start(t, const Size(360, 740));
    await t.pumpWidget(MaterialApp(home: Scaffold(body: DraftDialog(s, 3))));
    await pump(t);
    await tapOn(t, tip('Music'));
    await tapOn(t, find.text('No music, keep the sound').last);
    await tapOn(t, find.text('1 min'));
    expect(find.text('No music, keep the sound'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('templates, settings and recently deleted', (t) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Quick cuts'));
    expect(find.text('Choose files').last, findsOneWidget);
    await tapOn(t, find.text('Cancel'));
    final all = s.run('templates') as List;
    s.useTemplate(all.first['id'], 'Mine', ['${dir.path}/one.mp4']);
    await until(t, () => s.isOpen);
    expect(s.name, 'Mine');
    expect(s.tracks.first.clips.length, 8);
    s.run('save_template', {'name': 'My look'});
    await tapOn(t, tip('Back to projects'));
    await tapOn(t, find.text('My look'));
    await tapOn(t, find.text('Cancel'));
    await tapOn(t, tip('Delete My look'));
    await tapOn(t, find.text('Delete template'));
    expect(find.text('My look'), findsNothing);

    await tapOn(t, tip('Settings'));
    await tapOn(t, find.text('360p'));
    expect(s.previewQuality.value, 360);
    await tapOn(t, find.text('Clear previews and light copies'));
    await tapOn(t, find.text('Close'));
    s.setQuality(0);

    await tapOn(t, tip('Delete Mine'));
    await tapOn(t, find.text('Delete project'));
    expect(find.text('Mine'), findsNothing);
    await tapOn(t, find.text('Recently deleted'));
    await tapOn(t, find.text('Restore'));
    await tapOn(t, tip('Close'));
    expect(find.text('Mine'), findsOneWidget);
    await tapOn(t, tip('Delete Mine'));
    await tapOn(t, find.text('Delete project'));
    await tapOn(t, find.text('Recently deleted'));
    await tapOn(t, find.text('Delete for good'));
    await tapOn(t, find.text('Really delete?'));
    expect(s.run('deleted'), isEmpty);
    await tapOn(t, tip('Close'));
  });

  testWidgets('keys and the language of the menus can be chosen', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, tip('Settings'));
    await tapOn(t, find.text('Keyboard shortcuts'));
    // A key that is taken is refused.
    await tapOn(t, find.text('S  ·  Ctrl+B'));
    await t.sendKeyEvent(LogicalKeyboardKey.keyM);
    await pump(t);
    expect(find.textContaining('Choose another key'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.keyK);
    await pump(t);
    expect(s.run('settings')['keys'], {'split': 'K'});
    await tapOn(t, find.text('Close'));
    await tapOn(t, find.text('हिन्दी'));
    expect(find.text('खाली शुरू करें'), findsOneWidget);
    expect(s.run('settings')['language'], 'hi');
    await tapOn(t, find.text('खाली शुरू करें'));
    await importClips(t);
    expect(tip('यहीं से काटें (K)'), findsOneWidget);
    s.seek(flicks);
    s.selected = null;
    await t.sendKeyEvent(LogicalKeyboardKey.keyS);
    await pump(t);
    expect(s.tracks.first.clips.length, 2);
    await t.sendKeyEvent(LogicalKeyboardKey.keyK);
    await pump(t);
    expect(s.tracks.first.clips.length, 3);
    s
      ..setLanguage('')
      ..setKeys(const {});
    await pump(t);
    expect(find.text('Export'), findsWidgets);
  });

  testWidgets('phone: picking a colour, coloured words, find and replace', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final id = s.tracks.first.clips.first.id;
    s.selected = id;
    await pump(t);
    await tapOn(t, find.text('Background'));
    await tapOn(t, find.text('Remove one colour'));
    await t.ensureVisible(find.text('Pick it in the picture'));
    await tapOn(t, find.text('Pick it in the picture'));
    expect(s.choosing.value, id);
    await t.tapAt(t.getCenter(find.byType(Preview)));
    await pump(t);
    expect(s.choosing.value, isNull);
    for (var i = 0; i < 100 && s.colouring.value; i++) {
      await t.runAsync(() => Future.delayed(const Duration(milliseconds: 100)));
      await pump(t);
    }
    expect(s.find(id)!.props['chroma_color'], isNot([0.0, 1.0, 0.0]));
    await tapOn(t, tip('Done'));

    s.edit('add_captions', {
      'items': [
        {'start': 0, 'end': flicks, 'text': 'Hello *there*'},
      ],
    });
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Captions'));
    Future<void> write(String hint, String text) async {
      final field = find.widgetWithText(TextField, hint);
      await t.ensureVisible(field);
      await t.enterText(field, text);
      await pump(t);
    }

    await write('Words to find', 'hello');
    await write('Words to write instead', 'Bye');
    await t.ensureVisible(find.text('Replace in all captions'));
    await tapOn(t, find.text('Replace in all captions'));
    Clip line() => s.clips.firstWhere((c) => c.text != null);
    expect(line().words, 'Bye *there*');
    await tapOn(t, tip('Done'));

    s.selected = line().id;
    await pump(t);
    await tapOn(t, find.text('Text'));
    await t.ensureVisible(find.text('Single words in another colour'));
    await tapOn(t, find.text('Single words in another colour'));
    expect(line().words, 'Bye there');
    expect(find.text('Their colour'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a cut moves, a colour is picked, and words change', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final first = s.tracks.first.clips.first;
    s.edit('split', {'clip': first.id, 'at': first.duration ~/ 2});
    final next = s.tracks.first.clips[1];
    s.selected = next.id;
    await pump(t);
    final cut = next.start, end = next.end;
    await tapOn(t, find.text('Speed'));
    await t.ensureVisible(find.text('+10'));
    await tapOn(t, find.text('+10'));
    expect(s.clip!.start, cut + 10 * s.frame);
    expect((s.find(first.id)!.end, s.clip!.end), (s.clip!.start, end));

    s.edit('props', {
      'clip': next.id,
      'patch': {'chroma': true},
    });
    s.startPicking(s.clip!);
    s.pickColour(Offset.zero);
    expect(s.choosing.value, isNull);
    for (var i = 0; i < 100 && s.colouring.value; i++) {
      await t.runAsync(() => Future.delayed(const Duration(milliseconds: 100)));
      await pump(t);
    }
    expect(s.clip!.props['chroma_color'], isNot([0.0, 1.0, 0.0]));

    s.edit('add_captions', {
      'items': [
        for (final (i, x) in ['one *two*', 'Two three'].indexed)
          {'start': i * flicks, 'end': (i + 1) * flicks, 'text': x},
      ],
    });
    final id = s.tracks
        .firstWhere((x) => x.clips.any((c) => c.text != null))
        .id;
    s.edit('reword', {'track': id, 'find': 'two', 'with': '2'});
    final lines = s.tracks.firstWhere((x) => x.id == id).clips;
    expect([for (final c in lines) c.words], ['one *2*', '2 three']);
    s.edit('style', {
      'clip': lines.first.id,
      'patch': {
        'accent': [1.0, 0.0, 0.0, 1.0],
      },
    });
    expect(s.find(lines.first.id)!.words, 'one 2');
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: wheels, a filled shape, tracks and split screens', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final first = s.tracks.first.clips.first;
    s.edit('split', {'clip': first.id, 'at': first.duration ~/ 2});
    s.selected = first.id;
    await pump(t);
    await tapOn(t, find.text('Filters'));
    await tapOn(t, find.text('Adjust'));
    await t.ensureVisible(find.byType(Wheels));
    await pump(t);
    final pad = find.descendant(
      of: find.byType(Wheels),
      matching: find.byWidgetPredicate(
        (w) => w is CustomPaint && w.size == const Size.square(180),
      ),
    );
    await t.ensureVisible(pad);
    await pump(t);
    await t.tapAt(t.getCenter(pad) + const Offset(40, 0));
    await pump(t);
    List wheel(int i) => (s.find(first.id)!.props['wheels'] as List)[i];
    expect(wheel(0)[0], closeTo(40 / 78, 0.01));
    await t.ensureVisible(find.text('No colour here'));
    await tapOn(t, find.text('No colour here'));
    expect(wheel(0), [0, 0, 0]);
    await tapOn(t, tip('Done'));

    // Two tracks above the film change places, and one of them cuts it out.
    for (final x in ['heart', 'star']) {
      s.edit('add_shape', {
        'at': 0,
        'shape': x,
        'color': [1.0, 0.0, 0.0, 1.0],
      });
    }
    final top = s.tracks[2].id;
    s.selected = s.tracks[2].clips.first.id;
    await pump(t);
    await tapOn(t, find.text('Picture'));
    await t.ensureVisible(find.text('Track back'));
    await tapOn(t, find.text('Track back'));
    expect(s.tracks[1].id, top);
    s.edit('props', {
      'clip': s.selected!,
      'patch': {'blend': 'inside'},
    });
    await pump(t);
    expect(find.textContaining('stays only inside'), findsOneWidget);
    await tapOn(t, tip('Done'));
    s.edit('delete', {
      'clips': [for (final x in s.tracks.skip(1)) x.clips.first.id],
    });

    s.selected = first.id;
    s.toggle(s.tracks.first.clips[1].id);
    await pump(t);
    await tapOn(t, find.text('Split screen'));
    await t.ensureVisible(find.text('Side by side'));
    await tapOn(t, find.text('Side by side'));
    expect(s.tracks.length, 2);
    expect(s.tracks[1].clips.single.start, s.tracks[0].clips.first.start);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: songs and stickers are searched and added', (t) async {
    final sites = _Sites();
    s.online = sites;
    addTearDown(() => s.online = Online());
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    s.selected = null;
    s.seek(0);
    await pump(t);
    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Songs'));
    expect(sites.searches, 0);
    await t.enterText(find.byType(TextField).first, 'offline');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pump(t);
    await tapOn(t, tip('Search'));
    expect(find.text('Could not connect.'), findsOneWidget);
    await t.enterText(find.byType(TextField).first, 'calm');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pump(t);
    expect(find.textContaining('1:05 · Someone · CC BY 4.0'), findsOneWidget);
    await tapOn(t, find.text('More'));
    expect(find.text('Calm 2'), findsOneWidget);
    expect(find.text('More'), findsNothing);
    var before = s.clips.length;
    await tapOn(t, tip('Add Calm 1'));
    await until(t, () => s.clips.length > before);
    expect(creditsOf(s), ['"Calm" by Someone, CC BY 4.0']);
    await tapOn(t, tip('Done'));

    s.selected = null;
    await pump(t);
    await t.runAsync(() => sites.setKey('giphy', null));
    // Nobody is asked for a key: without one there is no GIPHY.
    await tapOn(t, find.text('Stickers'));
    expect(find.text('Make your own'), findsOneWidget);
    expect(find.text('GIPHY'), findsNothing);
    await tapOn(t, tip('Done'));
    await t.runAsync(() => sites.setKey('giphy', 'abcdefgh12345678'));
    await tapOn(t, find.text('Stickers'));
    await until(t, () => find.text('GIPHY').evaluate().isNotEmpty);
    await tapOn(t, find.text('GIPHY'));
    await until(t, () => find.byType(MovingPicture).evaluate().isNotEmpty);
    expect(find.text('Powered by GIPHY'), findsOneWidget);
    before = s.clips.length;
    await tapOn(t, find.byType(MovingPicture));
    await until(t, () => s.clips.length > before);
    final gif = s.clip!;
    expect(s.assetOf(gif)!.repeats, isTrue);
    expect((s.trackOf(gif).kind, gif.start), ('overlay', 0));
    expect(gif.duration, greaterThanOrEqualTo(3 * flicks));
    expect(gif.props['scale'], 0.5);
    expect(creditsOf(s), hasLength(2));
    await tapOn(t, tip('Done'));
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: favourites are found again', (t) async {
    final sites = _Sites();
    s.online = sites;
    addTearDown(() => s.online = Online());
    await t.runAsync(() => sites.setKey('giphy', 'abcdefgh12345678'));
    await start(t, const Size(360, 740));
    s.create('Kept', 1920, 1080);
    await pump(t);
    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Songs'));
    await t.enterText(find.byType(TextField).first, 'calm');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pump(t);
    await tapOn(t, tip('Keep Calm 1'));
    await tapOn(t, find.text('Favourites'));
    expect(find.text('Calm 1'), findsOneWidget);
    await tapOn(t, tip('Forget Calm 1'));
    expect(find.text('Calm 1'), findsNothing);
    expect(find.textContaining('Tap the heart of a song'), findsOneWidget);
    await tapOn(t, tip('Done'));
    await tapOn(t, find.text('Stickers'));
    await until(t, () => find.text('GIPHY').evaluate().isNotEmpty);
    await tapOn(t, find.text('GIPHY'));
    await until(t, () => tip('Keep it').evaluate().isNotEmpty);
    await tapOn(t, tip('Keep it'));
    await tapOn(t, find.text('Favourites'));
    expect(tip('Forget it'), findsOneWidget);
    await until(t, () => File('${dir.path}/data/favourites.json').existsSync());
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: all projects are saved and brought back', (t) async {
    await start(t, const Size(360, 740));
    for (final p in s.projects()) {
      s.run('delete_project', {'id': p['id']});
    }
    for (final name in ['Trip: a/b', 'Beach', 'beach']) {
      s.create(name, 1920, 1080);
      if (name == 'Trip: a/b') await importClips(t);
      s.close();
    }
    await pump(t);
    final folder = Directory('${dir.path}/safe')..createSync();
    Future<void> open() async {
      unawaited(
        showDialog<void>(
          context: t.element(find.byType(Home)),
          builder: (_) => KeepDialog(s, choose: () async => folder.path),
        ),
      );
      await pump(t);
    }

    await open();
    await t.tap(find.text('Save all projects'));
    await until(t, () => find.text('Projects saved: 3').evaluate().isNotEmpty);
    final made = folder.listSync().single as Directory;
    expect(made.listSync(), hasLength(3));
    await tapOn(t, tip('Close'));

    // Those that are here are not chosen; one that is gone is.
    final trip = s.projects().firstWhere((p) => p['name'] == 'Trip: a/b');
    s.run('delete_project', {'id': trip['id']});
    File('${made.path}/broken.clipcraft').writeAsStringSync('nothing');
    await open();
    await t.tap(find.text('Bring back from a folder'));
    await until(t, () => find.text('Bring back').evaluate().isNotEmpty);
    await tapOn(t, find.text('Bring back'));
    await until(
      t,
      () => find.textContaining('Not done:').evaluate().isNotEmpty,
    );
    expect(find.textContaining('broken: '), findsOneWidget);
    expect(s.isOpen, isFalse);
    final back = s.projects().where((p) => p['name'] == 'Trip: a/b');
    expect(back, hasLength(1));
    await tapOn(t, tip('Close'));
    expect(s.open(back.single['id']), isTrue);
    expect(s.tracks.first.clips, hasLength(2));
    expect(s.missing, isEmpty);
    await pump(t);
    expect(t.takeException(), isNull);
  });

  testWidgets(
    'what other apps share, and coming back after the phone closed it',
    (t) async {
      await start(t, const Size(360, 740));
      final pages = t.state<NavigatorState>(find.byType(Navigator).first);
      await t.runAsync(() => receive(s, ['${dir.path}/one.mp4'], pages));
      await until(t, () => s.clips.length == 1);
      expect(s.name, 'one');
      final id = s.project!['id'];
      // Into the open project.
      unawaited(receive(s, ['${dir.path}/two.mp4'], pages));
      await until(t, () => find.text('To this project').evaluate().isNotEmpty);
      await tapOn(t, find.text('To this project'));
      await until(t, () => s.clips.length == 2);
      s.seek(flicks);
      final place = Place(dir.path)..keep(s);
      // A project file opens by itself, whatever it is called.
      final file = '${dir.path}/shared.bin';
      s.run('pack', {'path': file});
      s.packing.value = 0;
      await until(t, () => s.packing.value == null);
      await t.runAsync(() => receive(s, [file], pages));
      await until(t, () => s.isOpen);
      expect(s.project!['id'], isNot(id));
      expect(s.clips, hasLength(2));

      s.close();
      place.goBack(s);
      expect((s.project!['id'], s.playhead.value), (id, flicks));
      s.close();
      place.goBack(s);
      expect(s.isOpen, isFalse, reason: 'it is tried only once');
      File('${dir.path}/place.json').writeAsStringSync('{');
      place.goBack(s);
      await pump(t);
      expect(t.takeException(), isNull);
    },
  );

  testWidgets('phone: a report of problems, and how large a file gets', (
    t,
  ) async {
    await start(t, const Size(360, 740));
    final notes = Problems(dir.path)..note('A strange thing happened');
    showDialog<void>(
      context: t.element(find.byType(Home)),
      builder: (_) => ProblemDialog(s, problems: notes),
    );
    await until(
      t,
      () => find.textContaining('A strange thing').evaluate().isNotEmpty,
    );
    await tapOn(t, find.text('Clear'));
    await until(
      t,
      () => find.textContaining('A strange thing').evaluate().isEmpty,
    );
    await tapOn(t, find.text('Close'));
    s.create('Size', 1920, 1080);
    await importClips(t);
    await tapOn(t, find.text('Export'));
    await tapOn(t, find.text('Sound without loss'));
    // Four seconds of 2.3 megabits.
    expect(find.text('About 2 MB'), findsOneWidget);
    await tapOn(t, tip('Close'));
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: which gallery to choose from', (t) async {
    await start(t, const Size(360, 740));
    (Gallery?, String)? chosen;
    Future<void> open() async {
      final done = showModalBottomSheet<(Gallery?, String)>(
        context: t.element(find.byType(Home)),
        isScrollControlled: true,
        builder: (_) => GallerySheet([
          Gallery('', '', 'picker', '', Uint8List(0)),
          Gallery('x.gallery', 'x.Pick', 'pick', 'Gallery', Uint8List(0)),
        ]),
      );
      unawaited(done.then((v) => chosen = v));
      await pump(t);
      await pump(t);
    }

    await open();
    await tapOn(t, find.text('Videos'));
    await tapOn(t, find.text('Gallery'));
    await pump(t);
    expect((chosen!.$1!.app, chosen!.$2), ('x.gallery', 'video'));
    await open();
    expect(find.text('Photo picker of the phone'), findsOneWidget);
    await tapOn(t, find.text('Files'));
    await pump(t);
    expect(chosen, (null, 'both'));
    expect(t.takeException(), isNull);
  });

  testWidgets('a project reopens as it was and can be deleted', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    final name = s.name, saved = s.project.toString();
    await tapOn(t, tip('Back to projects'));
    expect(s.isOpen, isFalse);
    await tapOn(t, find.text(name));
    expect(s.project.toString(), saved);
    await tapOn(t, tip('Back to projects'));
    await tapOn(t, tip('Copy $name'));
    expect(find.text('$name (copy)'), findsOneWidget);
    await tapOn(t, tip('Delete $name'));
    await tapOn(t, find.text('Delete project'));
    expect(find.text(name), findsNothing);
  });

  testWidgets('phone: after an export, Back leaves it for good', (t) async {
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    for (final end in [ExportPhase.done, ExportPhase.failed]) {
      await tapOn(t, find.text('Export'));
      s.exportPhase.value = end;
      await pump(t);
      await t.binding.handlePopRoute();
      await pump(t);
      await t.pump(const Duration(seconds: 1));
      expect(s.exportPhase.value, ExportPhase.idle);
      await tapOn(t, find.text('Export'));
      expect(find.text('Export video'), findsOneWidget);
      await tapOn(t, tip('Close'));
      await t.pump(const Duration(seconds: 1));
    }
  });

  testWidgets('what the engine refuses leaves nothing to save', (t) async {
    await start(t, const Size(1440, 900));
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    await until(t, () => s.saved);
    expect(s.edit('split', {'clip': s.clips.first.id, 'at': 0}), isFalse);
    expect(s.saved, isTrue);
    expect(
      s.edit('delete', {
        'clips': [s.clips.first.id],
      }),
      isTrue,
    );
    expect(s.saved, isFalse);
    await until(t, () => s.saved);
    s.undo();
    expect(s.saved, isFalse);
    await until(t, () => s.saved);
  });

  testWidgets('what is shared waits for a recording', (t) async {
    await start(t, const Size(360, 740));
    for (final (on, off) in [
      (() => s.screen.value = 1, () => s.screen.value = null),
      (() => s.recording.value = (1, 0), () => s.recording.value = null),
    ]) {
      expect(s.isBusy, isFalse);
      on();
      expect(s.isBusy, isTrue);
      onArrived();
      await pump(t);
      expect(
        find.text('What you shared is added when the other work is finished'),
        findsOneWidget,
      );
      off();
      await pump(t);
      expect(s.isBusy, isFalse);
      await t.pump(const Duration(seconds: 5));
      await pump(t);
    }
  });

  testWidgets('phone: searching projects never hides them for good', (t) async {
    await start(t, const Size(360, 740));
    final made = [
      for (var i = 0; i < 7; i++)
        () {
          s.create('Search $i', 1920, 1080);
          final id = s.project!['id'] as String;
          s.close();
          return id;
        }(),
    ];
    await tapOn(t, find.text('Recently deleted'));
    await tapOn(t, tip('Close'));
    final field = find.descendant(
      of: find.byType(Home),
      matching: find.byType(TextField),
    );
    await t.ensureVisible(field);
    await t.enterText(field, 'nothing like it');
    await pump(t);
    expect(find.text('Nothing matches.'), findsOneWidget);
    await t.enterText(field, 'Search 0');
    await pump(t);
    // Fewer than are worth a search, yet the words still count.
    for (final p in s.projects()) {
      if (p['id'] != made.first) s.run('delete_project', {'id': p['id']});
    }
    await tapOn(t, find.text('Recently deleted'));
    await tapOn(t, tip('Close'));
    expect(field, findsOneWidget);
    await t.enterText(field, '');
    await pump(t);
    expect(find.text('Search 0'), findsOneWidget);
    expect(field, findsNothing);
  });

  testWidgets('phone: more songs come once, whatever is tapped', (t) async {
    final sites = _Slow();
    s.online = sites;
    addTearDown(() => s.online = Online());
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Songs'));
    await t.enterText(find.byType(TextField).first, 'calm');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pump(t);
    sites.waiting.removeLast().complete();
    await pump(t);
    await tapOn(t, tip('Keep Calm 1'));
    await tapOn(t, find.text('More'));
    // Looking at the favourites meanwhile does not ask for the same songs again.
    await tapOn(t, find.text('Favourites'));
    await tapOn(t, find.text('Free songs'));
    if (find.text('More').evaluate().isNotEmpty) {
      await tapOn(t, find.text('More'));
    }
    for (final w in sites.waiting) {
      w.complete();
    }
    await pump(t);
    await pump(t);
    expect(find.text('Calm 2'), findsOneWidget);
    await tapOn(t, tip('Forget Calm 1'));
    await t.runAsync(() => Future.delayed(const Duration(milliseconds: 100)));
    await pump(t);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: several are chosen at once and lie on the timeline', (
    t,
  ) async {
    final phone = _Phone();
    phonePictures = phone;
    addTearDown(() => phonePictures = null);
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    expect(find.text('Your video starts here'), findsOneWidget);
    await tapOn(t, find.text('Add videos and photos'));
    expect(find.byType(PicturePage), findsOneWidget);
    // Nothing is shown before the person allows it.
    expect(find.text('Camera'), findsNothing);
    await tapOn(t, find.text('Open the phone settings'));
    expect(phone.settings, 1);
    await tapOn(t, tip('Close'));
    phone.may = Access.all;
    await tapOn(t, find.text('Add videos and photos'));
    await pump(t);
    final add = find.textContaining(RegExp(r'^Add \d+$'));
    for (final x in ['two', 'one', 'ball']) {
      await tapOn(t, find.bySemanticsLabel(RegExp('\\b$x\\b')));
    }
    expect(find.text('Add 3'), findsOneWidget);
    await tapOn(t, add);
    await until(t, () => s.tracks.first.clips.length == 3);
    // In the order they were tapped, one after the other, as one step.
    expect(
      [for (final c in s.tracks.first.clips) s.assetOf(c)!.name],
      ['two.mp4', 'one.mp4', 'ball.gif'],
    );
    expect(find.text('Your video starts here'), findsNothing);
    s.run('undo');
    expect(s.engine.call('state')['project']['tracks'][0]['clips'], isEmpty);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: only the sound of a video is added', (t) async {
    await start(t, const Size(360, 740));
    s.create('Heard', 1920, 1080);
    s.import(['${dir.path}/one.mp4'], soundOnly: true, at: 0);
    await until(t, () => s.clips.isNotEmpty);
    expect(s.clips, hasLength(1));
    expect(s.trackOf(s.clips.single).kind, 'audio');
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: moods, and links to songs', (t) async {
    final sites = _Sites();
    s.online = sites;
    addTearDown(() => s.online = Online());
    await start(t, const Size(360, 740));
    await tapOn(t, find.text('Start empty'));
    await tapOn(t, find.text('Audio'));
    await tapOn(t, find.text('Songs'));
    await tapOn(t, find.text('Happy'));
    await until(t, () => find.text('Calm 1').evaluate().isNotEmpty);
    expect(sites.searches, 1);
    // A second time it is not searched for: searches are few.
    await tapOn(t, tip('Back to the moods'));
    await tapOn(t, find.text('Happy'));
    await until(t, () => find.text('Calm 1').evaluate().isNotEmpty);
    expect(sites.searches, 1);
    await t.enterText(find.byType(TextField).first, 'https://youtu.be/x');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pump(t);
    await until(t, () => find.text('That did not work').evaluate().isNotEmpty);
    expect(find.text('That is not the link of one video.'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: stickers of the app and of one\'s own', (t) async {
    await start(t, const Size(360, 740));
    s.create('Stuck', 1920, 1080);
    await importClips(t);
    s.selected = null;
    await pump(t);
    await tapOn(t, find.text('Stickers'));
    var before = s.clips.length;
    await tapOn(t, find.bySemanticsLabel('Heart'));
    await until(t, () => s.clips.length > before);
    expect(s.trackOf(s.clip!).kind, 'overlay');
    expect(s.clip!.props['scale'], 0.5);

    before = s.clips.length;
    await tapOn(t, find.text('Your words'));
    await t.enterText(find.byType(TextField).first, 'Hi! ../there');
    await pump(t);
    await tapOn(t, find.text('Add to film'));
    await until(t, () => s.clips.length > before);
    expect(s.assetOf(s.clip!)!.name, 'Hi there.png');
    await until(t, () => tip('Close').evaluate().isEmpty);

    before = s.clips.length;
    await tapOn(t, find.text('Draw your own'));
    await t.dragFrom(const Offset(80, 200), const Offset(120, 60));
    await pump(t);
    await tapOn(t, find.text('Add to film'));
    await until(t, () => s.clips.length > before);
    final second = find.bySemanticsLabel('My sticker 2');
    await until(t, () => second.evaluate().isNotEmpty);
    await tapOn(t, find.text('Delete some'));
    await tapOn(t, tip('Delete sticker 1'));
    await until(t, () => tip('Delete sticker 2').evaluate().isEmpty);
    // Films keep what is in them.
    expect(s.missing, isEmpty);
    await tapOn(t, tip('Done'));
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: a sticker is cut out along a line', (t) async {
    await start(t, const Size(360, 740));
    s.create('Cut', 1920, 1080);
    await pump(t);
    unawaited(
      Navigator.of(t.element(find.byType(Timeline))).push(
        MaterialPageRoute<void>(
          builder: (_) => CutOutPage(s, '${dir.path}/ball.gif'),
        ),
      ),
    );
    await pump(t);
    // Nobody is in it, so the finger is asked for.
    await until(
      t,
      () => find.textContaining('No person was found').evaluate().isNotEmpty,
    );
    final photo = t.getRect(find.byType(RawImage));
    final g = await t.startGesture(photo.center - const Offset(60, 60));
    for (final by in const [
      Offset(30, 0), Offset(90, 0), Offset(0, 90), Offset(-90, 0), //
    ]) {
      await g.moveBy(by);
    }
    await g.up();
    await pump(t);
    expect(find.text('Draw the line again'), findsOneWidget);
    await tapOn(t, find.text('Add to film'));
    await until(t, () => s.clips.isNotEmpty);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: the guide comes once, and hints until learnt', (t) async {
    final to = Directory('${dir.path}/guide')..createSync();
    await t.runAsync(() async => guide.load(to.path));
    addTearDown(guide.allDone);
    expect(guide.isNew, isTrue);
    if (s.isOpen) s.close();
    for (final p in s.projects()) {
      s.run('delete_project', {'id': p['id']});
    }
    await start(t, const Size(360, 740));
    await pump(t);
    expect(find.text('How to make a video'), findsOneWidget);
    await tapOn(t, find.text('Let’s start'));
    await pump(t);
    expect(guide.isNew, isFalse);
    await tapOn(t, find.text('Start empty'));
    await importClips(t);
    expect(find.text('Got it'), findsOneWidget);
    for (var i = 0; i < tips.length; i++) {
      if (find.text('Got it').evaluate().isEmpty) break;
      await tapOn(t, find.text('Got it'));
    }
    s.selected = null;
    await pump(t);
    expect(t.takeException(), isNull);
  });

  testWidgets('phone: sticker search follows what is typed', (t) async {
    final sites = _Sites();
    s.online = sites;
    addTearDown(() => s.online = Online());
    await t.runAsync(() => sites.setKey('giphy', null));
    await start(t, const Size(360, 740));
    s.create('Found', 1920, 1080);
    await importClips(t);
    s.selected = null;
    await pump(t);
    Future<void> open() async {
      await tapOn(t, find.text('Search stickers'));
      await t.runAsync(() => Future.delayed(const Duration(milliseconds: 50)));
      await pump(t);
    }

    await tapOn(t, find.text('Stickers'));
    await open();
    await t.enterText(find.byType(TextField), 'chris');
    await pump(t);
    expect(find.bySemanticsLabel('Santa hat'), findsOneWidget);
    expect(find.bySemanticsLabel('Paw'), findsNothing);
    // Without a key there is nothing of GIPHY, and nothing is said about keys.
    expect(find.textContaining('GIPHY'), findsNothing);
    await t.enterText(find.byType(TextField), 'chris zzz');
    await pump(t);
    expect(find.text('Nothing matches.'), findsOneWidget);
    await tapOn(t, find.text('Cancel'));

    await t.runAsync(() => sites.setKey('giphy', 'abcdefgh12345678'));
    await open();
    await until(t, () => find.byType(MovingPicture).evaluate().isNotEmpty);
    expect(find.text('Powered by GIPHY'), findsOneWidget);
    sites.asked.clear();
    // Only what stands there after a pause is searched for.
    for (final w in ['c', 'ch', 'christmas']) {
      await t.enterText(find.byType(TextField), w);
      await t.pump(const Duration(milliseconds: 50));
    }
    await pump(t);
    expect(sites.asked, ['christmas']);
    final before = s.clips.length;
    await tapOn(t, find.byType(MovingPicture));
    await until(t, () => s.clips.length > before);
    expect(find.byType(StickerSearch), findsNothing);
    expect(s.trackOf(s.clip!).kind, 'overlay');
    expect(t.takeException(), isNull);
  });
}

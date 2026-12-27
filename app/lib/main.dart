import 'dart:async';
import 'dart:io';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import 'editor.dart';
import 'engine.dart';
import 'home.dart';
import 'platform.dart';
import 'session.dart';
import 'ui.dart';
import 'words.dart';

/// Files given on the command line open in a new project.
Future<void> main(List<String> files) async {
  WidgetsFlutterBinding.ensureInitialized();
  LicenseRegistry.addLicense(_licences);
  Session? session;
  String? problem;
  try {
    final (data, cache) = await folders();
    final engine = NativeEngine(data, cache);
    // After the engine has ended an export that lost its interface.
    await clearUnfinished();
    session = Session(engine);
    final s = session;
    void awake() => keepAwake(
      s.playing.value ||
          s.recording.value != null ||
          s.exportPhase.value == ExportPhase.running,
    );
    s.playing.addListener(awake);
    s.playing.addListener(() => showPlaying(s.playing.value));
    onQuiet = () {
      if (s.playing.value) s.togglePlay();
    };
    s.exportPhase.addListener(awake);
    s.recording.addListener(awake);
    int? told;
    void exporting() {
      final now = s.exportPhase.value == ExportPhase.running
          ? (s.exportProgress.value * 100).floor()
          : null;
      if (now == told) return;
      told = now;
      showExporting(tr('Exporting'), now);
    }

    s.exportPhase.addListener(exporting);
    s.exportProgress.addListener(exporting);
  } on Object catch (e) {
    problem = '$e';
  }
  runApp(App(session, problem: problem));
  final paths = [
    for (final f in files)
      if (File(f).existsSync()) File(f).absolute.path,
  ];
  if (session != null && paths.isNotEmpty) {
    final name = p.basenameWithoutExtension(paths.first);
    if (session.create(name, 1920, 1080)) {
      session.import(paths, addToTimeline: true);
    }
  }
}

/// Licences of the engine's parts, written by `engine/licences.py`.
Stream<LicenseEntry> _licences() async* {
  final text = await rootBundle.loadString('assets/licences.txt');
  for (final part in text.split('\n=====\n')) {
    final (names, body) = switch (part.indexOf('\n')) {
      final i when i > 0 => (part.substring(0, i), part.substring(i + 1)),
      _ => (part, ''),
    };
    yield LicenseEntryWithLineBreaks(names.split(', '), body);
  }
}

class App extends StatefulWidget {
  const App(this.session, {super.key, this.problem});
  final Session? session;
  final String? problem;
  @override
  State<App> createState() => _AppState();
}

class _AppState extends State<App> {
  final _snacks = GlobalKey<ScaffoldMessengerState>();
  StreamSubscription<String>? _sub;
  late final AppLifecycleListener _life;
  String? _open;

  void _switch() {
    final id = widget.session?.project?['id'] as String?;
    if (id != _open) setState(() => _open = id);
  }

  @override
  void initState() {
    super.initState();
    _sub = widget.session?.messages.listen((m) {
      if (!mounted) return;
      final size = MediaQuery.sizeOf(context);
      final side = size.width > 460 ? (size.width - 420) / 2 : 16.0;
      _snacks.currentState
        ?..clearSnackBars()
        ..showSnackBar(
          SnackBar(
            content: Text(tr(m)),
            // Clear of the phone toolbar.
            margin: EdgeInsets.fromLTRB(side, 0, side, 84),
            duration: const Duration(seconds: 4),
          ),
        );
    });
    widget.session?.addListener(_switch);
    _life = AppLifecycleListener(
      onPause: _leave,
      onExitRequested: () async {
        // Saves the project and its cover before the window closes.
        if (widget.session?.isOpen ?? false) widget.session!.close();
        widget.session?.engine.quit();
        return AppExitResponse.exit;
      },
    );
  }

  void _leave() {
    final s = widget.session;
    s?.stopRecording();
    if (s != null && s.playing.value) s.togglePlay();
  }

  @override
  void dispose() {
    widget.session?.removeListener(_switch);
    _sub?.cancel();
    _life.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: language,
    // Everything is built anew in another language.
    builder: (_, now, _) => KeyedSubtree(key: ValueKey(now), child: _app()),
  );

  Widget _app() => MaterialApp(
    title: 'ClipCraft',
    debugShowCheckedModeBanner: false,
    theme: theme(),
    scaffoldMessengerKey: _snacks,
    builder: (_, page) => Stack(children: [page!, const _Copying()]),
    home: widget.session == null
        ? Scaffold(
            body: Center(
              child: Empty('ClipCraft could not start. ${widget.problem}'),
            ),
          )
        : _open == null
        ? Home(widget.session!)
        : EditorPage(widget.session!, key: ValueKey(_open)),
  );
}

/// Covers everything while a phone copies chosen files into the app, which takes a while for
/// large ones.
class _Copying extends StatelessWidget {
  const _Copying();
  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: copying,
    builder: (_, percent, _) => percent == null
        ? const SizedBox()
        : Material(
            color: C.stage.withValues(alpha: 0.8),
            child: Center(
              child: SizedBox(
                width: 260,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 16,
                  children: [
                    Text(tr('Copying files… $percent%'), style: heading),
                    LinearProgressIndicator(
                      value: percent / 100,
                      minHeight: 8,
                      borderRadius: BorderRadius.circular(4),
                      backgroundColor: C.line,
                    ),
                    const Btn('Cancel', onTap: stopCopying),
                  ],
                ),
              ),
            ),
          ),
  );
}

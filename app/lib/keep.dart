import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import 'panels.dart' show column;
import 'platform.dart';
import 'session.dart';
import 'ui.dart';
import 'update.dart' show version;

/// Saves every project into a folder, or brings back those of one.
class KeepDialog extends StatefulWidget {
  const KeepDialog(this.s, {super.key, this.choose});
  final Session s;

  /// Asks for a folder. Only given by tests.
  final Future<String?> Function()? choose;
  @override
  State<KeepDialog> createState() => _KeepDialogState();
}

class _KeepDialogState extends State<KeepDialog> {
  /// What a folder holds, and which of it is wanted.
  List<(String, String)>? found;
  Set<String> chosen = {};
  String result = '';
  List<String> missed = const [];
  bool looking = false;

  /// Those that are here now.
  late var projects = widget.s.projects();

  Future<String?> _folder() async {
    try {
      return await (widget.choose ?? pickFolder)();
    } on FileSystemException catch (e) {
      if (mounted) setState(() => result = e.message);
      return null;
    }
  }

  Future<void> _save() async {
    final to = await _folder();
    if (to == null || !mounted) return;
    setState(() => found = null);
    final (n, bad) = await widget.s.saveAll(projects, to, DateTime.now());
    _tell('Projects saved: $n', bad);
  }

  Future<void> _look() async {
    final from = await _folder();
    if (from == null || !mounted) return;
    setState(() {
      looking = true;
      result = '';
      missed = const [];
    });
    try {
      final all = await savedIn(from);
      if (!mounted) return;
      final here = {
        for (final x in projects) plainName(x['name']).toLowerCase(),
      };
      setState(() {
        found = all;
        chosen = {
          for (final (at, name) in all)
            if (!here.contains(name.toLowerCase())) at,
        };
        if (all.isEmpty) result = 'There are no ClipCraft projects in it.';
      });
    } on FileSystemException catch (e) {
      if (mounted) setState(() => result = e.message);
    } finally {
      if (mounted) setState(() => looking = false);
    }
  }

  Future<void> _bring() async {
    final (n, bad) = await widget.s.bringBack([
      for (final x in found!)
        if (chosen.contains(x.$1)) x,
    ]);
    if (mounted) setState(() => found = null);
    _tell('Projects brought back: $n', bad);
  }

  void _tell(String text, List<String> bad) {
    if (!mounted) return;
    setState(() {
      projects = widget.s.projects();
      result = text;
      missed = bad;
    });
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.s.moving, widget.s.packing]),
    builder: (context, _) {
      final now = widget.s.moving.value, part = widget.s.packing.value;
      final all = found ?? const [];
      return PopScope(
        canPop: now == null,
        child: SheetFrame(
          title: 'Back up and restore',
          about: now != null
              ? null
              : all.isEmpty
              ? 'A backup is a folder with all your projects and their videos, photos and sounds. Make one before you remove ClipCraft or change to another phone.'
              : 'Choose what to bring back. Projects with a name that is already here are left out at first.',
          closes: now == null,
          actions: [
            if (now != null)
              Btn(
                'Stop',
                onTap: () {
                  stopCopying();
                  widget.s.run('stop_packing');
                },
              )
            else if (all.isNotEmpty) ...[
              Btn('Back', onTap: () => setState(() => found = null)),
              Btn(
                'Bring back',
                primary: true,
                onTap: chosen.isEmpty ? null : _bring,
              ),
            ],
          ],
          child: column([
            if (now case (final n, final of, final name)) ...[
              Text(tr('$n of $of'), style: heading),
              Text(name, overflow: TextOverflow.ellipsis),
              LinearProgressIndicator(
                value: part,
                minHeight: 6,
                borderRadius: BorderRadius.circular(3),
                backgroundColor: C.line,
              ),
            ] else if (all.isEmpty)
              RowGroup(color: C.ink, [
                ListRow(
                  icon: 'safe',
                  title: 'Save all projects',
                  about: switch (projects.length) {
                    0 => 'There is nothing to save yet',
                    1 => '1 project, into a folder you choose',
                    final n => '$n projects, into a folder you choose',
                  },
                  onTap: projects.isEmpty ? null : _save,
                ),
                ListRow(
                  icon: 'back_up',
                  title: 'Bring back from a folder',
                  about: 'Choose the folder of an earlier backup',
                  onTap: looking ? null : _look,
                ),
              ])
            else
              RowGroup(color: C.ink, [
                for (final (at, name) in all)
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 14,
                      vertical: 4,
                    ),
                    child: toggle(
                      name,
                      chosen.contains(at),
                      (v) => setState(
                        () => v ? chosen.add(at) : chosen.remove(at),
                      ),
                    ),
                  ),
              ]),
            if (now == null && result.isNotEmpty)
              Text(tr(result), style: const TextStyle(fontSize: 14)),
            if (now == null && missed.isNotEmpty)
              Text(
                '${tr('Not done:')}\n${missed.join('\n')}',
                style: const TextStyle(fontSize: 13, height: 1.5),
              ),
          ]),
        ),
      );
    },
  );
}

/// Notes errors of the interface in a file on this device, which nothing sends anywhere.
class Problems {
  Problems(String data) : _file = File(p.join(data, 'problems.txt'));
  final File _file;
  static const _most = 200000;

  void watch() {
    final before = FlutterError.onError;
    FlutterError.onError = (d) {
      before?.call(d);
      note('${d.exceptionAsString()}\n${d.stack ?? ''}');
    };
    PlatformDispatcher.instance.onError = (e, stack) {
      note('$e\n$stack');
      return false;
    };
  }

  void note(String text) {
    try {
      if (_file.existsSync() && _file.lengthSync() > _most) return;
      final at = DateTime.now().toIso8601String().substring(0, 19);
      final short = text.length > 3000 ? text.substring(0, 3000) : text;
      _file.writeAsStringSync(
        '$at interface: ${short.trimRight()}\n',
        mode: FileMode.append,
      );
    } on FileSystemException {
      // Nothing can be kept, and a problem with that helps nobody.
    }
  }

  /// All of it, the newest last, short enough to be sent as a message.
  Future<String> report() async {
    var notes = '';
    try {
      notes = utf8.decode(await _file.readAsBytes(), allowMalformed: true);
    } on FileSystemException {
      // Nothing went wrong yet.
    }
    if (notes.length > 40000) notes = notes.substring(notes.length - 40000);
    var ends = '';
    try {
      ends = await endings();
    } on FileSystemException {
      // The notes are still worth something.
    }
    return 'ClipCraft $version\n$ends\n$notes'.trimRight();
  }

  void clear() {
    if (_file.existsSync()) _file.deleteSync();
  }
}

/// Shows what went wrong lately, to be passed on by hand.
class ProblemDialog extends StatefulWidget {
  const ProblemDialog(this.s, {super.key, this.problems});
  final Session s;
  final Problems? problems;
  @override
  State<ProblemDialog> createState() => _ProblemDialogState();
}

class _ProblemDialogState extends State<ProblemDialog> {
  late Problems _from;
  String? text;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    _from = widget.problems ?? Problems((await folders()).$1);
    final t = await _from.report();
    if (mounted) setState(() => text = t);
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(tr('Problem report'), style: heading),
    actionsOverflowButtonSpacing: 8,
    content: SizedBox(
      width: 420,
      child: SingleChildScrollView(
        child: column([
          const Empty(
            'What went wrong lately. It stays on this device unless you pass it on. Read it first: names of files can be in it.',
          ),
          if (text case final String t)
            SelectableText(
              t,
              style: const TextStyle(fontSize: 11, height: 1.5),
            ),
          Btn(
            'Clear',
            onTap: () {
              _from.clear();
              _load();
            },
          ),
        ]),
      ),
    ),
    actions: [
      if (text case final String t)
        if (Platform.isAndroid)
          Btn('Share', icon: 'share', primary: true, onTap: () => shareText(t))
        else
          Btn(
            'Copy',
            icon: 'copy',
            primary: true,
            onTap: () {
              Clipboard.setData(ClipboardData(text: t));
              widget.s.say('Copied');
            },
          ),
      Btn('Close', onTap: () => Navigator.pop(context)),
    ],
  );
}

/// Remembers which project is open, and where, for when a phone closes the app behind
/// another one.
class Place {
  Place(String data) : _file = File(p.join(data, 'place.json'));
  final File _file;

  void keep(Session s) {
    try {
      if (s.project?['id'] case final String id) {
        _file.writeAsStringSync(jsonEncode([id, s.playhead.value]));
      } else {
        forget();
      }
    } on FileSystemException {
      // The start page is shown instead then.
    }
  }

  void forget() {
    if (_file.existsSync()) _file.deleteSync();
  }

  /// Goes back there. Tried only once, so that a project that ends the app cannot do so again
  /// and again.
  void goBack(Session s) {
    try {
      final was = jsonDecode(_file.readAsStringSync());
      forget();
      if (was case [final String id, final int at]
          when s.projects().any((x) => x['id'] == id)) {
        if (s.open(id)) s.seek(at.clamp(0, s.duration));
      }
    } on FileSystemException {
      // It was on the start page.
    } on FormatException {
      forget();
    }
  }
}

/// Whether a file is a project that ClipCraft wrote, whatever it is called.
Future<bool> isProjectFile(String path) async {
  const mark = 'ClipCraft project ';
  try {
    final start = await File(path)
        .openRead(0, mark.length)
        .expand((b) => b)
        .toList();
    return latin1.decode(start) == mark;
  } on FileSystemException {
    return false;
  }
}

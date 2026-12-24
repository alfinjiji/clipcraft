import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import 'session.dart';
import 'ui.dart';

/// Where finished videos go unless the user picks another folder.
String videosFolder() {
  if (Platform.isAndroid) return '/storage/emulated/0/Movies';
  final home =
      Platform.environment['HOME'] ??
      Platform.environment['USERPROFILE'] ??
      Directory.systemTemp.path;
  final videos = p.join(home, Platform.isMacOS ? 'Movies' : 'Videos');
  return Directory(videos).existsSync() ? videos : home;
}

/// Keeps letters of any language but nothing a file system rejects.
String safeName(String name) {
  final s = name
      .replaceAll(RegExp(r'[\x00-\x1f<>:"/\\|?*]'), ' ')
      .replaceAll(RegExp(r'\s+'), ' ')
      .replaceAll(RegExp(r'^[ .]+|[ .]+$'), '');
  final cut = s.length > 100 ? s.substring(0, 100) : s;
  return cut.isEmpty ? 'Video' : cut;
}

/// A path that does not overwrite anything.
String freePath(String folder, String name) {
  var path = p.join(folder, '$name.mp4');
  for (var i = 2; File(path).existsSync(); i++) {
    path = p.join(folder, '$name $i.mp4');
  }
  return path;
}

class ExportView extends StatefulWidget {
  const ExportView(this.s, {super.key, required this.phone});
  final Session s;
  final bool phone;
  @override
  State<ExportView> createState() => _ExportViewState();
}

class _ExportViewState extends State<ExportView> {
  late String name = safeName(widget.s.name);
  late String folder = videosFolder();
  int size = 1080;
  late int fps = widget.s.fps.round();
  String quality = 'balanced', codec = 'h264';

  void _begin() {
    FocusManager.instance.primaryFocus?.unfocus();
    widget.s.export({
      'path': freePath(folder, safeName(name)),
      'short': size,
      'fps': fps,
      'quality': quality,
      'codec': codec,
    });
  }

  void _leave() {
    if (widget.s.exportPhase.value != ExportPhase.running) {
      widget.s.exportPhase.value = ExportPhase.idle;
    }
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: widget.s.exportPhase,
    builder: (context, phase, _) => PopScope(
      canPop: phase != ExportPhase.running,
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: switch (phase) {
              ExportPhase.idle => _settings(),
              ExportPhase.running => _running(),
              ExportPhase.done => _done(),
              ExportPhase.failed => _failed(),
            },
          ),
        ),
      ),
    ),
  );

  Widget _head(String text) => Padding(
    padding: const EdgeInsets.only(bottom: 16),
    child: Row(
      children: [
        Expanded(child: Text(text, style: heading.copyWith(fontSize: 20))),
        IconBtn('x', 'Close', onTap: _leave),
      ],
    ),
  );

  List<Widget> _settings() {
    Widget row(String label, Widget child) => Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [Label(label), child],
      ),
    );
    return [
      _head('Export video'),
      row(
        'File name',
        Field(
          name,
          (v) => setState(() => name = v),
          label: 'File name',
          onChanged: (v) => name = v,
        ),
      ),
      if (!Platform.isAndroid)
        row(
          'Folder',
          Btn(
            folder,
            icon: 'folder',
            onTap: () async {
              final f = await getDirectoryPath(initialDirectory: folder);
              if (f != null && mounted) setState(() => folder = f);
            },
          ),
        ),
      row(
        'Resolution',
        Seg(
          const {720: '720p', 1080: '1080p', 1440: '1440p', 2160: '4K'},
          size,
          (v) => setState(() => size = v),
        ),
      ),
      row(
        'Frame rate',
        Seg(
          const {24: '24', 25: '25', 30: '30', 60: '60'},
          fps,
          (v) => setState(() => fps = v),
        ),
      ),
      row(
        'Quality',
        Seg(
          const {
            'small': 'Smaller file',
            'balanced': 'Balanced',
            'best': 'Best',
          },
          quality,
          (v) => setState(() => quality = v),
        ),
      ),
      row(
        'Format',
        Seg(
          const {'h264': 'MP4, H.264', 'hevc': 'MP4, HEVC'},
          codec,
          (v) => setState(() => codec = v),
        ),
      ),
      const Padding(
        padding: EdgeInsets.only(bottom: 14),
        child: Text(
          'H.264 plays everywhere. HEVC makes smaller files but takes longer.',
          style: small,
        ),
      ),
      Btn('Export video', primary: true, height: 44, onTap: _begin),
    ];
  }

  List<Widget> _running() => [
    const SizedBox(height: 12),
    ValueListenableBuilder(
      valueListenable: widget.s.exportProgress,
      builder: (context, v, _) => Column(
        children: [
          Text('${(v * 100).floor()}%', style: heading.copyWith(fontSize: 40)),
          const SizedBox(height: 16),
          LinearProgressIndicator(
            value: v,
            minHeight: 8,
            borderRadius: BorderRadius.circular(4),
            backgroundColor: C.line,
            semanticsLabel: 'Export progress',
          ),
        ],
      ),
    ),
    const SizedBox(height: 16),
    const Text(
      'Keep ClipCraft open until this finishes',
      textAlign: TextAlign.center,
      style: small,
    ),
    const SizedBox(height: 20),
    Btn('Cancel export', onTap: widget.s.cancelExport),
  ];

  List<Widget> _done() => [
    _head('Your video is ready'),
    SelectableText(widget.s.exportNote, style: const TextStyle(fontSize: 13)),
    const SizedBox(height: 20),
    if (Platform.isLinux) ...[
      Btn(
        'Open folder',
        icon: 'folder',
        onTap: () => Process.run('xdg-open', [p.dirname(widget.s.exportNote)]),
      ),
      const SizedBox(height: 8),
    ],
    Btn('Done', primary: true, onTap: _leave),
  ];

  List<Widget> _failed() => [
    _head('Export stopped'),
    Text(title(widget.s.exportNote), style: const TextStyle(fontSize: 13)),
    const SizedBox(height: 20),
    Btn(
      'Back to settings',
      primary: true,
      onTap: () => widget.s.exportPhase.value = ExportPhase.idle,
    ),
  ];
}

Future<void> showExport(BuildContext context, Session s, bool phone) {
  if (s.playing.value) s.togglePlay();
  if (phone) {
    return Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => Scaffold(
          body: SafeArea(child: Center(child: ExportView(s, phone: true))),
        ),
      ),
    );
  }
  return showDialog(
    context: context,
    barrierDismissible: false,
    builder: (_) =>
        Dialog(child: SizedBox(width: 460, child: ExportView(s, phone: false))),
  );
}

import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import 'platform.dart';
import 'session.dart';
import 'ui.dart';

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
String freePath(String folder, String name, [String ending = 'mp4']) {
  var path = p.join(folder, '$name.$ending');
  for (var i = 2; File(path).existsSync(); i++) {
    path = p.join(folder, '$name $i.$ending');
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
  String folder = '';
  int size = 1080, gifSize = 360, gifFps = 15;
  late int fps = widget.s.fps.round();
  String quality = 'balanced', codec = 'h264';

  static const _formats = {
    'h264': ('Video', 'mp4', 'An MP4 with H.264, which plays everywhere.'),
    'hevc': (
      'HEVC',
      'mp4',
      'An MP4 with HEVC. Smaller, but takes longer and some old devices cannot play it.',
    ),
    'hdr': (
      'HDR',
      'mp4',
      'HEVC in ten bits that keeps the bright light of HDR videos. For HDR screens; not every device can make or show it.',
    ),
    'gif': (
      'GIF',
      'gif',
      'Moves by itself in chats and pages. No sound, few colours, at most a minute.',
    ),
    'sound': ('Sound', 'm4a', 'Only the sound, as AAC.'),
    'picture': ('Picture', 'png', 'What is at the playhead now, as a PNG.'),
  };

  bool get _moves => const {'h264', 'hevc', 'hdr'}.contains(codec);

  @override
  void initState() {
    super.initState();
    videosFolder().then((f) {
      if (mounted) setState(() => folder = f);
    });
  }

  void _begin() {
    FocusManager.instance.primaryFocus?.unfocus();
    final gif = codec == 'gif';
    widget.s.export({
      'path': freePath(folder, safeName(name), _formats[codec]!.$2),
      'short': gif ? gifSize : size,
      'fps': gif ? gifFps : fps,
      'at': widget.s.playhead.value,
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
      _head('Export'),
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
        'Format',
        Seg(
          {
            for (final e in _formats.entries)
              if (e.key != 'hdr' || widget.s.options['hdr'] == true)
                e.key: e.value.$1,
          },
          codec,
          (v) => setState(() => codec = v),
        ),
      ),
      Padding(
        padding: const EdgeInsets.only(bottom: 14),
        child: Text(_formats[codec]!.$3, style: small),
      ),
      if (codec == 'gif') ...[
        row(
          'Resolution',
          Seg(
            const {240: '240p', 360: '360p', 480: '480p', 720: '720p'},
            gifSize,
            (v) => setState(() => gifSize = v),
          ),
        ),
        row(
          'Pictures a second',
          Seg(
            const {10: '10', 15: '15', 20: '20', 25: '25'},
            gifFps,
            (v) => setState(() => gifFps = v),
          ),
        ),
      ],
      if (_moves || codec == 'picture')
        row(
          'Resolution',
          Seg(
            const {720: '720p', 1080: '1080p', 1440: '1440p', 2160: '4K'},
            size,
            (v) => setState(() => size = v),
          ),
        ),
      if (_moves)
        row(
          'Frame rate',
          Seg(
            const {24: '24', 25: '25', 30: '30', 60: '60'},
            fps,
            (v) => setState(() => fps = v),
          ),
        ),
      if (_moves || codec == 'gif')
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
      Btn(
        switch (codec) {
          'gif' => 'Export GIF',
          'sound' => 'Export sound',
          'picture' => 'Export picture',
          _ => 'Export video',
        },
        primary: true,
        height: 44,
        onTap: folder.isEmpty ? null : _begin,
      ),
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
    _head('Your file is ready'),
    SelectableText(
      Platform.isAndroid
          ? 'Saved on this phone: ${widget.s.exportNote}'
          : widget.s.exportNote,
      style: const TextStyle(fontSize: 13),
    ),
    const SizedBox(height: 20),
    if (!Platform.isAndroid) ...[
      Btn(
        'Open folder',
        icon: 'folder',
        onTap: () => reveal(widget.s.exportNote),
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

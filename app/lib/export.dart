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
  const ExportView(
    this.s, {
    super.key,
    required this.phone,
    this.several = const [],
  });

  /// Projects to make films of while none is open; empty for the open one.
  final List<Map<String, dynamic>> several;
  final Session s;
  final bool phone;
  @override
  State<ExportView> createState() => _ExportViewState();
}

class _ExportViewState extends State<ExportView> {
  late String name = widget.several.isEmpty ? safeName(widget.s.name) : '';
  String folder = '';
  int size = 1080, gifSize = 360, gifFps = 15;
  late int fps = widget.s.isOpen ? widget.s.fps.round() : 30;

  /// Which projects to make films of, when none is open.
  late final chosen = {for (final p in widget.several) p['id'] as String};
  String quality = 'balanced', codec = 'h264';
  double megabits = 12;

  /// Whether a picture leaves out the background.
  bool clear = false;

  /// The part to export, or null for the whole film.
  RangeValues? part;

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
    'clear': (
      'Transparent',
      'mov',
      'A MOV with ProRes 4444 that has no background, to lay over other videos in any editor. Very large files.',
    ),
    'gif': (
      'GIF',
      'gif',
      'Moves by itself in chats and pages. No sound, few colours, at most a minute.',
    ),
    'sound': ('Sound', 'm4a', 'Only the sound, as AAC.'),
    'wave': (
      'Sound without loss',
      'wav',
      'Only the sound, as a WAV in 24 bits. Large files, for other sound and video editors.',
    ),
    'picture': ('Picture', 'png', 'What is at the playhead now, as a PNG.'),
  };

  bool get _moves => const {'h264', 'hevc', 'hdr', 'clear'}.contains(codec);

  @override
  void initState() {
    super.initState();
    videosFolder().then((f) {
      if (mounted) setState(() => folder = f);
    });
  }

  void _begin() {
    FocusManager.instance.primaryFocus?.unfocus();
    if (widget.several.isEmpty) return widget.s.export(_order(name));
    final taken = <String>{};
    widget.s.exportSeveral([
      for (final p in widget.several)
        if (chosen.contains(p['id']))
          (
            id: p['id'],
            name: p['name'],
            settings: _order(_unlike(safeName(p['name']), taken)),
          ),
    ]);
  }

  /// Projects may share a name; their files may not.
  static String _unlike(String name, Set<String> taken) {
    var own = name;
    for (var i = 2; !taken.add(own.toLowerCase()); i++) {
      own = '$name $i';
    }
    return own;
  }

  Map<String, dynamic> _order(String name) {
    final gif = codec == 'gif';
    return {
      'path': freePath(folder, safeName(name), _formats[codec]!.$2),
      'short': gif ? gifSize : size,
      'fps': gif ? gifFps : fps,
      'at': widget.s.playhead.value,
      'quality': quality,
      'codec': codec,
      'clear': clear,
      if (quality == 'own' && _moves && codec != 'clear') 'megabits': megabits,
      if (part case final r? when codec != 'picture')
        'part': [timeOf(r.start), timeOf(r.end)],
    };
  }

  /// What was said about an export that is over is not shown again.
  void _forget() {
    if (widget.s.exportPhase.value != ExportPhase.running) {
      widget.s.exportPhase.value = ExportPhase.idle;
    }
  }

  void _leave() => Navigator.pop(context);

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: widget.s.exportPhase,
    builder: (context, phase, _) => PopScope(
      canPop: phase != ExportPhase.running,
      onPopInvokedWithResult: (done, _) {
        if (done) _forget();
      },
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
        Expanded(child: Text(tr(text), style: heading.copyWith(fontSize: 20))),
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
      _head(widget.several.isEmpty ? 'Export' : 'Export several'),
      if (widget.several.isNotEmpty) ...[
        for (final p in widget.several)
          toggle(
            '${p['name']}, ${short(p['duration'])}',
            chosen.contains(p['id']),
            (v) => setState(
              () => v ? chosen.add(p['id']) : chosen.remove(p['id']),
            ),
          ),
        const SizedBox(height: 14),
      ] else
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
              if ((!const {'hdr', 'clear'}.contains(e.key) ||
                      widget.s.options[e.key] == true) &&
                  (e.key != 'picture' || widget.several.isEmpty))
                e.key: e.value.$1,
          },
          codec,
          (v) => setState(() => codec = v),
        ),
      ),
      Padding(
        padding: const EdgeInsets.only(bottom: 14),
        child: Text(tr(_formats[codec]!.$3), style: small),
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
      if (codec == 'picture')
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: toggle(
            'Leave out the background',
            clear,
            (v) => setState(() => clear = v),
          ),
        ),
      if (_moves && codec != 'clear' || codec == 'gif')
        row(
          'Quality',
          Seg(
            {
              'small': 'Smaller file',
              'balanced': 'Balanced',
              'best': 'Best',
              if (_moves) 'own': 'Own',
            },
            quality,
            (v) => setState(() => quality = v),
          ),
        ),
      if (_moves && codec != 'clear' && quality == 'own')
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: Dial(
            'Megabits a second',
            value: megabits,
            min: 1,
            max: 100,
            reset: 12,
            show: (v) => widget.several.isEmpty
                ? '${v.round()}, about ${_weight(v)}'
                : '${v.round()}',
            group: widget.s.group,
            onChanged: (v, _) => setState(() => megabits = v.roundToDouble()),
          ),
        ),
      if (codec != 'picture') ..._which(row),
      if (_rate case final double rate)
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: Text(tr('About ${_weight(rate)}'), style: small),
        ),
      Btn(
        switch (codec) {
          'gif' => 'Export GIF',
          'sound' || 'wave' => 'Export sound',
          'picture' => 'Export picture',
          _ => 'Export video',
        },
        primary: true,
        height: 44,
        onTap: folder.isEmpty || (widget.several.isNotEmpty && chosen.isEmpty)
            ? null
            : _begin,
      ),
    ];
  }

  double get _length => widget.several.isNotEmpty
      ? [
          for (final p in widget.several)
            if (chosen.contains(p['id'])) secondsOf(p['duration']),
        ].fold(0, (a, b) => a + b)
      : part == null
      ? secondsOf(widget.s.duration)
      : part!.end - part!.start;

  /// Megabits a second of the picture, where the size is known beforehand. Phones keep to a
  /// rate; the encoder of a computer uses as much as each picture needs.
  double? get _rate {
    if (_length <= 0) return null;
    if (codec == 'sound') return 0;
    // 48000 times a second, two channels of 24 bits, instead of the 0.19 of AAC.
    if (codec == 'wave') return 2.304 - 0.19;
    if (!touch || !_moves || codec == 'clear' || quality == 'own') return null;
    // As in `export.rs`, on a canvas of 16:9 unless the open one says otherwise.
    final (w, h) = widget.several.isEmpty
        ? (widget.s.width, widget.s.height)
        : (16, 9);
    final area = size * size * (w > h ? w / h : h / w);
    final each = switch (quality) {
      'small' => 0.05,
      'best' => 0.2,
      _ => 0.1,
    };
    return area * fps * each / 1e6;
  }

  String _weight(double megabits) {
    final mb = (megabits + 0.19) * _length / 8;
    return mb < 1000
        ? '${mb.ceil()} MB'
        : '${(mb / 1000).toStringAsFixed(1)} GB';
  }

  List<Widget> _which(Widget Function(String, Widget) row) {
    final all = secondsOf(widget.s.duration);
    if (!widget.s.isOpen || all < 0.2) return const [];
    final marks = widget.s.markers;
    return [
      row(
        'What to export',
        Seg(const {false: 'Everything', true: 'A part'}, part != null, (v) {
          setState(() {
            // Two markers are a likely choice.
            part = !v
                ? null
                : marks.length > 1 && secondsOf(marks.last) <= all
                ? RangeValues(
                    secondsOf(marks.first).clamp(0, all),
                    secondsOf(marks.last).clamp(0, all),
                  )
                : RangeValues(0, all);
          });
        }),
      ),
      if (part != null && marks.length < 2)
        Padding(
          padding: EdgeInsets.only(bottom: 14),
          child: Text(
            tr('Two markers on the timeline choose the part for you.'),
            style: small,
          ),
        ),
      if (part case final r?)
        row(
          'From ${_time(r.start)} to ${_time(r.end)}, ${_length.toStringAsFixed(1)} s',
          Padding(
            // Clear of the edges of a phone, like every other slider.
            padding: EdgeInsets.symmetric(horizontal: touch ? 8 : 0),
            child: RangeSlider(
              values: r,
              max: all,
              semanticFormatterCallback: _time,
              onChanged: (v) {
                if (v.end - v.start < 0.1) return;
                setState(() => part = v);
                // Show the end that moves.
                widget.s.seek(timeOf(v.start != r.start ? v.start : v.end));
              },
            ),
          ),
        ),
    ];
  }

  String _time(double s) => clock(timeOf(s), widget.s.frame);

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
            semanticsLabel: tr('Export progress'),
          ),
        ],
      ),
    ),
    const SizedBox(height: 16),
    if (widget.several.isNotEmpty)
      ValueListenableBuilder(
        valueListenable: widget.s.exportProgress,
        builder: (_, _, _) =>
            Text(tr(widget.s.exporting), textAlign: TextAlign.center),
      ),
    Text(
      tr(
        touch
            ? 'You can use other apps meanwhile'
            : 'Keep ClipCraft open until this finishes',
      ),
      textAlign: TextAlign.center,
      style: small,
    ),
    const SizedBox(height: 20),
    Btn('Cancel export', onTap: widget.s.cancelExport),
  ];

  Future<void> _pass(bool open) async {
    if (!await passOn(open: open)) {
      widget.s.say(tr('No app on this phone can open it'));
    }
  }

  List<Widget> _done() => [
    _head(widget.several.isEmpty ? 'Your file is ready' : 'Finished'),
    SelectableText(
      Platform.isAndroid
          ? '${tr('Saved on this phone:')} ${widget.s.exportNote}'
          : widget.s.exportNote,
      style: const TextStyle(fontSize: 13),
    ),
    const SizedBox(height: 20),
    if (!Platform.isAndroid) ...[
      Btn(
        'Open folder',
        icon: 'folder',
        onTap: () => reveal(
          widget.several.isEmpty
              ? widget.s.exportNote
              : widget.s.exportNote.split('\n').first,
        ),
      ),
      const SizedBox(height: 8),
    ] else if (widget.several.isEmpty) ...[
      Row(
        children: [
          Expanded(
            child: Btn('Open', icon: 'eye', onTap: () => _pass(true)),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Btn('Share', icon: 'share', onTap: () => _pass(false)),
          ),
        ],
      ),
      const SizedBox(height: 12),
    ],
    Btn('Done', primary: true, onTap: _leave),
  ];

  List<Widget> _failed() => [
    _head('Export stopped'),
    Text(
      tr(sentence(widget.s.exportNote)),
      style: const TextStyle(fontSize: 13),
    ),
    const SizedBox(height: 20),
    Btn(
      'Back to settings',
      primary: true,
      onTap: () => widget.s.exportPhase.value = ExportPhase.idle,
    ),
  ];
}

Future<void> showExport(
  BuildContext context,
  Session s,
  bool phone, {
  List<Map<String, dynamic>> several = const [],
}) {
  if (s.playing.value) s.togglePlay();
  if (phone) {
    return Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => Scaffold(
          body: SafeArea(
            child: Align(
              alignment: Alignment.topCenter,
              child: ExportView(s, phone: true, several: several),
            ),
          ),
        ),
      ),
    );
  }
  return showDialog(
    context: context,
    barrierDismissible: false,
    builder: (_) => Dialog(
      child: SizedBox(
        width: 460,
        child: ExportView(s, phone: false, several: several),
      ),
    ),
  );
}

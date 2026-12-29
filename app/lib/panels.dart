import 'dart:async';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/scheduler.dart' show Ticker;
import 'package:material_ui/material_ui.dart' hide Clip;

import 'captions.dart';
import 'gallery.dart';
import 'maker.dart';
import 'platform.dart';
import 'search.dart';
import 'session.dart';
import 'ui.dart';

/// The files the user picked; says so if they could not be fetched.
Future<List<String>> chooseMedia(
  BuildContext context,
  Session s, {
  bool soundOnly = false,
  bool picturesOnly = false,
  String kind = 'both',
  bool single = false,
}) async {
  try {
    if (!soundOnly && phonePictures != null) {
      final chosen = await pickPictures(context, kind: kind, single: single);
      if (chosen != null) return chosen;
    }
    return await pickMedia(
      soundOnly: soundOnly,
      picturesOnly: picturesOnly || kind != 'both',
    );
  } on FileSystemException catch (e) {
    s.say(e.message);
    return [];
  }
}

/// Covers the editor while the microphone is on, leaving the picture in view.
Future<void> showRecorder(BuildContext context, Session s) => showDialog(
  context: context,
  barrierDismissible: false,
  barrierColor: Colors.transparent,
  builder: (_) => _Recorder(s),
);

/// Covers the editor while the screen is recorded.
Future<void> showScreenRecorder(BuildContext context, Session s) => showDialog(
  context: context,
  barrierDismissible: false,
  builder: (_) => _ScreenRecorder(s),
);

class _ScreenRecorder extends StatefulWidget {
  const _ScreenRecorder(this.s);
  final Session s;
  @override
  State<_ScreenRecorder> createState() => _ScreenRecorderState();
}

class _ScreenRecorderState extends State<_ScreenRecorder> {
  @override
  void initState() {
    super.initState();
    widget.s.screen.addListener(_closed);
  }

  @override
  void dispose() {
    widget.s.screen.removeListener(_closed);
    super.dispose();
  }

  void _closed() {
    if (mounted && widget.s.screen.value == null) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: false,
    child: AlertDialog(
      title: Row(
        children: [
          const Ico('screen', color: C.danger),
          const SizedBox(width: 10),
          Expanded(child: Text(tr('Recording the screen'), style: heading)),
          ValueListenableBuilder(
            valueListenable: widget.s.screen,
            builder: (_, now, _) =>
                Text(short(timeOf(now ?? 0)), style: digits),
          ),
        ],
      ),
      content: SizedBox(
        width: 420,
        child: Text(
          tr(
            'Go to what you want to show. When you are done, come back here and keep the video.',
          ),
          style: TextStyle(height: 1.5),
        ),
      ),
      actions: [
        Btn(
          'Discard',
          icon: 'trash',
          onTap: () => widget.s.stopScreenRecording(discard: true),
        ),
        Btn(
          'Keep',
          icon: 'check',
          primary: true,
          onTap: widget.s.stopScreenRecording,
        ),
      ],
    ),
  );
}

class _Recorder extends StatefulWidget {
  const _Recorder(this.s);
  final Session s;
  @override
  State<_Recorder> createState() => _RecorderState();
}

class _RecorderState extends State<_Recorder> {
  @override
  void initState() {
    super.initState();
    widget.s.recording.addListener(_closed);
  }

  @override
  void dispose() {
    widget.s.recording.removeListener(_closed);
    super.dispose();
  }

  /// Leaving the app or losing the microphone also ends a recording.
  void _closed() {
    if (mounted && widget.s.recording.value == null) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (done, _) {
      if (!done) widget.s.stopRecording();
    },
    child: Dialog(
      alignment: Alignment.bottomCenter,
      insetPadding: const EdgeInsets.all(16),
      child: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: ValueListenableBuilder(
            valueListenable: widget.s.recording,
            builder: (context, now, _) => column([
              Row(
                children: [
                  const Ico('mic', color: C.danger),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      tr('Recording'),
                      style: TextStyle(fontWeight: FontWeight.w600),
                    ),
                  ),
                  Text(short(timeOf(now?.$1 ?? 0)), style: digits),
                ],
              ),
              if (widget.s.project?['script'] case final String text)
                if (text.trim().isNotEmpty) Prompter(text),
              LinearProgressIndicator(
                value: math.sqrt(now?.$2 ?? 0),
                minHeight: 6,
                color: C.accent,
                backgroundColor: C.raised,
                borderRadius: BorderRadius.circular(3),
                semanticsLabel: tr('Microphone level'),
              ),
              Row(
                children: [
                  Expanded(
                    child: Btn(
                      'Discard',
                      icon: 'trash',
                      onTap: () => widget.s.stopRecording(discard: true),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Btn(
                      'Keep',
                      icon: 'check',
                      primary: true,
                      onTap: widget.s.stopRecording,
                    ),
                  ),
                ],
              ),
            ]),
          ),
        ),
      ),
    ),
  );
}

/// Text that moves past at the speed of speech. It can also be moved by hand.
class Prompter extends StatefulWidget {
  const Prompter(this.text, {super.key});
  final String text;

  /// Words a minute, kept for the next recording.
  static int speed = 130;
  @override
  State<Prompter> createState() => _PrompterState();
}

class _PrompterState extends State<Prompter>
    with SingleTickerProviderStateMixin {
  static const height = 170.0;
  final _at = ScrollController();
  late final Ticker _ticker;
  late final _words = RegExp(r'\S+').allMatches(widget.text).length;
  Duration _last = Duration.zero;

  @override
  void initState() {
    super.initState();
    _ticker = createTicker(_move)..start();
  }

  void _move(Duration now) {
    final by = (now - _last).inMicroseconds / 1e6;
    _last = now;
    if (!_at.hasClients || _at.position.isScrollingNotifier.value) return;
    final end = _at.position.maxScrollExtent;
    final seconds = _words / Prompter.speed * 60;
    _at.jumpTo((_at.offset + end * by / seconds).clamp(0, end));
  }

  @override
  void dispose() {
    _ticker.dispose();
    _at.dispose();
    super.dispose();
  }

  void _faster(int by) =>
      setState(() => Prompter.speed = (Prompter.speed + by).clamp(60, 300));

  @override
  Widget build(BuildContext context) => column([
    SizedBox(
      height: height,
      child: SingleChildScrollView(
        controller: _at,
        // Begins and ends in the middle.
        padding: const EdgeInsets.symmetric(vertical: height / 2 - 16),
        child: Text(
          widget.text,
          style: const TextStyle(fontSize: 22, height: 1.4),
        ),
      ),
    ),
    Row(
      children: [
        Expanded(
          child: Text(tr('${Prompter.speed} words a minute'), style: small),
        ),
        Btn('Slower', onTap: () => _faster(-10)),
        const SizedBox(width: 8),
        Btn('Faster', onTap: () => _faster(10)),
      ],
    ),
  ]);
}

/// Which property editors make sense for a clip.
bool isSound(Session s, Clip c) => s.trackOf(c).kind == 'audio';
bool hasSound(Session s, Clip c) =>
    c.isFilm ||
    c.media != null &&
        c.media!['frozen'] != true &&
        (s.assetOf(c)?.hasAudio ?? false);
bool hasSpeed(Session s, Clip c) =>
    c.media != null &&
    c.media!['frozen'] != true &&
    s.assetOf(c)?.kind != 'image';

/// The clip a transition would lead into.
Clip? cutTarget(Session s) {
  bool ok(Clip c) {
    final t = s.trackOf(c);
    final i = t.clips.indexWhere((x) => x.id == c.id);
    return t.kind != 'audio' && i > 0 && t.clips[i - 1].end == c.start;
  }

  final c = s.clip;
  if (c != null && ok(c)) return c;
  final cuts = s.tracks.first.clips.skip(1).toList();
  if (cuts.isEmpty) return null;
  final at = s.playhead.value;
  return cuts.reduce(
    (a, b) => (a.start - at).abs() <= (b.start - at).abs() ? a : b,
  );
}

Widget column(List<Widget> children) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  mainAxisSize: MainAxisSize.min,
  children: [
    for (final c in children)
      Padding(padding: const EdgeInsets.only(bottom: 12), child: c),
  ],
);

// ---- Library panels ----

class MediaPanel extends StatefulWidget {
  const MediaPanel(this.s, {super.key, this.soundOnly = false});
  final Session s;
  final bool soundOnly;
  @override
  State<MediaPanel> createState() => _MediaPanelState();
}

class _MediaPanelState extends State<MediaPanel> {
  String kind = 'all', query = '';
  bool hear = false, spoken = true;
  String from = 'own';

  /// Whether what is chosen goes over the film instead of into it.
  bool over = false;

  Future<void> _record() async {
    // Keeps a script that is still being written.
    FocusManager.instance.primaryFocus?.unfocus();
    await Future<void>.delayed(Duration.zero);
    if (await widget.s.record(silent: !hear) && mounted) {
      await showRecorder(context, widget.s);
    }
  }

  Future<void> _screen() async {
    if (await widget.s.recordScreen(sound: spoken) && mounted) {
      await showScreenRecorder(context, widget.s);
    }
  }

  Future<void> _film() async {
    try {
      widget.s.import(await film(), here: true);
    } on FileSystemException catch (e) {
      widget.s.say(e.message);
    }
  }

  Future<void> _import() async {
    final files = await chooseMedia(
      context,
      widget.s,
      soundOnly: widget.soundOnly,
    );
    if (!widget.s.isOpen) return;
    over
        ? widget.s.import(files, over: true)
        : widget.s.import(files, here: true);
  }

  /// Uses only the sound of a video, such as one filmed at a concert.
  Future<void> _soundOf() async {
    final files = await chooseMedia(context, widget.s, kind: 'video');
    if (!widget.s.isOpen) return;
    widget.s.import(files, soundOnly: true, at: widget.s.playhead.value);
  }

  Future<void> _relink(Asset a) async {
    final paths = await chooseMedia(context, widget.s, single: true);
    if (paths.isEmpty) return;
    if (widget.s.run('relink', {'asset': a.id, 'path': paths.first}) != null) {
      widget.s.relinked(a.id);
      widget.s.say('Relinked ${a.name}');
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.s;
    final all = s.assets.values
        .where((a) => !widget.soundOnly || a.kind == 'audio')
        .toList();
    final shown = all.where(
      (a) =>
          (kind == 'all' || a.kind == kind) &&
          a.name.toLowerCase().contains(query.toLowerCase()),
    );
    if (widget.soundOnly && from != 'own') {
      return column([
        _which(),
        switch (from) {
          'songs' => SongSearch(widget.s),
          'music' => _music(),
          _ => _effects(),
        },
      ]);
    }
    return column([
      if (widget.soundOnly) ...[
        _which(),
        RowGroup(color: C.raised, [
          ListRow(
            icon: 'folder',
            title: 'Import sound',
            about: 'Music and recordings saved as files',
            onTap: _import,
          ),
          ListRow(
            icon: 'media',
            title: 'Sound from a video',
            about: 'Takes only the sound, not the picture',
            onTap: _soundOf,
          ),
          ListRow(
            icon: 'mic',
            title: 'Record voice',
            about: 'Speak over your film',
            onTap: _record,
          ),
        ]),
        Field(
          s.project!['script'] ?? '',
          (v) => s.edit('script', {'text': v}),
          label: 'Text to read out',
          hint: 'Text to read out while recording. It moves past as you speak.',
          lines: 3,
        ),
        if (!s.isEmpty)
          toggle(
            'Hear the film while recording. Use headphones, or the microphone picks it up.',
            hear,
            (v) => setState(() => hear = v),
          ),
      ] else ...[
        if (!s.isEmpty)
          Seg(
            const {false: 'As the next clip', true: 'On top of the film'},
            over,
            (v) => setState(() => over = v),
          ),
        Btn(
          phonePictures == null ? 'Import' : 'Add videos and photos',
          icon: 'plus',
          primary: true,
          onTap: _import,
        ),
        if (Platform.isAndroid)
          Btn('Film with the camera', icon: 'media', onTap: _film),
        if (s.screenBy != null) ...[
          Btn('Record the screen', icon: 'screen', onTap: _screen),
          toggle(
            'Record what you say, too',
            spoken,
            (v) => setState(() => spoken = v),
          ),
        ],
      ],
      if (all.isEmpty)
        widget.soundOnly
            ? const Empty('Added sound starts at the playhead.')
            : const EmptyState(
                'media',
                'Nothing added yet',
                'Choose as many videos and photos as you like. They go into your film right away and never leave this device.',
              )
      else ...[
        Label(widget.soundOnly ? 'Sounds in this project' : 'In this project'),
        if (!widget.soundOnly)
          const Empty('Tap one to use it once more in your film.'),
        if (all.length > 6)
          Field(
            query,
            (_) {},
            label: 'Search media',
            hint: 'Search media',
            onChanged: (v) => setState(() => query = v),
          ),
        if (!widget.soundOnly && all.map((a) => a.kind).toSet().length > 1)
          Seg(
            const {
              'all': 'All',
              'video': 'Video',
              'image': 'Photo',
              'audio': 'Sound',
            },
            kind,
            (v) => setState(() => kind = v),
          ),
        if (shown.isEmpty) const Empty('Nothing matches.'),
        if (widget.soundOnly)
          for (final a in shown) _sound(a)
        else
          TileGrid([for (final a in shown) _tile(a)]),
      ],
    ]);
  }

  Widget _which() => Seg(
    const {
      'own': 'Yours',
      'songs': 'Songs',
      'music': 'Composed',
      'effects': 'Effects',
    },
    from,
    (v) => setState(() => from = v),
  );

  Widget _music() => column([
    const Empty(
      'Composed on this device for your film. It starts at the playhead and ends with the film. Free to use anywhere.',
    ),
    ValueListenableBuilder(
      valueListenable: widget.s.composing,
      builder: (_, busy, _) => column([
        if (busy) Text(tr('Composing…'), style: small),
        for (final x in (widget.s.options['music'] as List).cast<String>())
          _row(
            title(x),
            _moods[x],
            busy ? null : () => widget.s.addMusic(x),
            music: x,
          ),
      ]),
    ),
  ]);
  static const _moods = {
    'sunrise': 'Warm and calm',
    'sidewalk': 'Laid-back beat',
    'neon': 'Night drive',
    'holiday': 'Bright and cheerful',
    'drift': 'Slow and dreamy',
    'runway': 'Driving dance beat',
    'suspense': 'Dark and tense',
    'tiptoe': 'Playful',
  };

  Widget _effects() => column([
    for (final x in (widget.s.options['sounds'] as List).cast<String>())
      _row(title(x), null, () => widget.s.addSound(x), sound: x),
  ]);

  Widget _tile(Asset a) {
    final s = widget.s;
    final gone = s.missing.contains(a.id);
    final tile = Tile(
      label: a.name,
      onTap: () =>
          gone ? _relink(a) : s.addMedia(a, overlay: over && a.kind != 'audio'),
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (gone)
            Center(
              child: Text(
                tr('Missing. Tap to find it'),
                textAlign: TextAlign.center,
                style: TextStyle(fontSize: 11, color: C.danger),
              ),
            )
          else if (a.kind == 'audio')
            const Center(child: Ico('audio', size: 24, color: C.quiet))
          else if (s.thumbs[a.id] case final Strip strip)
            CustomPaint(painter: _ThumbPainter(strip)),
          Positioned(
            right: 6,
            bottom: 6,
            child: badge(a.kind == 'image' ? 'Photo' : short(a.duration)),
          ),
          if (s.uses(a) case final int n when n > 0)
            Positioned(
              left: 6,
              bottom: 6,
              child: badge(n == 1 ? 'Used' : 'Used $n×'),
            ),
        ],
      ),
    );
    // Above the grid there is a choice for that, large enough for fingers.
    if (gone || touch || a.kind == 'audio') return tile;
    // Beside the tile, not in it: a tile is one thing for screen readers.
    return Stack(
      children: [
        tile,
        Positioned(
          right: 2,
          top: 2,
          child: Container(
            decoration: BoxDecoration(
              color: C.ink.withValues(alpha: 0.7),
              borderRadius: BorderRadius.circular(8),
            ),
            child: IconBtn(
              'over',
              'Add ${a.name} as overlay',
              size: 26,
              iconSize: 14,
              onTap: () => s.addMedia(a, overlay: true),
            ),
          ),
        ),
      ],
    );
  }

  Widget _sound(Asset a) =>
      _row(a.name, short(a.duration), () => widget.s.addMedia(a), asset: a.id);

  /// A sound to listen to or add.
  Widget _row(
    String name,
    String? length,
    VoidCallback? add, {
    String? asset,
    String? sound,
    String? music,
  }) => Container(
    padding: const EdgeInsets.all(4),
    decoration: BoxDecoration(
      color: C.raised,
      borderRadius: BorderRadius.circular(10),
    ),
    child: Row(
      children: [
        ValueListenableBuilder(
          valueListenable: widget.s.trial,
          builder: (_, now, _) {
            final on = now != null && now == (asset ?? sound ?? music);
            return IconBtn(
              on ? 'pause' : 'play',
              on ? 'Stop $name' : 'Listen to $name',
              color: on ? C.accent : C.text,
              onTap: () =>
                  widget.s.tryOut(asset: asset, sound: sound, music: music),
            );
          },
        ),
        const SizedBox(width: 6),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                tr(name),
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
              if (length != null) Text(length, style: small),
            ],
          ),
        ),
        IconBtn('plus', 'Add $name', onTap: add),
      ],
    ),
  );
}

Widget badge(String text) => Container(
  padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
  decoration: BoxDecoration(
    color: const Color(0xD9111318),
    borderRadius: BorderRadius.circular(5),
  ),
  child: Text(
    text,
    style: const TextStyle(
      fontSize: 11,
      fontWeight: FontWeight.w600,
      color: C.text,
    ),
  ),
);

class _ThumbPainter extends CustomPainter {
  _ThumbPainter(this.strip);
  final Strip strip;
  @override
  void paint(Canvas canvas, Size size) {
    final w = strip.image.width / strip.tiles,
        h = strip.image.height.toDouble();
    final fit = applyBoxFit(BoxFit.cover, Size(w, h), size);
    canvas.drawImageRect(
      strip.image,
      Alignment.center.inscribe(fit.source, Offset.zero & Size(w, h)),
      Offset.zero & size,
      Paint()..filterQuality = FilterQuality.medium,
    );
  }

  @override
  bool shouldRepaint(_ThumbPainter old) => old.strip != strip;
}

/// Ready-made text looks. `props` places the clip.
const textStyles = <(String, Map<String, dynamic>, Map<String, dynamic>)>[
  ('Plain', {'text': 'Your text', 'bold': false, 'size': 0.09}, {}),
  ('Heavy', {'text': 'Your text', 'bold': true, 'size': 0.13}, {}),
  (
    'Boxed',
    {
      'text': 'Your text',
      'size': 0.08,
      'color': [0.08, 0.09, 0.04, 1.0],
      'background': [1.0, 1.0, 1.0, 1.0],
    },
    {},
  ),
  (
    'Outline',
    {
      'text': 'Your text',
      'size': 0.12,
      'color': [0.84, 0.93, 0.31, 1.0],
      'outline': 0.08,
      'outline_color': [0.07, 0.07, 0.09, 1.0],
    },
    {},
  ),
  (
    'Lower third',
    {
      'text': 'Name\nWhat they do',
      'size': 0.055,
      'align': 'left',
      'background': [0.07, 0.07, 0.09, 0.85],
    },
    {'x': -0.3, 'y': 0.34, 'anim_in': 'slide_right'},
  ),
  (
    'Marker',
    {
      'text': 'Your text',
      'size': 0.08,
      'color': [0.08, 0.09, 0.04, 1.0],
      'background': [0.84, 0.93, 0.31, 1.0],
    },
    {'anim_in': 'pop'},
  ),
  (
    'Quote',
    {
      'text': '“Something worth\nrepeating”',
      'size': 0.08,
      'bold': false,
      'italic': true,
      'shadow': 0.6,
    },
    {'anim_in': 'fade', 'anim_out': 'fade'},
  ),
  ('Shadow', {'text': 'Your text', 'size': 0.12, 'shadow': 0.9}, {}),
  (
    'Neon',
    {
      'text': 'Your text',
      'size': 0.12,
      'color': [1.0, 0.93, 0.98, 1.0],
      'glow': 0.9,
      'glow_color': [1.0, 0.2, 0.65, 1.0],
    },
    {},
  ),
  (
    'Sunset',
    {
      'text': 'Your text',
      'size': 0.13,
      'color': [1.0, 0.82, 0.3, 1.0],
      'color2': [0.96, 0.27, 0.45, 1.0],
      'shadow': 0.3,
    },
    {},
  ),
  ('Arch', {'text': 'Your text up here', 'size': 0.09, 'bend': 0.6}, {}),
  (
    'Rising',
    {'text': 'Your text', 'size': 0.12, 'reveal': 'rise', 'reveal_by': 0.4},
    {},
  ),
  (
    'Falling in',
    {
      'text': 'Your text',
      'size': 0.12,
      'color': [1.0, 0.85, 0.1, 1.0],
      'outline': 0.08,
      'outline_color': [0.07, 0.07, 0.09, 1.0],
      'reveal': 'drop',
      'reveal_by': 0.4,
    },
    {},
  ),
  (
    'Film title',
    {
      'text': 'A FILM BY YOU',
      'size': 0.07,
      'bold': false,
      'spacing': 0.35,
      'reveal': 'appear',
      'reveal_by': 0.6,
    },
    {'anim_out': 'fade'},
  ),
  (
    'Typed note',
    {
      'text': 'Dear diary, today…',
      'size': 0.07,
      'bold': false,
      'color': [0.12, 0.12, 0.16, 1.0],
      'background': [0.98, 0.95, 0.86, 1.0],
      'reveal': 'typewriter',
      'reveal_by': 0.6,
    },
    {'rotation': -3.0},
  ),
  (
    'Comic',
    {
      'text': 'WOW!',
      'size': 0.2,
      'italic': true,
      'color': [1.0, 0.86, 0.12, 1.0],
      'color2': [1.0, 0.42, 0.12, 1.0],
      'outline': 0.12,
      'outline_color': [0.07, 0.07, 0.09, 1.0],
    },
    {'rotation': -8.0, 'anim_in': 'pop', 'anim_loop': 'wiggle'},
  ),
  (
    'Ice',
    {
      'text': 'Your text',
      'size': 0.13,
      'color': [0.94, 0.99, 1.0, 1.0],
      'color2': [0.35, 0.72, 1.0, 1.0],
      'glow': 0.5,
      'glow_color': [0.3, 0.7, 1.0, 1.0],
    },
    {},
  ),
  (
    'Spoken words',
    {
      'text': 'Each word lights up as it is said',
      'size': 0.08,
      'outline': 0.06,
      'outline_color': [0.07, 0.07, 0.09, 1.0],
      'reveal': 'highlight',
    },
    {'y': 0.3},
  ),
  (
    'Subscribe',
    {
      'text': 'SUBSCRIBE',
      'size': 0.07,
      'color': [1.0, 1.0, 1.0, 1.0],
      'background': [0.86, 0.12, 0.16, 1.0],
    },
    {'y': 0.34, 'anim_in': 'drop', 'anim_loop': 'heartbeat'},
  ),
  (
    'Lamp',
    {
      'text': 'OPEN',
      'size': 0.16,
      'color': [0.9, 1.0, 0.95, 1.0],
      'glow': 1.0,
      'glow_color': [0.1, 0.95, 0.6, 1.0],
    },
    {'anim_in': 'flicker', 'anim_loop': 'flicker'},
  ),
  (
    'Turning',
    {'text': 'Your text', 'size': 0.14, 'shadow': 0.5},
    {'anim_in': 'turn', 'anim_loop': 'lean'},
  ),
];

class TextPanel extends StatelessWidget {
  const TextPanel(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => column([
    TileGrid([
      for (final (name, style, props) in textStyles)
        Tile(
          label: name,
          onTap: () {
            final at = s.playhead.value;
            final done = s.edit('add_text', {
              'at': at,
              'style': style,
              'props': props,
            });
            // Past the entrance, so the new text can be seen.
            if (done && props.containsKey('anim_in')) {
              s.seek(at + flicks ~/ 2);
            }
          },
          child: Center(child: _sample(style)),
        ),
    ]),
  ]);

  Widget _sample(Map<String, dynamic> j) {
    final fill = fromRgba(j['color'] ?? const [1.0, 1.0, 1.0, 1.0]);
    final style = TextStyle(
      fontSize: 17,
      color: fill,
      fontWeight: j['bold'] == false ? FontWeight.w400 : FontWeight.w700,
      fontStyle: j['italic'] == true ? FontStyle.italic : null,
      shadows: [
        if (j['shadow'] != null)
          const Shadow(offset: Offset(1, 2), blurRadius: 3),
        if (j['glow'] != null)
          Shadow(color: fromRgba(j['glow_color']), blurRadius: 10),
      ],
    );
    final back = j['background'];
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
      decoration: back == null
          ? null
          : BoxDecoration(
              color: fromRgba(back),
              borderRadius: BorderRadius.circular(4),
            ),
      child: Stack(
        children: [
          if (j['outline'] != null)
            Text(
              tr('Title'),
              style: style.copyWith(
                color: null,
                foreground: Paint()
                  ..style = PaintingStyle.stroke
                  ..strokeWidth = 4
                  ..color = Colors.black,
              ),
            ),
          Text(tr('Title'), style: style),
        ],
      ),
    );
  }
}

/// Languages for writing captions, reading aloud and translating, by two-letter code.
const languages = {
  '': 'Automatic',
  'ar': 'Arabic',
  'bn': 'Bengali',
  'bg': 'Bulgarian',
  'ca': 'Catalan',
  'zh': 'Chinese',
  'hr': 'Croatian',
  'cs': 'Czech',
  'da': 'Danish',
  'nl': 'Dutch',
  'en': 'English',
  'et': 'Estonian',
  'fi': 'Finnish',
  'fr': 'French',
  'de': 'German',
  'el': 'Greek',
  'gu': 'Gujarati',
  'he': 'Hebrew',
  'hi': 'Hindi',
  'hu': 'Hungarian',
  'id': 'Indonesian',
  'it': 'Italian',
  'ja': 'Japanese',
  'kn': 'Kannada',
  'ko': 'Korean',
  'lv': 'Latvian',
  'lt': 'Lithuanian',
  'ms': 'Malay',
  'ml': 'Malayalam',
  'mr': 'Marathi',
  'no': 'Norwegian',
  'fa': 'Persian',
  'pl': 'Polish',
  'pt': 'Portuguese',
  'pa': 'Punjabi',
  'ro': 'Romanian',
  'ru': 'Russian',
  'sr': 'Serbian',
  'sk': 'Slovak',
  'sl': 'Slovenian',
  'es': 'Spanish',
  'sw': 'Swahili',
  'sv': 'Swedish',
  'ta': 'Tamil',
  'te': 'Telugu',
  'th': 'Thai',
  'tr': 'Turkish',
  'uk': 'Ukrainian',
  'ur': 'Urdu',
  'vi': 'Vietnamese',
};

/// The languages last chosen for captions and for reading aloud.
final spoken = ValueNotifier(''), voice = ValueNotifier('');

/// What captions are translated into, and whether the original stays above.
final translated = ValueNotifier('en'), bilingual = ValueNotifier(false);

/// The shortest pause to cut out, in seconds.
final pause = ValueNotifier(0.6);

/// How many beats a clip lasts when pictures are cut to them.
final everyBeat = ValueNotifier(4);

Widget _language(
  String label,
  ValueNotifier<String> choice, [
  Iterable<dynamic>? only,
  bool automatic = true,
]) => ValueListenableBuilder(
  valueListenable: choice,
  builder: (_, now, _) => Pick(
    label,
    [
      for (final e in languages.entries)
        if (e.key == '' ? automatic : only == null || only.contains(e.key))
          e.value,
    ],
    languages[now]!,
    (v) => choice.value = languages.keys.firstWhere((k) => languages[k] == v),
  ),
);

String? _code(ValueNotifier<String> v) => v.value.isEmpty ? null : v.value;

/// Other words for some, in every caption of a track.
class _Reword extends StatefulWidget {
  const _Reword(this.s, this.track);
  final Session s;
  final Track track;
  @override
  State<_Reword> createState() => _RewordState();
}

class _RewordState extends State<_Reword> {
  String find = '', instead = '';
  @override
  Widget build(BuildContext context) => column([
    const Label('Find and replace'),
    Field(
      find,
      (v) => find = v,
      label: 'Words to find',
      hint: 'Words to find',
      onChanged: (v) => setState(() => find = v),
    ),
    Field(
      instead,
      (v) => instead = v,
      label: 'Words to write instead',
      hint: 'Words to write instead',
      onChanged: (v) => instead = v,
    ),
    Btn(
      'Replace in all captions',
      icon: 'check',
      onTap: find.isEmpty
          ? null
          : () => widget.s.edit('reword', {
              'track': widget.track.id,
              'find': find,
              'with': instead,
            }),
    ),
  ]);
}

class CaptionsPanel extends StatelessWidget {
  const CaptionsPanel(this.s, {super.key});
  final Session s;

  Widget _write() => ValueListenableBuilder(
    valueListenable: s.transcribing,
    builder: (_, done, _) {
      if (done != null) {
        return column([
          Text(tr('Working… ${percent(done)}'), style: small),
          LinearProgressIndicator(
            value: done,
            minHeight: 6,
            color: C.accent,
            backgroundColor: C.raised,
            borderRadius: BorderRadius.circular(3),
          ),
          Btn('Stop', icon: 'x', onTap: () => s.run('stop_transcribing')),
        ]);
      }
      final c = s.clip;
      final one = c != null && hasSound(s, c);
      return column([
        ValueListenableBuilder(
          valueListenable: spoken,
          builder: (_, now, _) => _lacking.contains(now)
              ? _addLanguage(now)
              : Btn(
                  one
                      ? 'Write captions for this clip'
                      : 'Write captions from speech',
                  icon: 'mic',
                  primary: true,
                  onTap: s.isEmpty
                      ? null
                      : () => s.transcribe(one ? c : null, _code(spoken)),
                ),
        ),
        _language('Spoken language', spoken, [
          ...s.options['speech'] as List,
          ..._lacking,
        ]),
        ValueListenableBuilder(
          valueListenable: spoken,
          builder: (_, now, _) => _remove(_fileFor(now)),
        ),
        // It also writes the languages that are built in more exactly.
        ValueListenableBuilder(
          valueListenable: spoken,
          builder: (_, now, _) =>
              _lacking.contains(now) || _fileFor('uk')?['added'] != false
              ? const SizedBox.shrink()
              : _add(
                  _fileFor('uk')!,
                  'Fewer mistakes, and 15 more languages, with one extra file',
                ),
        ),
        const Empty(
          'Made on this device. Works best with clear speech; check names and numbers afterwards.',
        ),
      ]);
    },
  );

  /// Languages that need a file of their own first.
  List get _lacking => s.options['more_speech'] as List;

  Widget _addLanguage(String code) =>
      _add(_fileFor(code)!, 'This language needs one extra file');

  /// The file that a language needs, or that it was added with.
  Map? _fileFor(String code) => (s.options['files'] as List)
      .cast<Map>()
      .where((f) => (f['languages'] as List).contains(code))
      .firstOrNull;

  Map get _translation => (s.options['files'] as List).cast<Map>().firstWhere(
    (f) => f['name'] == 'translation',
  );

  static String _mb(Map file) => '${((file['size'] as int) / 1e6).round()} MB';

  Widget _add(Map file, String why) => ValueListenableBuilder(
    valueListenable: s.adding,
    builder: (_, busy, _) => column([
      Btn(
        busy ? 'Checking the file…' : 'Add the extra file',
        icon: 'plus',
        onTap: busy ? null : _pickLanguage,
      ),
      Empty(
        '${tr(why)} (${_mb(file)}).\n${tr('Download it once from “Language files” on the release page of ClipCraft, then add it here.')}\n${file['file']}',
      ),
    ]),
  );

  Widget _remove(Map? file) => file == null || file['added'] != true
      ? const SizedBox.shrink()
      : Btn(
          'Remove the extra file (${_mb(file)})',
          icon: 'trash',
          onTap: () => s.removeLanguage(file['name']),
        );

  Widget _translate(Track t) => ListenableBuilder(
    listenable: Listenable.merge([s.transcribing, translated, bilingual]),
    builder: (_, _) => column([
      const Label('Translate'),
      if (_translation['added'] != true)
        _add(_translation, 'Translating needs one extra file')
      else ...[
        _language('Into', translated, s.options['translations'] as List, false),
        Seg(
          const {false: 'Instead', true: 'Below the original'},
          bilingual.value,
          (v) => bilingual.value = v,
        ),
        Btn(
          'Translate these captions',
          icon: 'caption',
          onTap: s.transcribing.value != null
              ? null
              : () => s.translate(t, translated.value, below: bilingual.value),
        ),
        const Empty(
          'A first draft made on this device. Read it through before you use it.',
        ),
        _remove(_translation),
      ],
    ]),
  );

  Future<void> _pickLanguage() async {
    try {
      final path = await pickAny();
      if (path == null) return;
      s.spokenLanguage = (l) => spoken.value = l;
      s.addLanguage(path);
    } on Exception {
      s.say('That file could not be read');
    }
  }

  /// The captions: those chosen, or the track with most of them. Projects from before tracks said
  /// what they hold may have them on any track of texts.
  Track? get track {
    final c = s.clip;
    if (c?.text != null) return s.trackOf(c!);
    final texts = s.tracks.where((t) => t.kind == 'text');
    final marked = texts.where((t) => t.captions);
    return (marked.isEmpty ? texts : marked).fold<Track?>(
      null,
      (a, b) => a == null || b.clips.length > a.clips.length ? b : a,
    );
  }

  Future<void> _import() async {
    try {
      final text = await pickCaptions();
      if (text == null) return;
      final cues = parseCaptions(text);
      s.edit('add_captions', {
        'items': [
          for (final c in cues)
            {'start': c.start, 'end': c.end, 'text': c.text},
        ],
        'style': captionStyle,
      });
    } on Exception {
      s.say('That caption file could not be read');
    }
  }

  Future<void> _export(Track t) async {
    try {
      final done = await saveText(
        '${s.name}.srt',
        writeSrt([for (final c in t.clips) Cue(c.start, c.end, c.words)]),
      );
      if (done) s.say('Captions saved');
    } on FileSystemException {
      s.say('Could not write to that folder');
    }
  }

  Widget _line(Clip c) => Row(
    children: [
      TextButton(
        onPressed: () {
          s.seek(c.start);
          s.selected = c.id;
        },
        style: TextButton.styleFrom(
          padding: const EdgeInsets.symmetric(horizontal: 6),
          minimumSize: const Size(52, 36),
        ),
        child: Text(
          short(c.start),
          style: digits.copyWith(
            color: c.id == s.selected ? C.accent : C.quiet,
          ),
        ),
      ),
      Expanded(
        child: Field(
          c.text!['text'],
          label: 'Caption text',
          (v) => s.edit('style', {
            'clip': c.id,
            'patch': {'text': v},
          }),
        ),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final t = track;
    return column([
      if ((s.options['speech'] as List).isNotEmpty) _write(),
      Btn(
        'Add a caption here',
        icon: 'plus',
        primary: (s.options['speech'] as List).isEmpty,
        onTap: () => s.edit('add_text', {
          'at': s.playhead.value,
          'style': {...captionStyle, 'text': 'Caption'},
          'props': {'y': 0.36},
        }),
      ),
      Btn('Import SRT or VTT', icon: 'folder', onTap: _import),
      if (t == null)
        const Empty('Captions you add or import appear here, ready to edit.')
      else ...[
        LazyRows(
          ids: [for (final c in t.clips) c.id],
          height: math.max(
            48,
            MediaQuery.textScalerOf(context).scale(13) * 1.5 + 20,
          ),
          gap: 8,
          row: (i) => _line(t.clips[i]),
        ),
        Btn('Export SRT', icon: 'get', onTap: () => _export(t)),
        _Reword(s, t),
        _translate(t),
      ],
    ]);
  }
}

const _emoji =
    '😀 😂 🤣 😊 😍 🥰 😘 😎 🤩 🥳 😜 🤔 😮 😱 😢 😭 😡 🤯 😴 🙄 😇 🤗 🤫 🥺 '
    '👍 👎 👏 🙌 🙏 💪 👋 👉 👆 👇 ✌️ 🤞 👀 🧠 ❤️ 🧡 💛 💚 💙 💜 💔 💯 💥 💫 '
    '🔥 ✨ ⭐ 🌈 ☀️ 🌙 ⚡ ❄️ 🌊 🌸 🌴 🎉 🎁 🎂 🎵 🎬 📸 🏆 🎯 🚀 ✈️ 🚗 🏠 💡 '
    '💰 ⏰ 📍 ✅ ❌ ❓ ❗ ➡️ 🐶 🐱 🦋 🍕 🍔 ☕ 🍎 ⚽';

class StickerPanel extends StatefulWidget {
  const StickerPanel(this.s, {super.key});
  final Session s;
  @override
  State<StickerPanel> createState() => _StickerPanelState();
}

class _StickerPanelState extends State<StickerPanel> {
  String kind = 'own';
  String moves = 'none';

  /// Whether GIPHY can be searched: there is a key for it.
  bool online = false;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    final has = await widget.s.online.key('giphy') != null;
    if (mounted) setState(() => online = has);
  }

  void _add(String op, Map<String, dynamic> what) => widget.s.edit(op, {
    'at': widget.s.playhead.value,
    ...what,
    'props': {'anim_loop': moves},
  });

  @override
  Widget build(BuildContext context) => column([
    Seg(
      {
        'own': 'Stickers',
        if (online) 'giphy': 'GIPHY',
        'shapes': 'Shapes',
        'moving': 'Moving',
        'emoji': 'Emoji',
      },
      kind,
      (v) => setState(() => kind = v),
    ),
    if (kind == 'own')
      OwnStickers(widget.s)
    else if (kind == 'giphy')
      GifSearch(widget.s)
    else
      ..._own(),
  ]);

  List<Widget> _own() => [
    Pick(
      'Movement',
      (widget.s.options['loops'] as List).cast(),
      moves,
      (v) => setState(() => moves = v),
    ),
    if (kind == 'emoji')
      TileGrid(width: 58, most: 12, [
        for (final x in _emoji.split(' '))
          Tile(
            label: x,
            named: false,
            aspect: 1,
            onTap: () => _add('add_text', {
              'style': {'text': x, 'size': 0.3, 'bold': false},
            }),
            child: Center(
              child: Text(
                x,
                style: const TextStyle(
                  fontSize: 26,
                  fontFamily: 'Noto Color Emoji',
                ),
              ),
            ),
          ),
      ])
    else
      TileGrid(width: 84, [
        for (final x in (widget.s.options[kind] as List).cast<String>())
          Tile(
            label: title(x),
            aspect: 1,
            onTap: () =>
                _add('add_shape', {'shape': x, 'color': rgba(C.accent)}),
            child: Padding(
              padding: const EdgeInsets.all(18),
              child: look('shape_$x'),
            ),
          ),
      ]),
  ];
}

/// Moves the cut before [c]; everything else stays where it is.
Widget cutMover(Session s, Clip c) => column([
  const Label('Move the cut, in frames'),
  Row(
    children: [
      for (final n in const [-10, -1, 1, 10]) ...[
        if (n != -10) const SizedBox(width: 8),
        Expanded(
          child: Btn(
            n < 0 ? '−${-n}' : '+$n',
            side: 4,
            onTap: () => s.edit('roll', {'clip': c.id, 'by': n * s.frame}),
          ),
        ),
      ],
    ],
  ),
]);

class TransitionPanel extends StatelessWidget {
  const TransitionPanel(this.s, {super.key});
  final Session s;

  void _set(Clip c, String? kind) {
    if (s.edit('transition', {'clip': c.id, 'kind': kind}) && kind != null) {
      // Show the result straight away.
      s.seek(c.start + timeOf(0.25));
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = cutTarget(s);
    if (c == null) {
      return const Empty(
        'Transitions join two clips. Add a second clip to the main track first.',
      );
    }
    final now = c.transition;
    final max = secondsOf(c.duration).clamp(0.2, 3.0);
    return column([
      Empty(
        'For the cut at ${short(c.start)}. Tap the square between two clips to pick another.',
      ),
      if (s.before(c) != null) cutMover(s, c),
      if (now != null) ...[
        Dial(
          'Length',
          value: secondsOf(now['duration']),
          min: 0.1,
          max: max,
          show: (v) => '${v.toStringAsFixed(1)} s',
          group: s.group,
          onChanged: (v, g) => s.edit('transition', {
            'clip': c.id,
            'kind': now['kind'],
            'duration': timeOf(v),
          }, g),
        ),
        Row(
          children: [
            Expanded(
              child: Btn(
                'Every cut',
                icon: 'copy',
                onTap: () {
                  final g = s.group();
                  for (final x in s.tracks.first.clips.skip(1)) {
                    s.edit('transition', {
                      'clip': x.id,
                      'kind': now['kind'],
                      'duration': now['duration'],
                    }, g);
                  }
                },
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Btn('Remove', icon: 'trash', onTap: () => _set(c, null)),
            ),
          ],
        ),
      ],
      TileGrid([
        for (final x in (s.options['transitions'] as List).cast<String>())
          Tile(
            label: title(x),
            selected: now?['kind'] == x,
            onTap: () => _set(c, x),
            child: look('transition_$x'),
          ),
      ]),
    ]);
  }
}

/// Filters and effects: pick one, then its strength.
class LookPanel extends StatelessWidget {
  const LookPanel(this.s, this.kind, {super.key});
  final Session s;
  final String kind;
  @override
  Widget build(BuildContext context) {
    final c = s.target;
    if (c == null) return const Empty('Add a clip to the timeline first.');
    final now = c.props[kind] as String;
    return column([
      if (kind == 'effect') LayerButton(s),
      if (now != 'none')
        dial(
          s,
          c,
          '${kind}_amount',
          'Strength',
          0,
          1,
          percent,
          kind == 'effect' ? 0.5 : 1,
        ),
      if (kind == 'filter') _FileLooks(s, c),
      TileGrid([
        for (final x in (s.options['${kind}s'] as List).cast<String>())
          Tile(
            label: title(x),
            selected: now == x,
            onTap: () => s.setProp(c, kind, x),
            child: look('${kind}_$x'),
          ),
      ]),
    ]);
  }
}

/// Filters, effects and colours can also go over everything beneath them.
class LayerButton extends StatelessWidget {
  const LayerButton(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => s.clip?.isLayer ?? false
      ? Text(tr('Changes everything beneath the layer'), style: small)
      : column([
          if (_hidden)
            Text(
              tr('Changes the main clip. For another, tap that one first.'),
              style: small,
            ),
          Btn(
            'Add a layer over the film',
            icon: 'layer',
            onTap: s.isEmpty ? null : () => s.addLayer({}),
          ),
        ]);

  /// Whether nothing is chosen, and something may cover the clip that is changed.
  bool get _hidden =>
      s.clip == null &&
      s.tracks.any(
        (t) =>
            t.kind == 'overlay' &&
            t.clips.any(
              (c) => c.start <= s.playhead.value && c.end > s.playhead.value,
            ),
      );
}

/// Looks the user brought along as `.cube` files.
class _FileLooks extends StatelessWidget {
  const _FileLooks(this.s, this.c);
  final Session s;
  final Clip c;

  Future<void> _add() async {
    try {
      if (await pickLook() case (final name, final text)) {
        s.addLook(name, text, s.find(c.id));
      }
    } on Exception {
      s.say('That file could not be read');
    }
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: s.looks,
    builder: (_, looks, _) {
      final now = looks.where((l) => l.id == c.props['lut']).firstOrNull;
      return column([
        if (looks.isNotEmpty)
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(
                child: Pick(
                  'Look from a file',
                  ['', for (final l in looks) l.id],
                  now?.id ?? '',
                  (v) => s.setPropRaw(c, 'lut', v),
                  name: (id) =>
                      looks.where((l) => l.id == id).firstOrNull?.name ??
                      'None',
                ),
              ),
              if (now != null)
                IconBtn(
                  'trash',
                  'Delete ${now.name} from the app',
                  onTap: () => s.deleteLook(now.id),
                ),
            ],
          ),
        if (now != null)
          Dial(
            'Strength of the look',
            value: c.prop('lut_amount'),
            min: 0,
            max: 1,
            reset: 1,
            show: percent,
            group: s.group,
            onChanged: (v, g) => s.setPropRaw(c, 'lut_amount', v, g),
          ),
        Btn('Add a look (.cube)', icon: 'plus', onTap: _add),
      ]);
    },
  );
}

/// Shows what is said in a clip, to cut parts out by tapping their words.
Future<void> showWords(
  BuildContext context,
  Session s,
  Clip c,
  List<Cue> words,
) => showDialog(context: context, builder: (_) => WordCutter(s, c, words));

class WordCutter extends StatefulWidget {
  const WordCutter(this.s, this.c, this.words, {super.key});
  final Session s;
  final Clip c;
  final List<Cue> words;

  static final _filler = RegExp(
    r'^(u+[hm]+|e+[rh]m*|h+m+|m+h*m+|a+h+)$',
    caseSensitive: false,
  );
  static bool isFiller(String word) =>
      _filler.hasMatch(word.replaceAll(RegExp(r'[^\p{L}]', unicode: true), ''));

  /// The times to cut out for the words at [gone], one span for neighbours.
  static List<List<int>> spans(List<Cue> words, Set<int> gone) {
    final out = <List<int>>[];
    var last = 0;
    for (var i = 0; i < words.length; i++) {
      if (!gone.contains(i)) {
        last = words[i].end;
        continue;
      }
      final from = math.max(words[i].start, last);
      while (gone.contains(i + 1)) {
        i++;
      }
      // Up to the next word, so that no hole is left, unless there is a real pause.
      var to = words[i].end;
      if (i + 1 < words.length) {
        final next = words[i + 1].start;
        if (next - to < flicks ~/ 3) to = next;
      }
      if (to > from) out.add([from, to]);
      last = math.max(last, to);
    }
    return out;
  }

  @override
  State<WordCutter> createState() => _WordCutterState();
}

class _WordCutterState extends State<WordCutter> {
  final gone = <int>{};

  void _tap(int i) {
    setState(() => gone.contains(i) ? gone.remove(i) : gone.add(i));
    widget.s.seek(widget.words[i].start);
  }

  void _cut() {
    final spans = WordCutter.spans(widget.words, gone);
    final said = [
      for (final i in gone)
        {
          'start': widget.words[i].start,
          'end': widget.words[i].end,
          'text': widget.words[i].text,
        },
    ];
    if (widget.s.edit('cut_out', {
      'clip': widget.c.id,
      'spans': spans,
      'said': said,
    })) {
      Navigator.pop(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final fillers = [
      for (final (i, w) in widget.words.indexed)
        if (WordCutter.isFiller(w.text)) i,
    ];
    return AlertDialog(
      title: Text(tr('Cut by its words'), style: heading),
      content: SizedBox(
        width: 560,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(tr('Tap what should go.'), style: small),
            const SizedBox(height: 12),
            Flexible(
              child: SingleChildScrollView(
                child: Wrap(
                  spacing: 2,
                  runSpacing: 2,
                  children: [
                    for (final (i, w) in widget.words.indexed) _word(i, w),
                  ],
                ),
              ),
            ),
            if (fillers.isNotEmpty) ...[
              const SizedBox(height: 12),
              Btn(
                'Mark “um” and “uh” (${fillers.length})',
                icon: 'check',
                onTap: () => setState(() => gone.addAll(fillers)),
              ),
            ],
          ],
        ),
      ),
      actions: [
        Btn('Cancel', onTap: () => Navigator.pop(context)),
        Btn(
          'Cut out',
          primary: true,
          icon: 'split',
          onTap: gone.isEmpty ? null : _cut,
        ),
      ],
    );
  }

  Widget _word(int i, Cue w) {
    final off = gone.contains(i);
    return Semantics(
      button: true,
      selected: off,
      child: InkWell(
        borderRadius: BorderRadius.circular(6),
        onTap: () => _tap(i),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 8),
          child: Text(
            w.text,
            style: TextStyle(
              fontSize: 15,
              color: off ? C.danger : C.text,
              decoration: off ? TextDecoration.lineThrough : null,
              decorationColor: C.danger,
            ),
          ),
        ),
      ),
    );
  }
}

/// Ways to show the selected clips at the same time.
class SplitScreens extends StatelessWidget {
  const SplitScreens(this.s, {super.key});
  final Session s;

  static bool fit(Session s) =>
      s.several &&
      s.selection.length < 5 &&
      s.selection.every((c) => (c.media != null || c.isFilm) && !isSound(s, c));

  @override
  Widget build(BuildContext context) => column([
    for (final pair in const [
      [('side', 'Side by side'), ('stack', 'Stacked')],
      [('grid', 'In a grid'), ('corners', 'In corners')],
    ])
      Row(
        children: [
          for (final (i, (layout, label)) in pair.indexed) ...[
            if (i > 0) const SizedBox(width: 8),
            Expanded(child: Btn(label, onTap: () => s.arrange(layout))),
          ],
        ],
      ),
    const Empty('All become as long as the shortest of them.'),
  ]);
}

/// What can be done to several clips at once.
class ManyPanel extends StatelessWidget {
  const ManyPanel(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => column([
    const Empty('Drag one of them to move them all.'),
    Btn('Copy', icon: 'copy', onTap: s.copy),
    ValueListenableBuilder(
      valueListenable: s.copied,
      builder: (_, list, _) => Btn(
        'Paste the copied look',
        icon: 'brush',
        onTap: list.isEmpty ? null : s.pasteLook,
      ),
    ),
    if (s.selection.every(
      (c) => c.media != null && hasSound(s, c) && !isSound(s, c),
    )) ...[
      ValueListenableBuilder(
        valueListenable: s.findingKeys,
        builder: (_, busy, _) => Btn(
          busy ? 'Listening… Stop' : 'Use as several cameras',
          icon: busy ? 'x' : 'media',
          onTap: busy ? () => s.run('stop_finding') : s.joinCameras,
        ),
      ),
      const Empty(
        'For videos of the same moment. They are lined up by their sound and become one clip in which you switch between them.',
      ),
    ],
    if (SplitScreens.fit(s)) ...[
      const Label('Show at the same time'),
      SplitScreens(s),
    ],
    if (!s.selection.every((c) => isSound(s, c)))
      Btn('Combine into one clip', icon: 'layer', onTap: s.combine),
    Btn('Delete', icon: 'trash', onTap: s.deleteSelected),
    if (s.joined)
      Btn('Part them', icon: 'x', onTap: s.part)
    else
      Btn('Join them, to select as one', icon: 'link', onTap: s.join),
    Btn(
      'Select only one',
      icon: 'many',
      onTap: () => s.selectOnly(s.selected!),
    ),
  ]);
}

class FilterPanel extends StatefulWidget {
  const FilterPanel(this.s, {super.key});
  final Session s;
  @override
  State<FilterPanel> createState() => _FilterPanelState();
}

class _FilterPanelState extends State<FilterPanel> {
  String part = 'filters';
  bool charts = false;
  @override
  Widget build(BuildContext context) => column([
    Seg(
      const {
        'filters': 'Filters',
        'adjust': 'Adjust',
        'face': 'Face',
        'body': 'Body',
      },
      part,
      (v) => setState(() => part = v),
    ),
    if (part != 'face') LayerButton(widget.s),
    if (part == 'adjust') ...[
      toggle('Show colour charts', charts, (v) => setState(() => charts = v)),
      if (charts) ScopesView(widget.s),
    ],
    switch (part) {
      'adjust' => AdjustPanel(widget.s),
      'face' => FacePanel(widget.s),
      'body' => BodyPanel(widget.s),
      _ => LookPanel(widget.s, 'filter'),
    },
  ]);
}

/// Reshapes and makes up the faces in a video or photo.
class FacePanel extends StatelessWidget {
  const FacePanel(this.s, {super.key});
  final Session s;
  static const _names = [
    'Slimmer face',
    'Bigger eyes',
    'Smaller nose',
    'Shorter chin',
    'Smile',
  ];
  static const _paints = ['Lipstick', 'Blush', 'Eye shadow', 'Whiter teeth'];
  @override
  Widget build(BuildContext context) {
    final c = s.target;
    final a = c == null ? null : s.assetOf(c);
    if (c == null || a == null || a.kind == 'audio') {
      return const Empty('Select a video or photo of a person first.');
    }
    final face = [
      for (final v in c.props['face'] as List) (v as num).toDouble(),
    ];
    final paint = [
      for (final v in c.props['makeup'] as List) (v as num).toDouble(),
    ];
    final colors = c.props['makeup_colors'] as List;
    return column([
      for (final (i, n) in _names.indexed)
        Dial(
          n,
          value: face[i],
          min: -1,
          max: 1,
          reset: 0,
          show: (v) => '${(v * 100).round()}',
          group: s.group,
          onChanged: (v, g) => s.setPropRaw(c, 'face', [...face]..[i] = v, g),
        ),
      const Label('Make-up'),
      for (final (i, n) in _paints.indexed) ...[
        Dial(
          n,
          value: paint[i],
          min: 0,
          max: 1,
          reset: 0,
          show: percent,
          group: s.group,
          onChanged: (v, g) =>
              s.setPropRaw(c, 'makeup', [...paint]..[i] = v, g),
        ),
        if (i < 3 && paint[i] > 0)
          ColorRow(
            '$n colour',
            fromRgba(colors[i]),
            (v) => s.setPropRaw(
              c,
              'makeup_colors',
              [...colors]..[i] = rgba(v).take(3).toList(),
            ),
          ),
      ],
      if (face.any((v) => v != 0) || paint.any((v) => v != 0)) ...[
        ValueListenableBuilder(
          valueListenable: s.studying,
          builder: (_, done, _) => done == null
              ? const SizedBox.shrink()
              : Text(tr('Looking for faces… ${percent(done)}'), style: small),
        ),
        Btn(
          'Reset',
          icon: 'undo',
          onTap: () => s.edit('props', {
            'clip': c.id,
            'patch': {
              'face': List.filled(5, 0.0),
              'makeup': List.filled(4, 0.0),
            },
          }),
        ),
      ],
      const Empty('Works for up to three faces that look at the camera.'),
    ]);
  }
}

/// Reshapes one person in the picture.
class BodyPanel extends StatelessWidget {
  const BodyPanel(this.s, {super.key});
  final Session s;
  static const _names = [
    'Slimmer waist',
    'Slimmer legs',
    'Slimmer arms',
    'Wider shoulders',
    'Smaller head',
    'Longer legs',
  ];
  @override
  Widget build(BuildContext context) {
    final c = s.target;
    final a = c == null ? null : s.assetOf(c);
    if (c == null || a == null || a.kind == 'audio') {
      return const Empty('Select a video or photo of a person first.');
    }
    final body = [
      for (final v in c.props['body'] as List) (v as num).toDouble(),
    ];
    return column([
      for (final (i, n) in _names.indexed)
        Dial(
          n,
          value: body[i],
          min: -1,
          max: 1,
          reset: 0,
          show: (v) => '${(v * 100).round()}',
          group: s.group,
          onChanged: (v, g) => s.setPropRaw(c, 'body', [...body]..[i] = v, g),
        ),
      if (body.any((v) => v != 0)) ...[
        ValueListenableBuilder(
          valueListenable: s.studying,
          builder: (_, done, _) => done == null
              ? const SizedBox.shrink()
              : Text(
                  tr('Looking for the body… ${percent(done)}'),
                  style: small,
                ),
        ),
        Btn(
          'Reset',
          icon: 'undo',
          onTap: () => s.edit('props', {
            'clip': c.id,
            'patch': {'body': List.filled(6, 0.0)},
          }),
        ),
      ],
      const Empty(
        'Works for the largest person. The background close to them moves a little, too.',
      ),
    ]);
  }
}

class AdjustPanel extends StatelessWidget {
  const AdjustPanel(this.s, {super.key});
  final Session s;
  static const _names = [
    'brightness',
    'contrast',
    'saturation',
    'temperature',
    'tint',
    'highlights',
    'shadows',
    'sharpen',
    'smooth',
    'vignette',
    'grain',
  ];
  static const _keyed = {'brightness', 'contrast', 'saturation', 'temperature'};
  static const _oneWay = {'sharpen', 'smooth', 'vignette', 'grain'};
  bool _seen(Clip c) => c.media != null && !isSound(s, c);
  @override
  Widget build(BuildContext context) {
    final c = s.target;
    if (c == null) return const Empty('Add a clip to the timeline first.');
    final others = [
      for (final o in s.clips)
        if (o.id != c.id && _seen(o)) o,
    ];
    return column([
      if (_seen(c))
        ValueListenableBuilder(
          valueListenable: s.colouring,
          builder: (_, busy, _) => column([
            Btn(
              busy ? 'Looking at the colours…' : 'Improve automatically',
              icon: 'effect',
              primary: true,
              onTap: busy ? null : () => s.colours(c),
            ),
            if (others.isNotEmpty)
              Btn(
                'Match another clip',
                icon: 'filter',
                onTap: busy
                    ? null
                    : () async {
                        final like = await showDialog<Clip>(
                          context: context,
                          builder: (_) => _Which(s, others),
                        );
                        if (like != null) s.colours(c, like);
                      },
              ),
          ]),
        ),
      for (final n in _names)
        if (_keyed.contains(n))
          dial(s, c, n, title(n), -1, 1, (v) => '${(v * 100).round()}', 0)
        else
          Dial(
            n == 'smooth' ? 'Smooth skin' : title(n),
            value: c.prop(n),
            min: _oneWay.contains(n) ? 0 : -1,
            max: 1,
            reset: 0,
            show: (v) => '${(v * 100).round()}',
            group: s.group,
            onChanged: (v, g) => s.setProp(c, n, v, g),
          ),
      dial(s, c, 'blur', 'Blur', 0, 1, percent, 0),
      Tones(s, c),
      Wheels(s, c),
      Mixer(s, c),
      Btn(
        'Reset all',
        icon: 'undo',
        onTap: () {
          final g = s.group();
          s.clearKeys(c, [..._keyed, 'blur'], g);
          s.edit('props', {
            'clip': c.id,
            'patch': {
              for (final n in [..._names, 'blur']) n: 0.0,
              'mixer': [
                for (var i = 0; i < 6; i++) const [0.0, 0.0, 0.0],
              ],
              'curves': List.filled(4, Tones.straight),
              'wheels': List.filled(3, const [0.0, 0.0, 0.0]),
            },
          }, g);
        },
      ),
    ]);
  }
}

/// Asks for one of several clips.
class _Which extends StatelessWidget {
  const _Which(this.s, this.clips);
  final Session s;
  final List<Clip> clips;
  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(tr('Look like which clip?'), style: heading),
    content: SizedBox(
      width: 420,
      child: SingleChildScrollView(
        child: TileGrid(width: 120, [
          for (final c in clips)
            Tile(
              label: s.assetOf(c)?.name ?? 'Clip',
              onTap: () => Navigator.pop(context, c),
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (s.thumbs[c.media!['asset']] case final Strip strip)
                    CustomPaint(painter: _ThumbPainter(strip)),
                  Positioned(
                    right: 6,
                    bottom: 6,
                    child: badge('At ${short(c.start)}'),
                  ),
                ],
              ),
            ),
        ]),
      ),
    ),
    actions: [Btn('Cancel', onTap: () => Navigator.pop(context))],
  );
}

/// Curves that say how bright each brightness becomes, for all light or one colour.
class Tones extends StatefulWidget {
  const Tones(this.s, this.c, {super.key});
  final Session s;
  final Clip c;
  static const straight = [0.0, 0.25, 0.5, 0.75, 1.0];

  /// The curve through [y] at [x]. Mirrors `curve_at` in the shader.
  static double at(List<double> y, double x) {
    double slope(int i) {
      if (i == 0) return y[1] - y[0];
      if (i == 4) return y[4] - y[3];
      final a = y[i] - y[i - 1], b = y[i + 1] - y[i];
      return a * b > 0 ? 2 * a * b / (a + b) : 0;
    }

    final p = x.clamp(0.0, 1.0) * 4;
    final i = math.min(p.floor(), 3);
    final f = p - i, g = f * f * (3 - 2 * f);
    return y[i] +
        (y[i + 1] - y[i]) * g +
        slope(i) * f * (1 - f) * (1 - f) -
        slope(i + 1) * f * f * (1 - f);
  }

  @override
  State<Tones> createState() => _TonesState();
}

class _TonesState extends State<Tones> {
  static const _names = {0: 'All', 1: 'Red', 2: 'Green', 3: 'Blue'};
  static const colors = [
    C.text,
    Color(0xFFE5484D),
    Color(0xFF46A758),
    Color(0xFF3E7BFA),
  ];
  static const _pad = 12.0, _height = 170.0;
  int which = 0;
  int? _held;
  String _group = '';

  static Offset place(int i, double y, Size s) => Offset(
    _pad + i / 4 * (s.width - 2 * _pad),
    s.height - _pad - y * (s.height - 2 * _pad),
  );

  @override
  Widget build(BuildContext context) {
    final curves = [
      for (final m in widget.c.props['curves'] as List)
        [for (final v in m as List) (v as num).toDouble()],
    ];
    void set(List<double> v, String g) =>
        widget.s.setPropRaw(widget.c, 'curves', [...curves]..[which] = v, g);
    final now = curves[which];
    return column([
      const Label('Curves'),
      Seg(_names, which, (v) => setState(() => which = v)),
      LayoutBuilder(
        builder: (context, box) {
          final size = Size(box.maxWidth, _height);
          int? near(Offset at) {
            final i = ((at.dx - _pad) / (size.width - 2 * _pad) * 4)
                .round()
                .clamp(0, 4);
            return (place(i, now[i], size) - at).distance < 28 ? i : null;
          }

          return Semantics(
            label:
                '${_names[which]} curve: ${[for (final v in now) percent(v)].join(', ')}',
            child: RawGestureDetector(
              behavior: HitTestBehavior.opaque,
              gestures: {
                _GrabPoint: GestureRecognizerFactoryWithHandlers<_GrabPoint>(
                  _GrabPoint.new,
                  (g) => g
                    ..grabs = ((at) => near(at) != null)
                    ..onDown = ((d) => setState(() {
                      _held = near(d.localPosition);
                      _group = widget.s.group();
                    }))
                    ..onUpdate = ((d) {
                      final i = _held;
                      if (i == null) return;
                      final y =
                          (size.height - _pad - d.localPosition.dy) /
                          (size.height - 2 * _pad);
                      set([...now]..[i] = y.clamp(0.0, 1.0), _group);
                    })
                    ..onEnd = ((_) => setState(() => _held = null)),
                ),
              },
              child: CustomPaint(
                size: size,
                painter: _TonePainter(curves, which, _held),
              ),
            ),
          );
        },
      ),
      if (!listEquals(now, Tones.straight))
        Btn('Straighten', icon: 'undo', onTap: () => set(Tones.straight, '')),
    ]);
  }
}

class _TonePainter extends CustomPainter {
  _TonePainter(this.curves, this.which, this.held);
  final List<List<double>> curves;
  final int which;
  final int? held;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(10)),
      Paint()..color = C.raised,
    );
    final line = Paint()..color = C.line;
    for (var i = 0; i < 5; i++) {
      canvas.drawLine(
        _TonesState.place(i, 0, size),
        _TonesState.place(i, 1, size),
        line,
      );
      canvas.drawLine(
        _TonesState.place(0, i / 4, size),
        _TonesState.place(4, i / 4, size),
        line,
      );
    }
    for (final k in [
      for (var i = 0; i < 4; i++)
        if (i != which && !listEquals(curves[i], Tones.straight)) i,
      which,
    ]) {
      final a = _TonesState.place(0, 0, size),
          b = _TonesState.place(4, 1, size);
      final path = Path();
      for (var n = 0; n <= 64; n++) {
        final x = n / 64, y = Tones.at(curves[k], x);
        final o = Offset(a.dx + (b.dx - a.dx) * x, a.dy + (b.dy - a.dy) * y);
        n == 0 ? path.moveTo(o.dx, o.dy) : path.lineTo(o.dx, o.dy);
      }
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = _TonesState.colors[k].withValues(
            alpha: k == which ? 1 : 0.35,
          ),
      );
    }
    for (final (i, y) in curves[which].indexed) {
      canvas.drawCircle(
        _TonesState.place(i, y, size),
        i == held ? 8 : 6,
        Paint()..color = _TonesState.colors[which],
      );
    }
  }

  @override
  bool shouldRepaint(_TonePainter old) => true;
}

/// Gives shadows, middle and highlights a colour and more or less light, each by itself.
class Wheels extends StatefulWidget {
  const Wheels(this.s, this.c, {super.key});
  final Session s;
  final Clip c;
  @override
  State<Wheels> createState() => _WheelsState();
}

class _WheelsState extends State<Wheels> {
  static const _names = {0: 'Shadows', 1: 'Middle', 2: 'Highlights'};
  static const _light = [
    'Shadows: brightness',
    'Middle: brightness',
    'Highlights: brightness',
  ];
  static const _side = 180.0, _reach = 78.0;
  int which = 0;
  String _group = '';

  @override
  Widget build(BuildContext context) {
    final wheels = [
      for (final w in widget.c.props['wheels'] as List)
        [for (final v in w as List) (v as num).toDouble()],
    ];
    final now = wheels[which];
    void set(List<double> v, [String g = '']) =>
        widget.s.setPropRaw(widget.c, 'wheels', [...wheels]..[which] = v, g);
    const middle = Offset(_side / 2, _side / 2);
    void to(Offset at) {
      var d = (at - middle) / _reach;
      if (d.distance > 1) d = d / d.distance;
      // Near the middle it is left as it is.
      if (d.distance < 0.06) d = Offset.zero;
      set([d.dx, d.dy, now[2]], _group);
    }

    return column([
      const Label('Colour wheels'),
      Seg(_names, which, (v) => setState(() => which = v)),
      Center(
        child: Semantics(
          label:
              '${tr(_names[which]!)}: ${tr('strength')} ${percent(Offset(now[0], now[1]).distance)}',
          child: RawGestureDetector(
            behavior: HitTestBehavior.opaque,
            gestures: {
              _GrabPoint: GestureRecognizerFactoryWithHandlers<_GrabPoint>(
                _GrabPoint.new,
                (g) => g
                  ..grabs = ((at) => (at - middle).distance <= _reach + 10)
                  ..onDown = ((d) {
                    _group = widget.s.group();
                    to(d.localPosition);
                  })
                  ..onUpdate = ((d) => to(d.localPosition)),
              ),
            },
            child: CustomPaint(
              size: const Size.square(_side),
              painter: _WheelPainter(Offset(now[0], now[1]) * _reach, _reach),
            ),
          ),
        ),
      ),
      Dial(
        _light[which],
        value: now[2],
        min: -1,
        max: 1,
        reset: 0,
        show: (v) => '${(v * 100).round()}',
        group: widget.s.group,
        onChanged: (v, g) => set([now[0], now[1], v], g),
      ),
      if (now.any((v) => v != 0))
        Btn(
          'No colour here',
          icon: 'undo',
          onTap: () => set(const [0.0, 0.0, 0.0]),
        ),
    ]);
  }
}

class _WheelPainter extends CustomPainter {
  _WheelPainter(this.at, this.reach);
  final Offset at;
  final double reach;
  @override
  void paint(Canvas canvas, Size size) {
    final middle = size.center(Offset.zero);
    final all = Rect.fromCircle(center: middle, radius: reach);
    canvas.drawCircle(
      middle,
      reach,
      Paint()
        ..shader = SweepGradient(
          colors: [
            for (var i = 0; i <= 6; i++)
              HSVColor.fromAHSV(1, i % 6 * 60.0, 0.75, 0.85).toColor(),
          ],
        ).createShader(all),
    );
    canvas.drawCircle(
      middle,
      reach + 0.5,
      Paint()
        ..shader = const RadialGradient(
          colors: [Color(0xFF6B6D75), Color(0x006B6D75)],
        ).createShader(all),
    );
    canvas.drawCircle(
      middle + at,
      9,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 3
        ..color = Colors.white,
    );
  }

  @override
  bool shouldRepaint(_WheelPainter old) => old.at != at;
}

/// Changes one colour of the picture and leaves the others.
class Mixer extends StatefulWidget {
  const Mixer(this.s, this.c, {super.key});
  final Session s;
  final Clip c;
  @override
  State<Mixer> createState() => _MixerState();
}

class _MixerState extends State<Mixer> {
  static const _colors = {
    'Reds': Color(0xFFE5484D),
    'Yellows': Color(0xFFE8C93A),
    'Greens': Color(0xFF46A758),
    'Cyans': Color(0xFF2FC4C4),
    'Blues': Color(0xFF3E7BFA),
    'Magentas': Color(0xFFD847C2),
  };
  int at = 0;

  @override
  Widget build(BuildContext context) {
    final mixer = [
      for (final m in widget.c.props['mixer'] as List)
        [for (final v in m as List) (v as num).toDouble()],
    ];
    final name = _colors.keys.elementAt(at);
    return column([
      const Label('One colour at a time'),
      Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          for (final (i, e) in _colors.entries.indexed)
            Semantics(
              button: true,
              selected: i == at,
              label: e.key,
              excludeSemantics: true,
              child: Tooltip(
                message: e.key,
                child: InkResponse(
                  onTap: () => setState(() => at = i),
                  radius: 24,
                  child: Container(
                    width: 36,
                    height: 36,
                    padding: const EdgeInsets.all(5),
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      border: Border.all(
                        color: i == at ? C.text : Colors.transparent,
                        width: 2,
                      ),
                    ),
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: e.value,
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
      for (final (i, what) in ['shade', 'strength', 'brightness'].indexed)
        Dial(
          '$name: $what',
          value: mixer[at][i],
          min: -1,
          max: 1,
          reset: 0,
          show: (v) => '${(v * 100).round()}',
          group: widget.s.group,
          onChanged: (v, g) => widget.s.setPropRaw(widget.c, 'mixer', [
            for (final (k, m) in mixer.indexed) k == at ? ([...m]..[i] = v) : m,
          ], g),
        ),
    ]);
  }
}

// ---- Inspector sections ----

/// A slider for a property that can have keyframes.
Widget dial(
  Session s,
  Clip c,
  String prop,
  String label,
  double min,
  double max,
  String Function(double) show,
  double reset,
) => ValueListenableBuilder(
  valueListenable: s.playhead,
  builder: (context, at, _) => Dial(
    label,
    value: c.propAt(prop, at),
    min: min,
    max: max,
    show: show,
    reset: reset,
    group: s.group,
    keyed: s.keyHere(c, prop) != null,
    onKey: at >= c.start && at <= c.end ? () => s.toggleKey(c, prop) : null,
    onChanged: (v, g) => s.setProp(c, prop, v, g),
  ),
);

Widget _time(Session s, Clip c, String prop, String label, double max) => Dial(
  label,
  value: secondsOf(c.props[prop]),
  min: 0,
  max: max,
  reset: 0,
  show: (v) => '${v.toStringAsFixed(1)} s',
  group: s.group,
  onChanged: (v, g) => s.setPropRaw(c, prop, timeOf(v), g),
);

/// Ready-made speed ramps: position in the clip and speed.
const speedCurves = <String, List<(double, double)>>{
  'Slow middle': [
    (0, 2.5),
    (0.3, 2.5),
    (0.42, 0.4),
    (0.58, 0.4),
    (0.7, 2.5),
    (1, 2.5),
  ],
  'Fast middle': [
    (0, 0.6),
    (0.3, 0.6),
    (0.42, 4),
    (0.58, 4),
    (0.7, 0.6),
    (1, 0.6),
  ],
  'Speed up': [(0, 0.5), (0.4, 0.7), (0.7, 2.5), (1, 4)],
  'Slow down': [(0, 4), (0.3, 2.5), (0.6, 0.7), (1, 0.5)],
  'Pulse': [(0, 0.5), (0.2, 3), (0.4, 0.5), (0.6, 3), (0.8, 0.5), (1, 3)],
};

/// Draws a speed ramp with points to drag. Up is faster; the middle line is 1×.
class CurveEditor extends StatefulWidget {
  const CurveEditor(
    this.points,
    this.onChanged, {
    super.key,
    required this.group,
  });
  final List<(double, double)> points;
  final void Function(List<(double, double)>, String) onChanged;
  final String Function() group;
  @override
  State<CurveEditor> createState() => _CurveEditorState();
}

class _CurveEditorState extends State<CurveEditor> {
  static const _pad = 14.0, _height = 150.0;
  int? _held;
  String _group = '';

  // The scale is logarithmic: half and double speed are equally far from 1×.
  static Offset _place((double, double) p, Size s) => Offset(
    _pad + p.$1 * (s.width - 2 * _pad),
    s.height / 2 - math.log(p.$2) / math.ln10 * (s.height / 2 - _pad),
  );
  static (double, double) _read(Offset o, Size s) => (
    ((o.dx - _pad) / (s.width - 2 * _pad)).clamp(0.0, 1.0),
    math
        .pow(10, (s.height / 2 - o.dy) / (s.height / 2 - _pad))
        .toDouble()
        .clamp(0.1, 10.0),
  );

  int? _near(Offset at, Size s) {
    int? best;
    var reach = 24.0;
    for (final (i, p) in widget.points.indexed) {
      final d = (_place(p, s) - at).distance;
      if (d < reach) (best, reach) = (i, d);
    }
    return best;
  }

  void _drag(Offset at, Size s) {
    final i = _held;
    final p = widget.points;
    if (i == null || i >= p.length) return;
    var (x, y) = _read(at, s);
    if (i == 0) {
      x = 0;
    } else if (i == p.length - 1) {
      x = 1;
    } else {
      final lo = p[i - 1].$1 + 0.01, hi = p[i + 1].$1 - 0.01;
      x = lo < hi ? x.clamp(lo, hi) : p[i].$1;
    }
    if ((y - 1).abs() < 0.06) y = 1;
    widget.onChanged([...p]..[i] = (x, y), _group);
  }

  void _add(Offset at, Size s) {
    final p = widget.points;
    if (_near(at, s) != null || p.length >= 20) return;
    final (x, y) = _read(at, s);
    if (p.any((q) => (q.$1 - x).abs() < 0.01)) return;
    final index = p.indexWhere((q) => q.$1 > x);
    setState(() => _held = index);
    widget.onChanged([...p]..insert(index, (x, y)), '');
  }

  void _remove(int i) {
    setState(() => _held = null);
    widget.onChanged([...widget.points]..removeAt(i), '');
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.points, i = _held;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, box) {
            final size = Size(box.maxWidth, _height);
            return Semantics(
              label:
                  'Speed curve: ${[for (final q in p) '${q.$2.toStringAsFixed(1)}×'].join(', ')}',
              child: RawGestureDetector(
                behavior: HitTestBehavior.opaque,
                gestures: {
                  _GrabPoint: GestureRecognizerFactoryWithHandlers<_GrabPoint>(
                    _GrabPoint.new,
                    (g) => g
                      ..grabs = ((at) => _near(at, size) != null)
                      ..onDown = ((d) => setState(() {
                        _held = _near(d.localPosition, size);
                        _group = widget.group();
                      }))
                      ..onUpdate = ((d) => _drag(d.localPosition, size)),
                  ),
                  TapGestureRecognizer:
                      GestureRecognizerFactoryWithHandlers<
                        TapGestureRecognizer
                      >(
                        TapGestureRecognizer.new,
                        (g) => g.onTapUp = (d) => _add(d.localPosition, size),
                      ),
                },
                child: CustomPaint(size: size, painter: _CurvePainter(p, i)),
              ),
            );
          },
        ),
        const SizedBox(height: 8),
        Btn(
          'Remove point',
          icon: 'trash',
          onTap: i == null || i == 0 || i >= p.length - 1
              ? null
              : () => _remove(i),
        ),
      ],
    );
  }
}

const ownCurves = <String, List<double>>{
  'Overshoot': [0.3, 1.5, 0.6, 1],
  'Wind up': [0.4, -0.5, 0.7, 1],
  'Sudden': [0.8, 0, 0.2, 1],
  'Soft landing': [0, 0.7, 0.3, 1],
};

/// Draws how a value moves between two keyframes, with two handles to drag.
class HandleEditor extends StatefulWidget {
  const HandleEditor(
    this.handles,
    this.onChanged, {
    super.key,
    required this.group,
  });
  final List<double> handles;
  final void Function(List<double>, String) onChanged;
  final String Function() group;
  @override
  State<HandleEditor> createState() => _HandleEditorState();
}

class _HandleEditorState extends State<HandleEditor> {
  static const _pad = 14.0, _height = 200.0;
  int? _held;
  String _group = '';

  // The curve may go half the way past either end.
  static Offset place(double x, double y, Size s) => Offset(
    _pad + x * (s.width - 2 * _pad),
    s.height - _pad - (y + 0.5) / 2 * (s.height - 2 * _pad),
  );
  static (double, double) _read(Offset o, Size s) => (
    ((o.dx - _pad) / (s.width - 2 * _pad)).clamp(0.0, 1.0),
    ((s.height - _pad - o.dy) / (s.height - 2 * _pad) * 2 - 0.5).clamp(
      -0.5,
      1.5,
    ),
  );
  int? _near(Offset at, Size s) {
    final h = widget.handles;
    final d = [
      for (var i = 0; i < 2; i++)
        (place(h[i * 2], h[i * 2 + 1], s) - at).distance,
    ];
    final i = d[0] < d[1] ? 0 : 1;
    return d[i] < 28 ? i : null;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final size = Size(box.maxWidth, _height);
      return Semantics(
        label: tr('Movement curve'),
        child: RawGestureDetector(
          behavior: HitTestBehavior.opaque,
          gestures: {
            _GrabPoint: GestureRecognizerFactoryWithHandlers<_GrabPoint>(
              _GrabPoint.new,
              (g) => g
                ..grabs = ((at) => _near(at, size) != null)
                ..onDown = ((d) => setState(() {
                  _held = _near(d.localPosition, size);
                  _group = widget.group();
                }))
                ..onUpdate = ((d) {
                  final i = _held;
                  if (i == null) return;
                  final (x, y) = _read(d.localPosition, size);
                  widget.onChanged(
                    [...widget.handles]
                      ..[i * 2] = x
                      ..[i * 2 + 1] = y,
                    _group,
                  );
                }),
            ),
          },
          child: CustomPaint(
            size: size,
            painter: _HandlesPainter(widget.handles, _held),
          ),
        ),
      );
    },
  );
}

class _HandlesPainter extends CustomPainter {
  _HandlesPainter(this.handles, this.held);
  final List<double> handles;
  final int? held;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(10)),
      Paint()..color = C.raised,
    );
    Offset at(double x, double y) => _HandleEditorState.place(x, y, size);
    final line = Paint()..color = C.line;
    for (final y in [0.0, 1.0]) {
      canvas.drawLine(at(0, y), at(1, y), line);
    }
    final h = handles;
    final (a, b) = (at(h[0], h[1]), at(h[2], h[3]));
    final arm = Paint()
      ..color = C.quiet
      ..strokeWidth = 1.5;
    canvas
      ..drawLine(at(0, 0), a, arm)
      ..drawLine(at(1, 1), b, arm);
    final (from, to) = (at(0, 0), at(1, 1));
    canvas.drawPath(
      Path()
        ..moveTo(from.dx, from.dy)
        ..cubicTo(a.dx, a.dy, b.dx, b.dy, to.dx, to.dy),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.5
        ..color = C.accent,
    );
    for (final (i, p) in [a, b].indexed) {
      canvas.drawCircle(p, i == held ? 9 : 7, Paint()..color = C.accent);
    }
  }

  @override
  bool shouldRepaint(_HandlesPainter old) =>
      old.held != held || !listEquals(old.handles, handles);
}

/// Charts of the colours on screen: how bright from left to right, how much of each
/// level of red, green and blue, and which hues.
class ScopesView extends StatefulWidget {
  const ScopesView(this.s, {super.key});
  final Session s;
  @override
  State<ScopesView> createState() => _ScopesViewState();
}

class _ScopesViewState extends State<ScopesView> {
  @override
  void initState() {
    super.initState();
    widget.s.measure(true);
  }

  @override
  void dispose() {
    widget.s.measure(false);
    super.dispose();
  }

  Widget _chart(String label, double shape, CustomPainter painter) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Label(label),
      AspectRatio(
        aspectRatio: shape,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: CustomPaint(painter: painter),
        ),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: widget.s.scopes,
    builder: (_, m, _) => m == null
        ? const Empty('The charts appear with the picture.')
        : column([
            _chart(
              'Brightness, left to right',
              2.4,
              _CloudPainter((m['wave'] as List).cast(), 128, null),
            ),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: _chart(
                    'Levels',
                    1,
                    _LevelsPainter((m['levels'] as List).cast()),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: _chart(
                    'Hues',
                    1,
                    _CloudPainter((m['hues'] as List).cast(), 64, 64),
                  ),
                ),
              ],
            ),
          ]),
  );
}

/// Dots that are brighter where something is more frequent. With [hues], in the
/// colours they stand for.
class _CloudPainter extends CustomPainter {
  _CloudPainter(this.values, this.across, this.hues);
  final List<int> values;
  final int across;
  final int? hues;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = C.ink);
    final rows = values.length ~/ across;
    final (w, h) = (size.width / across, size.height / rows);
    final line = Paint()..color = C.line;
    if (hues == null) {
      for (final y in [0.25, 0.5, 0.75]) {
        canvas.drawLine(
          Offset(0, size.height * y),
          Offset(size.width, size.height * y),
          line,
        );
      }
    } else {
      canvas
        ..drawLine(
          size.topCenter(Offset.zero),
          size.bottomCenter(Offset.zero),
          line,
        )
        ..drawLine(
          size.centerLeft(Offset.zero),
          size.centerRight(Offset.zero),
          line,
        )
        ..drawCircle(
          size.center(Offset.zero),
          size.width * 0.47,
          Paint()
            ..color = C.line
            ..style = PaintingStyle.stroke,
        );
    }
    // Dots of one strength are drawn together.
    final groups = <int, List<Offset>>{};
    for (final (i, v) in values.indexed) {
      if (v == 0) continue;
      final at = Offset((i % across + 0.5) * w, (i ~/ across + 0.5) * h);
      if (hues == null) {
        (groups[v ~/ 32] ??= []).add(at);
      } else {
        final blue = (i % across) / (across - 1) - 0.5;
        final red = 0.5 - (i ~/ across) / (rows - 1);
        int c(double x) => ((0.6 + x) * 255).clamp(0, 255).round();
        canvas.drawRect(
          Rect.fromCenter(center: at, width: w + 0.5, height: h + 0.5),
          Paint()
            ..color = Color.fromARGB(
              v.clamp(70, 255),
              c(1.5748 * red),
              c(-0.1873 * blue - 0.4681 * red),
              c(1.8556 * blue),
            ),
        );
      }
    }
    for (final MapEntry(:key, :value) in groups.entries) {
      canvas.drawPoints(
        ui.PointMode.points,
        value,
        Paint()
          ..strokeWidth = math.max(w, h) + 0.5
          ..color = C.text.withValues(alpha: (key + 1) / 8),
      );
    }
  }

  @override
  bool shouldRepaint(_CloudPainter old) => old.values != values;
}

class _LevelsPainter extends CustomPainter {
  _LevelsPainter(this.levels);
  final List<List> levels;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = C.ink);
    const colours = [Color(0xffff5555), Color(0xff55dd66), Color(0xff5588ff)];
    for (final (k, list) in levels.indexed) {
      final path = Path()..moveTo(0, size.height);
      for (final (i, v) in list.indexed) {
        path.lineTo(
          i / (list.length - 1) * size.width,
          size.height * (1 - (v as int) / 255 * 0.95),
        );
      }
      path
        ..lineTo(size.width, size.height)
        ..close();
      canvas.drawPath(
        path,
        Paint()
          ..color = colours[k].withValues(alpha: 0.55)
          ..blendMode = BlendMode.plus,
      );
    }
  }

  @override
  bool shouldRepaint(_LevelsPainter old) => old.levels != levels;
}

/// Takes a touch on a point at once, before a scrolling sheet can claim it.
class _GrabPoint extends PanGestureRecognizer {
  bool Function(Offset) grabs = (_) => false;
  @override
  bool isPointerAllowed(PointerEvent event) =>
      event is PointerDownEvent &&
      grabs(event.localPosition) &&
      super.isPointerAllowed(event);
  @override
  void addAllowedPointer(PointerDownEvent event) {
    super.addAllowedPointer(event);
    resolve(GestureDisposition.accepted);
  }
}

class _CurvePainter extends CustomPainter {
  _CurvePainter(this.points, this.held);
  final List<(double, double)> points;
  final int? held;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(10)),
      Paint()..color = C.raised,
    );
    for (final v in [10.0, 1.0, 0.1]) {
      final y = _CurveEditorState._place((0, v), size).dy;
      canvas.drawLine(
        Offset(8, y),
        Offset(size.width - 8, y),
        Paint()..color = C.line,
      );
      final label = TextPainter(
        text: TextSpan(text: '${v < 1 ? v : v.round()}×', style: small),
        textDirection: TextDirection.ltr,
      )..layout();
      label.paint(
        canvas,
        Offset(size.width - label.width - 8, y - (v < 1 ? 16 : -1)),
      );
    }
    // Speeds change evenly between points, which bends on this scale.
    final path = Path();
    for (var i = 0; i < points.length; i++) {
      final at = _CurveEditorState._place(points[i], size);
      if (i == 0) {
        path.moveTo(at.dx, at.dy);
        continue;
      }
      final (x0, y0) = points[i - 1];
      final (x1, y1) = points[i];
      for (var k = 1; k <= 12; k++) {
        final f = k / 12;
        final p = _CurveEditorState._place((
          x0 + (x1 - x0) * f,
          y0 + (y1 - y0) * f,
        ), size);
        path.lineTo(p.dx, p.dy);
      }
    }
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..color = C.accent,
    );
    for (final (i, p) in points.indexed) {
      final at = _CurveEditorState._place(p, size);
      canvas.drawCircle(at, i == held ? 8 : 6, Paint()..color = C.accent);
      if (i == held) {
        final label = TextPainter(
          text: TextSpan(text: '${p.$2.toStringAsFixed(2)}×', style: digits),
          textDirection: TextDirection.ltr,
        )..layout();
        label.paint(
          canvas,
          Offset(
            (at.dx - label.width / 2).clamp(4, size.width - label.width - 4),
            at.dy > 36 ? at.dy - 28 : at.dy + 12,
          ),
        );
      }
    }
  }

  @override
  bool shouldRepaint(_CurvePainter old) => true;
}

/// The cameras of the clip that plays. A tap switches from the playhead on, also while
/// playing.
class CamerasView extends StatelessWidget {
  const CamerasView(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: s.playhead,
    builder: (_, t, _) {
      final c = s.filmedAt(t);
      if (c == null) {
        return const Empty('Move the playhead to a clip with several cameras.');
      }
      return column([
        TileGrid([
          for (final (i, id) in c.cameras.indexed)
            Tile(
              label: '${i + 1}. ${s.assets[id]?.name ?? 'Camera'}',
              selected: c.media?['asset'] == id,
              onTap: () => s.showCamera(i),
              child: switch (s.thumbs[id]) {
                final Strip strip => CustomPaint(painter: _ThumbPainter(strip)),
                _ => const Center(child: Ico('media', color: C.quiet)),
              },
            ),
        ]),
        const Empty(
          'Tap one to switch to it from the playhead on, also while playing. The sound stays that of the first.',
        ),
      ]);
    },
  );
}

/// Sections by name. The desktop inspector and the phone sheets share them.
class Section extends StatelessWidget {
  const Section(this.s, this.c, this.name, {super.key});
  final Session s;
  final Clip c;
  final String name;

  void _patch(Map<String, dynamic> p, [String g = '']) =>
      s.edit('props', {'clip': c.id, 'patch': p}, g);

  @override
  Widget build(BuildContext context) => column(switch (name) {
    'style' => c.text != null ? _text() : _shape(),
    'picture' => _picture(),
    'crop' => _crop(),
    'mask' => _mask(),
    'chroma' => _chroma(),
    'sound' => c.isFilm ? _level() : [..._level(), ..._sound()],
    'speed' => _speed(),
    'remove' => _remove(),
    'cameras' => [CamerasView(s)],
    _ => _motion(),
  });

  List<Widget> _picture() => c.isLayer ? _layer() : _place();

  List<Widget> _layer() => [
    const Empty(
      'Filters, effects and colours chosen while this is selected change everything beneath it. With a mask, only that part.',
    ),
    if (c.props['mask'] != 'none') ...[
      dial(s, c, 'scale', 'Scale', 0.05, 4, percent, 1),
      dial(s, c, 'x', 'Across', -1, 1, percent, 0),
      dial(s, c, 'y', 'Down', -1, 1, percent, 0),
      dial(s, c, 'rotation', 'Rotation', -180, 180, (v) => '${v.round()}°', 0),
    ],
    dial(s, c, 'opacity', 'Opacity', 0, 1, percent, 1),
    if (c.props['mask'] != 'none') ..._follow(),
    _blend(),
  ];

  Widget _blend() => column([
    Pick(
      'Blend',
      (s.options['blends'] as List).cast(),
      c.props['blend'],
      (v) => _patch({'blend': v}),
    ),
    if (const {'inside', 'outside'}.contains(c.props['blend']))
      const Empty(
        'What is beneath stays only inside this shape, or only outside it; the rest is black. To put the result over something else, combine the two into one clip.',
      ),
    if (s.trackOf(c).kind != 'main' && !isSound(s, c) && _tracks > 2)
      Row(
        children: [
          for (final (up, label) in const [
            (false, 'Track back'),
            (true, 'Track front'),
          ]) ...[
            if (up) const SizedBox(width: 8),
            Expanded(
              child: Btn(
                label,
                onTap: () =>
                    s.edit('move_track', {'track': s.trackOf(c).id, 'up': up}),
              ),
            ),
          ],
        ],
      ),
  ]);

  /// How many tracks can be seen.
  int get _tracks => s.tracks.where((t) => t.kind != 'audio').length;

  List<Widget> _place() => [
    if (c.isFilm) ...[
      Btn('Change what is inside', icon: 'many', onTap: () => s.goInside(c)),
      Btn('Take it apart', icon: 'split', onTap: () => s.takeApart(c)),
      const Empty(
        'Taking it apart brings its clips back to the timeline. Looks and movement of the whole are lost.',
      ),
    ],
    dial(s, c, 'scale', 'Scale', 0.05, 4, percent, 1),
    dial(s, c, 'x', 'Across', -1, 1, percent, 0),
    dial(s, c, 'y', 'Down', -1, 1, percent, 0),
    dial(s, c, 'rotation', 'Rotation', -180, 180, (v) => '${v.round()}°', 0),
    dial(s, c, 'opacity', 'Opacity', 0, 1, percent, 1),
    if (c.text == null) ..._edge(),
    ..._lean(),
    if (s.trackOf(c).id != s.tracks.first.id) ..._follow(),
    if (c.media != null) ...[
      _replace(),
      Seg(
        const {false: 'Fit frame', true: 'Fill frame'},
        c.props['fill'] as bool,
        (v) => _patch({'fill': v}),
      ),
      if (hasSpeed(s, c)) ...[
        ValueListenableBuilder(
          valueListenable: s.findingSubject,
          builder: (_, busy, _) => Btn(
            busy ? 'Looking for the person…' : 'Keep the person in view',
            icon: 'person',
            onTap: busy ? null : () => s.follow(c),
          ),
        ),
        _plain('stabilise', 'Steady the camera', 0, 1, 0),
      ],
      _studyNote(),
    ],
    Row(
      children: [
        Expanded(
          child: Btn(
            'Flip across',
            icon: 'fliph',
            onTap: () => _patch({'flip_h': !(c.props['flip_h'] as bool)}),
          ),
        ),
        const SizedBox(width: 8),
        Expanded(
          child: Btn(
            'Flip down',
            icon: 'flipv',
            onTap: () => _patch({'flip_v': !(c.props['flip_v'] as bool)}),
          ),
        ),
      ],
    ),
    _blend(),
  ];

  /// What goes around a picture.
  List<Widget> _edge() => [
    if (c.shape == null) dial(s, c, 'round', 'Round corners', 0, 1, percent, 0),
    dial(s, c, 'outline', 'Outline', 0, 1, percent, 0),
    if (c.prop('outline') > 0 || c.keys('outline').isNotEmpty)
      ColorRow(
        'Outline colour',
        fromRgba(c.props['outline_color']),
        (v) => _patch({'outline_color': rgba(v).take(3).toList()}),
      ),
    dial(s, c, 'shade', 'Shadow', 0, 1, percent, 0),
  ];

  Widget _replace() => Builder(
    builder: (context) => Btn(
      'Replace with another file',
      icon: 'media',
      onTap: () async {
        final paths = await chooseMedia(
          context,
          s,
          soundOnly: isSound(s, c),
          picturesOnly: !isSound(s, c),
          single: true,
        );
        if (paths.isNotEmpty) s.replace(c, paths.first);
      },
    ),
  );

  /// A button for a search, which shows that one is running.
  Widget _search(String label, String icon, VoidCallback go) =>
      ValueListenableBuilder(
        valueListenable: s.findingKeys,
        builder: (_, busy, _) =>
            Btn(label, icon: icon, onTap: busy ? null : go),
      );

  /// How far the search is, and a way to end it.
  Widget _searching(String label) => ValueListenableBuilder(
    valueListenable: s.findingKeys,
    builder: (_, busy, _) => busy
        ? column([
            ValueListenableBuilder(
              valueListenable: s.studying,
              builder: (_, done, _) => Text(
                tr(done == null ? '$label…' : '$label… ${percent(done)}'),
                style: small,
              ),
            ),
            Btn('Stop', icon: 'x', onTap: () => s.run('stop_finding')),
          ])
        : const SizedBox.shrink(),
  );

  /// For things that lie over a video.
  List<Widget> _follow() => [
    ValueListenableBuilder(
      valueListenable: s.findingKeys,
      builder: (_, busy, _) => busy
          ? column([
              ValueListenableBuilder(
                valueListenable: s.studying,
                builder: (_, done, _) =>
                    Text(tr('Following… ${percent(done ?? 0)}'), style: small),
              ),
              Btn('Stop', icon: 'x', onTap: () => s.run('stop_finding')),
            ])
          : column([
              Btn(
                'Follow what is under it',
                icon: 'target',
                onTap: () => s.followObject(c, resize: false),
              ),
              Btn(
                'Follow and resize with it',
                icon: 'target',
                onTap: () => s.followObject(c, resize: true),
              ),
              Btn(
                'Follow, resize and turn',
                icon: 'target',
                onTap: () => s.followObject(c, resize: true, turn: true),
              ),
            ]),
    ),
    if (c.keys('x').isEmpty)
      const Empty(
        'Put this over a thing in the video that moves, then press Follow.',
      )
    else ...[
      _plain('shift_x', 'Beside it, across', -1, 1, 0),
      _plain('shift_y', 'Beside it, down', -1, 1, 0),
      Btn(
        'Stop moving',
        icon: 'x',
        onTap: () => s.clearKeys(c, ['x', 'y', 'scale']),
      ),
    ],
  ];

  List<Widget> _crop() {
    final crop = [
      for (final v in c.props['crop'] as List) (v as num).toDouble(),
    ];
    return [
      for (final (i, n) in ['Left', 'Top', 'Right', 'Bottom'].indexed)
        Dial(
          n,
          value: crop[i],
          min: 0,
          max: 0.9,
          reset: 0,
          show: percent,
          group: s.group,
          onChanged: (v, g) {
            // Always leave something visible.
            final limit = 0.95 - crop[(i + 2) % 4];
            _patch({
              'crop': [...crop]..[i] = v.clamp(0, limit).toDouble(),
            }, g);
          },
        ),
      Btn(
        'Reset crop',
        icon: 'undo',
        onTap: () => _patch({
          'crop': [0, 0, 0, 0],
        }),
      ),
    ];
  }

  /// Something in the picture that should not be there.
  List<Widget> _remove() => [
    ValueListenableBuilder(
      valueListenable: s.painting,
      builder: (_, now, _) => column(
        now == c.id
            ? [
                const Empty(
                  'Paint over what should go, all of it and a little around it.',
                ),
                ValueListenableBuilder(
                  valueListenable: s.brush,
                  builder: (_, v, _) => Dial(
                    'Brush',
                    value: v,
                    min: 0.02,
                    max: 0.4,
                    reset: 0.1,
                    show: percent,
                    group: s.group,
                    onChanged: (v, _) => s.brush.value = v,
                  ),
                ),
                ValueListenableBuilder(
                  valueListenable: s.painted,
                  builder: (_, lines, _) => column([
                    if (hasSpeed(s, c)) ...[
                      Btn(
                        'Remove it: it moves',
                        icon: 'target',
                        primary: true,
                        onTap: lines.isEmpty
                            ? null
                            : () => s.takeOut(moves: true),
                      ),
                      Btn(
                        'Remove it: it stays in place',
                        icon: 'check',
                        onTap: lines.isEmpty
                            ? null
                            : () => s.takeOut(moves: false),
                      ),
                    ] else
                      Btn(
                        'Remove it',
                        icon: 'check',
                        primary: true,
                        onTap: lines.isEmpty
                            ? null
                            : () => s.takeOut(moves: false),
                      ),
                    Row(
                      children: [
                        Expanded(
                          child: Btn(
                            'Undo line',
                            onTap: lines.isEmpty
                                ? null
                                : () => s.painted.value = [
                                    ...lines.take(lines.length - 1),
                                  ],
                          ),
                        ),
                        const SizedBox(width: 8),
                        Expanded(child: Btn('Cancel', onTap: s.stopPainting)),
                      ],
                    ),
                  ]),
                ),
              ]
            : [
                const Empty(
                  'Takes a thing or a passer-by out of the picture. What was behind it is taken from other moments of the video, or made up where it was never seen. Works best with a calm background.',
                ),
                Btn(
                  (c.props['erase'] as List).isEmpty
                      ? 'Paint over something'
                      : 'Paint over more',
                  icon: 'brush',
                  primary: true,
                  onTap: () => s.startPainting(c),
                ),
                if ((c.props['erase'] as List).isNotEmpty) ...[
                  if (hasSpeed(s, c))
                    _toggle('Follow it as it moves', 'erase_moves'),
                  Btn(
                    'Bring everything back',
                    icon: 'undo',
                    onTap: () => _patch({'erase': <Object>[]}),
                  ),
                  _studyNote(),
                ],
              ],
      ),
    ),
  ];

  /// Leaning in depth, and corners put onto something in the picture.
  List<Widget> _lean() => [
    const Label('Perspective'),
    ValueListenableBuilder(
      valueListenable: s.pinning,
      builder: (_, now, _) => column(
        now == c.id
            ? [
                const Empty(
                  'Drag the corners to where they belong, such as those of a screen or a sign.',
                ),
                Btn(
                  'Done',
                  icon: 'check',
                  primary: true,
                  onTap: () => s.pinning.value = null,
                ),
                Btn(
                  'Straighten',
                  icon: 'undo',
                  onTap: () => _patch({'pin': <Object>[]}),
                ),
              ]
            : [
                dial(
                  s,
                  c,
                  'tilt_x',
                  'Turn sideways',
                  -80,
                  80,
                  (v) => '${v.round()}°',
                  0,
                ),
                dial(
                  s,
                  c,
                  'tilt_y',
                  'Lean back',
                  -80,
                  80,
                  (v) => '${v.round()}°',
                  0,
                ),
                Btn(
                  'Move the corners',
                  icon: 'crop',
                  onTap: () => s.startPinning(c),
                ),
                if ((c.props['pin'] as List).isNotEmpty)
                  Btn(
                    'Straighten',
                    icon: 'undo',
                    onTap: () => _patch({'pin': <Object>[]}),
                  ),
              ],
      ),
    ),
  ];

  List<Widget> _mask() => [
    ValueListenableBuilder(
      valueListenable: s.drawing,
      builder: (_, now, _) => column(
        now == c.id
            ? [
                const Empty(
                  'Draw around a thing in the picture, or tap its corners one after another. Drag a corner to move it, tap it to remove it.',
                ),
                ValueListenableBuilder(
                  valueListenable: s.outline,
                  builder: (_, points, _) => Btn(
                    'Done',
                    icon: 'check',
                    primary: true,
                    onTap: points.length < 3 ? null : s.finishDrawing,
                  ),
                ),
                Row(
                  children: [
                    Expanded(
                      child: Btn(
                        'Start again',
                        onTap: () => s.outline.value = const [],
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Btn(
                        'Cancel',
                        onTap: () => s.finishDrawing(keep: false),
                      ),
                    ),
                  ],
                ),
              ]
            : _maskShape(),
      ),
    ),
  ];

  List<Widget> _maskShape() => [
    Pick(
      'Shape',
      (s.options['masks'] as List).cast(),
      c.props['mask'],
      (v) => v == 'drawn' && (c.props['mask_points'] as List).isEmpty
          ? s.startDrawing(c)
          : _patch({'mask': v}),
    ),
    Btn(
      c.props['mask'] == 'drawn' ? 'Change the drawing' : 'Draw a shape',
      icon: 'pen',
      onTap: () => s.startDrawing(c),
    ),
    if (c.props['mask'] != 'none') ...[
      dial(s, c, 'mask_size', 'Size', 0.05, 2, percent, 0.5),
      _plain('mask_feather', 'Feather', 0, 1, 0.05),
      // A layer is its mask: it is placed as a whole.
      if (!c.isLayer) ...[
        dial(s, c, 'mask_x', 'Across', -1, 1, percent, 0),
        dial(s, c, 'mask_y', 'Down', -1, 1, percent, 0),
        dial(
          s,
          c,
          'mask_rotation',
          'Rotation',
          -180,
          180,
          (v) => '${v.round()}°',
          0,
        ),
      ],
      _toggle('Show the outside instead', 'mask_invert'),
    ],
  ];

  List<Widget> _chroma() => [
    _toggle('Keep only people', 'cutout'),
    if (c.props['cutout'] != true)
      _plain('portrait', 'Blur behind people', 0, 1, 0),
    if (c.props['cutout'] == true || c.prop('portrait') > 0) _studyNote(),
    _toggle('Remove one colour', 'chroma'),
    if (c.props['chroma'] == true) ...[
      Seg(
        const {'g': 'Green', 'b': 'Blue'},
        switch (fromRgba(c.props['chroma_color'])) {
          final k when k == const Color(0xFF00FF00) => 'g',
          final k when k == const Color(0xFF0000FF) => 'b',
          _ => null,
        },
        (v) => _patch({
          'chroma_color': v == 'g' ? [0, 1, 0] : [0, 0, 1],
        }),
      ),
      ColorRow(
        'Colour',
        fromRgba(c.props['chroma_color']),
        (v) => _patch({'chroma_color': rgba(v).take(3).toList()}),
      ),
      if (!isSound(s, c) && c.media != null)
        ListenableBuilder(
          listenable: Listenable.merge([s.choosing, s.colouring]),
          builder: (_, _) => s.choosing.value == c.id
              ? column([
                  const Empty('Tap the colour in the preview that should go.'),
                  Btn(
                    'Cancel',
                    icon: 'x',
                    onTap: () => s.choosing.value = null,
                  ),
                ])
              : Btn(
                  s.colouring.value
                      ? 'Looking at the colours…'
                      : 'Pick it in the picture',
                  icon: 'target',
                  onTap: s.colouring.value ? null : () => s.startPicking(c),
                ),
        ),
      _plain('chroma_range', 'Range', 0, 1, 0.3),
      _plain('chroma_soft', 'Soft edge', 0, 1, 0),
      _plain('chroma_spill', 'Take off green or blue light', 0, 1, 1),
    ],
  ];

  Widget _plain(
    String prop,
    String label,
    double min,
    double max,
    double reset,
  ) => Dial(
    label,
    value: c.prop(prop),
    min: min,
    max: max,
    reset: reset,
    show: percent,
    group: s.group,
    onChanged: (v, g) => _patch({prop: v}, g),
  );

  Widget _toggle(String label, String prop) =>
      toggle(label, c.props[prop] as bool, (v) => _patch({prop: v}));

  /// Says so while the preview still shows the plain picture.
  Widget _studyNote() => ValueListenableBuilder(
    valueListenable: s.studying,
    builder: (_, done, _) => done == null
        ? const SizedBox.shrink()
        : Text(tr('Studying the picture… ${percent(done)}'), style: small),
  );

  /// Says so while the preview still plays the plain sound.
  Widget _soundNote() => ValueListenableBuilder(
    valueListenable: s.preparing,
    builder: (_, busy, _) => busy
        ? Text(tr('Preparing the sound…'), style: small)
        : const SizedBox.shrink(),
  );

  static String _side(double v) => switch ((v * 100).round()) {
    0 => tr('Centre'),
    final n when n < 0 => '${tr('Left')} ${-n}%',
    final n => '${tr('Right')} $n%',
  };

  List<Widget> _level() {
    final half = (secondsOf(c.duration) / 2).clamp(0.1, 10.0);
    final eq = [for (final v in c.props['eq'] as List) (v as num).toDouble()];
    return [
      dial(s, c, 'volume', 'Volume', 0, 2, percent, 1),
      dial(s, c, 'pan', 'Left or right', -1, 1, _side, 0),
      toggle(
        'Hear only this track',
        s.trackOf(c).solo,
        (v) => s.edit('track_flags', {'track': s.trackOf(c).id, 'solo': v}),
      ),
      _time(s, c, 'fade_in', 'Fade in', half),
      _time(s, c, 'fade_out', 'Fade out', half),
      const Label('Equaliser'),
      for (final (i, what) in ['Bass', 'Middle', 'Treble'].indexed)
        Dial(
          what,
          value: eq[i],
          min: -1,
          max: 1,
          reset: 0,
          show: (v) => '${(v * 15).round()} dB',
          group: s.group,
          onChanged: (v, g) => _patch({
            'eq': [...eq]..[i] = v,
          }, g),
        ),
    ];
  }

  List<Widget> _sound() => [
    if ((s.options['keeps'] as List).isNotEmpty)
      Seg(
        const {
          'all': 'All sound',
          'voice': 'Only voices',
          'music': 'No voices',
        },
        c.props['keep'] as String,
        (v) => _patch({'keep': v}),
      ),
    Btn(
      _clear ? 'Speech as it was' : 'Clearer speech',
      icon: _clear ? 'x' : 'mic',
      onTap: () =>
          _patch({'denoise': !_clear, 'voice': _clear ? 'none' : 'clear'}),
    ),
    _toggle('Remove background noise', 'denoise'),
    Pick(
      'Voice',
      (s.options['voices'] as List).cast(),
      c.props['voice'],
      (v) => _patch({'voice': v}),
    ),
    if (c.props['denoise'] == true ||
        c.props['voice'] != 'none' ||
        c.props['keep'] != 'all')
      _soundNote(),
    if (c.media!['frozen'] != true) ...[
      if (c.keys('volume').isEmpty)
        _search('Even out the loudness', 'vol', () => s.matchLevel(c)),
      if (s.trackOf(c).clips.length > 1)
        _search(
          'Even out the whole track',
          'vol',
          () => s.matchLevel(c, all: true),
        ),
      ValueListenableBuilder(
        valueListenable: pause,
        builder: (_, least, _) => column([
          _search(
            'Cut out pauses in speech',
            'split',
            () => s.cutPauses(c, least),
          ),
          Seg(
            {0.3: 'Over 0.3 s', 0.6: '0.6 s', 1.2: '1.2 s'},
            least,
            (v) => pause.value = v,
          ),
        ]),
      ),
      if ((s.options['speech'] as List).isNotEmpty) _words(),
    ],
    _search('Lower while others sound', 'vol', () => s.makeWay(c)),
    _searching('Listening'),
    if (c.keys('volume').isNotEmpty)
      Btn(
        'Same volume all the time',
        icon: 'x',
        onTap: () => s.clearKeys(c, ['volume']),
      ),
    if (c.beats.isNotEmpty && isSound(s, c)) ..._toBeat(),
    if (c.beats.isEmpty)
      ValueListenableBuilder(
        valueListenable: s.findingBeats,
        builder: (_, busy, _) => Btn(
          busy ? 'Listening for beats…' : 'Mark beats',
          icon: 'audio',
          onTap: busy ? null : () => s.findBeats(c),
        ),
      )
    else
      Btn(
        'Remove beat marks',
        icon: 'x',
        onTap: () => s.edit('beats', {'clip': c.id, 'beats': <int>[]}),
      ),
    if (isSound(s, c)) ...[_takes(), _replace()],
    if (!isSound(s, c))
      Btn(
        'Move sound to its own track',
        icon: 'link',
        onTap: () => s.edit('detach_audio', {'clip': c.id}),
      ),
  ];

  bool get _clear => c.props['denoise'] == true && c.props['voice'] == 'clear';

  /// The same moment recorded several times, one of which plays.
  Widget _takes() => Builder(
    builder: (context) => column([
      if (c.cameras.isNotEmpty) ...[
        const Label('Takes'),
        Seg(
          {for (var i = 0; i < c.cameras.length; i++) i: '${i + 1}'},
          c.cameras.indexOf(c.media!['asset'] as String),
          (i) => s.edit('take', {'clip': c.id, 'take': i}),
        ),
      ],
      if (c.cameras.length < 9)
        Btn(
          'Record another take',
          icon: 'mic',
          onTap: () async {
            final hush = (s.project!['tracks'] as List).length > 1;
            if (await s.record(silent: hush, again: c) && context.mounted) {
              await showRecorder(context, s);
            }
          },
        ),
    ]),
  );

  /// Cuts by reading instead of listening.
  Widget _words() => ValueListenableBuilder(
    valueListenable: s.transcribing,
    builder: (_, done, _) => done == null
        ? Btn(
            'Cut by its words',
            icon: 'text',
            onTap: (s.options['more_speech'] as List).contains(spoken.value)
                ? null
                : () => s.transcribe(c, _code(spoken), words: true),
          )
        : column([
            Text(tr('Listening… ${percent(done)}'), style: small),
            Btn('Stop', icon: 'x', onTap: () => s.run('stop_transcribing')),
          ]),
  );

  List<Widget> _toBeat() => [
    const Label('Cut the pictures to the beat'),
    ValueListenableBuilder(
      valueListenable: everyBeat,
      builder: (_, every, _) => column([
        Seg(
          const {1: 'Each', 2: '2nd', 4: '4th', 8: '8th'},
          every,
          (v) => everyBeat.value = v,
        ),
        Btn(
          every == 1
              ? 'End clips on a beat'
              : every == 2
              ? 'End clips on every 2nd beat'
              : 'End clips on every ${every}th beat',
          icon: 'split',
          onTap: s.tracks.first.clips.isEmpty
              ? null
              : () => s.cutToBeat(c, every),
        ),
      ]),
    ),
  ];

  void _curve(List<(double, double)> points, [String g = '']) =>
      s.edit('speed_curve', {
        'clip': c.id,
        'points': [
          for (final (x, y) in points) [x, y],
        ],
      }, g);

  List<Widget> _speed() => [
    Seg(
      const {false: 'Steady', true: 'Curve'},
      c.curve.isNotEmpty,
      (v) => v
          ? _curve(speedCurves.values.first)
          : s.edit('speed', {'clip': c.id, 'speed': 1.0}),
    ),
    if (c.curve.isNotEmpty) ...[
      CurveEditor(c.curve, _curve, group: s.group, key: ValueKey(c.id)),
      Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final e in speedCurves.entries)
            Btn(e.key, onTap: () => _curve(e.value)),
        ],
      ),
      const Empty('Drag the points. Tap an empty place to add one.'),
    ] else ...[
      Dial(
        'Speed',
        // As much room for slower as for faster, with the usual speed near the middle.
        value: math.log(c.speed) / math.ln2,
        min: math.log(0.1) / math.ln2,
        max: 3,
        reset: 0,
        show: (v) => '${math.pow(2, v).toStringAsFixed(2)}×',
        group: s.group,
        onChanged: (v, g) => s.edit('speed', {
          'clip': c.id,
          'speed': (math.pow(2, v) * 20).round() / 20,
        }, g),
      ),
      Seg(
        {
          0.25: '0.25×',
          0.5: '0.5×',
          1.0: '1×',
          2.0: '2×',
          4.0: '4×',
          8.0: '8×',
        },
        c.speed,
        (v) => s.edit('speed', {'clip': c.id, 'speed': v}),
      ),
    ],
    if ((s.assetOf(c)?.duration ?? 0) - c.used > s.frame)
      Dial(
        'Begins in the file at',
        value: secondsOf(c.media!['source_in']),
        min: 0,
        max: secondsOf(s.assetOf(c)!.duration - c.used),
        show: (v) => '${v.toStringAsFixed(1)} s',
        group: s.group,
        onChanged: (v, g) =>
            s.edit('slip', {'clip': c.id, 'from': timeOf(v)}, g),
      ),
    if (s.before(c) != null) cutMover(s, c),
    Btn(
      c.media!['reversed'] == true ? 'Play forwards' : 'Play in reverse',
      icon: 'reverse',
      onTap: () => s.edit('reverse', {'clip': c.id}),
    ),
    if (!isSound(s, c) && (c.speed < 1 || c.curve.any((p) => p.$2 < 1))) ...[
      _toggle('Smooth slow motion', 'flowing'),
      const Empty(
        'Works out the moments between two pictures. The preview may be slower.',
      ),
    ],
    if (!isSound(s, c)) ...[
      _search('Split at every new shot', 'split', () => s.splitScenes(c)),
      _searching('Looking'),
    ],
    if (hasSound(s, c) && (c.speed != 1 || c.curve.isNotEmpty)) ...[
      _toggle('Keep the natural pitch', 'keep_pitch'),
      if (c.props['keep_pitch'] == true) _soundNote(),
    ],
  ];

  List<Widget> _motion() => [
    for (final (prop, label) in [
      ('anim_in', 'Entrance'),
      ('anim_out', 'Exit'),
    ]) ...[
      Pick(label, (s.options['anims'] as List).cast(), c.props[prop], (v) {
        _patch({prop: v});
        if (v != 'none') {
          s.seek(
            prop == 'anim_in'
                ? c.start
                : c.end - (c.props['anim_out_time'] as int),
          );
          if (!s.playing.value) s.togglePlay();
        }
      }),
      if (c.props[prop] != 'none')
        _time(
          s,
          c,
          '${prop}_time',
          '$label length',
          secondsOf(c.duration).clamp(0.1, 3.0),
        ),
    ],
    Pick(
      'All the time',
      (s.options['loops'] as List).cast(),
      c.props['anim_loop'],
      (v) {
        _patch({'anim_loop': v});
        if (v != 'none' && !s.playing.value) s.togglePlay();
      },
    ),
    if (!c.isLayer) _plain('motion_blur', 'Motion blur', 0, 1, 0),
    if (c.animated)
      ValueListenableBuilder(
        valueListenable: s.playhead,
        builder: (_, at, _) => Pick(
          'From this keyframe to the next',
          const ['smooth', 'steady', 'speeding', 'slowing', 'hold', 'own'],
          c.easeAt(at),
          (v) => _ease(at, v == 'own' ? handlesOf(null) : v),
          name: (v) => v == 'own' ? 'Your own curve' : title(v),
        ),
      ),
    if (c.animated)
      ValueListenableBuilder(
        valueListenable: s.playhead,
        builder: (_, at, _) => c.easeAt(at) != 'own'
            ? const SizedBox.shrink()
            : column([
                HandleEditor(
                  handlesOf(c.keyBefore(at)),
                  (v, g) => _ease(at, v, g),
                  group: s.group,
                ),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (final e in ownCurves.entries)
                      Btn(e.key, onTap: () => _ease(at, e.value)),
                  ],
                ),
              ]),
      ),
    const Empty(
      'For your own movement, press the diamond beside a value, move the playhead, then change the value.',
    ),
  ];

  void _ease(int at, Object how, [String g = '']) => s.edit('ease', {
    'clip': c.id,
    'at': at,
    'ease': how is String ? how : {'own': how},
  }, g);

  void _style(Map<String, dynamic> p, [String g = '']) =>
      s.edit('style', {'clip': c.id, 'patch': p}, g);

  List<Widget> _text() {
    final t = c.text!;
    double n(String k) => (t[k] as num).toDouble();
    final back = fromRgba(t['background']);
    final typing = 'text-${c.id}';
    return [
      Field(
        t['text'],
        (v) => _style({'text': v}, typing),
        label: 'Text',
        lines: 2,
        onChanged: (v) => _style({'text': v}, typing),
      ),
      ValueListenableBuilder(
        valueListenable: s.speaking,
        builder: (_, busy, _) => Btn(
          busy ? 'Reading…' : 'Read it aloud',
          icon: 'vol',
          onTap: busy || (t['text'] as String).trim().isEmpty
              ? null
              : () => s.readAloud(c, _code(voice)),
        ),
      ),
      _language('Voice', voice),
      Pick(
        'Font',
        (s.options['fonts'] as List).cast(),
        t['font'],
        (v) => _style({'font': v}),
      ),
      Dial(
        'Size',
        value: n('size'),
        min: 0.02,
        max: 0.5,
        reset: 0.1,
        show: (v) => '${(v * 1000).round()}',
        group: s.group,
        onChanged: (v, g) => _style({'size': v}, g),
      ),
      Seg(
        const {'left': 'Left', 'center': 'Centre', 'right': 'Right'},
        t['align'] as String,
        (v) => _style({'align': v}),
      ),
      Row(
        children: [
          Expanded(
            child: Btn(
              'Bold',
              primary: t['bold'],
              onTap: () => _style({'bold': !(t['bold'] as bool)}),
            ),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Btn(
              'Italic',
              primary: t['italic'],
              onTap: () => _style({'italic': !(t['italic'] as bool)}),
            ),
          ),
        ],
      ),
      Dial(
        'Letter spacing',
        value: n('spacing'),
        min: -0.1,
        max: 1,
        reset: 0,
        show: (v) => '${(v * 100).round()}',
        group: s.group,
        onChanged: (v, g) => _style({'spacing': v}, g),
      ),
      Dial(
        'Line spacing',
        value: n('leading'),
        min: 0.6,
        max: 3,
        reset: 1.2,
        show: (v) => '${v.toStringAsFixed(1)}×',
        group: s.group,
        onChanged: (v, g) => _style({'leading': v}, g),
      ),
      Pick('Appears', (s.options['reveals'] as List).cast(), t['reveal'], (v) {
        _style({'reveal': v});
        if (v != 'none') {
          s.seek(c.start);
          if (!s.playing.value) s.togglePlay();
        }
      }),
      if (t['reveal'] != 'none')
        Dial(
          'Finished after',
          value: n('reveal_by'),
          min: 0.05,
          max: 1,
          reset: 1,
          show: (v) => '${percent(v)} of the clip',
          group: s.group,
          onChanged: (v, g) => _style({'reveal_by': v}, g),
        ),
      if (t['reveal'] == 'highlight')
        ColorRow(
          'Word being said',
          fromRgba(t['reveal_color']),
          (v) => _style({'reveal_color': rgba(v)}),
        ),
      ColorRow('Fill', fromRgba(t['color']), (v) => _style({'color': rgba(v)})),
      toggle(
        'Single words in another colour',
        fromRgba(t['accent'] ?? _off).a > 0,
        (v) => _style({
          'accent': v ? const [1.0, 0.8, 0.1, 1.0] : _off,
        }),
      ),
      if (fromRgba(t['accent'] ?? _off).a > 0) ...[
        const Empty('Put stars around them in the text, *like this*.'),
        ColorRow(
          'Their colour',
          fromRgba(t['accent']),
          (v) => _style({'accent': rgba(v)}),
        ),
      ],
      toggle(
        'Fade to a second colour',
        fromRgba(t['color2']).a > 0,
        (v) => _style({
          'color2': v
              ? const [0.98, 0.36, 0.55, 1.0]
              : const [0.0, 0.0, 0.0, 0.0],
        }),
      ),
      if (fromRgba(t['color2']).a > 0)
        ColorRow(
          'Second colour',
          fromRgba(t['color2']),
          (v) => _style({'color2': rgba(v)}),
        ),
      Dial(
        'Bend',
        value: n('bend'),
        min: -1,
        max: 1,
        reset: 0,
        show: (v) => '${(v * 100).round()}',
        group: s.group,
        onChanged: (v, g) => _style({'bend': v.abs() < 0.03 ? 0 : v}, g),
      ),
      Dial(
        'Glow',
        value: n('glow'),
        min: 0,
        max: 1,
        reset: 0,
        show: percent,
        group: s.group,
        onChanged: (v, g) => _style({'glow': v}, g),
      ),
      if (n('glow') > 0)
        ColorRow(
          'Glow colour',
          fromRgba(t['glow_color']),
          (v) => _style({'glow_color': rgba(v)}),
        ),
      Dial(
        'Outline',
        value: n('outline'),
        min: 0,
        max: 0.3,
        reset: 0,
        show: (v) => '${(v * 100).round()}',
        group: s.group,
        onChanged: (v, g) => _style({'outline': v}, g),
      ),
      if (n('outline') > 0)
        ColorRow(
          'Outline colour',
          fromRgba(t['outline_color']),
          (v) => _style({'outline_color': rgba(v)}),
        ),
      Dial(
        'Shadow',
        value: n('shadow'),
        min: 0,
        max: 1,
        reset: 0,
        show: percent,
        group: s.group,
        onChanged: (v, g) => _style({'shadow': v}, g),
      ),
      Dial(
        'Backing',
        value: back.a,
        min: 0,
        max: 1,
        reset: 0,
        show: percent,
        group: s.group,
        onChanged: (v, g) =>
            _style({'background': rgba(back.withValues(alpha: v))}, g),
      ),
      if (back.a > 0)
        ColorRow(
          'Backing colour',
          back,
          (v) => _style({'background': rgba(v.withValues(alpha: back.a))}),
        ),
      if (s.trackOf(c).clips.length > 1)
        Btn(
          'Use this style on the whole track',
          icon: 'copy',
          onTap: () {
            final g = s.group();
            final look = {...t}
              ..remove('text')
              ..remove('type');
            for (final x in s.trackOf(c).clips) {
              s.edit('style', {'clip': x.id, 'patch': look}, g);
            }
          },
        ),
    ];
  }

  List<Widget> _shape() => [
    ColorRow(
      'Colour',
      fromRgba(c.shape!['color']),
      (v) => s.edit('shape_color', {'clip': c.id, 'color': rgba(v)}),
    ),
  ];
}

/// Sections offered for a clip, in order, with their labels.
Map<String, String> sectionsFor(Session s, Clip c) => {
  if (c.cameras.isNotEmpty && !isSound(s, c)) 'cameras': 'Cameras',
  if (c.text != null) 'style': 'Text',
  if (c.shape != null) 'style': 'Colour',
  if (!isSound(s, c)) 'picture': c.isLayer ? 'Layer' : 'Picture',
  if (c.isLayer) 'mask': 'Mask',
  if (hasSound(s, c)) 'sound': 'Sound',
  if (hasSpeed(s, c)) 'speed': 'Speed',
  if (!isSound(s, c)) 'motion': 'Motion',
  if (c.isFilm) ...{'crop': 'Crop', 'mask': 'Mask'},
  if (c.media != null && !isSound(s, c)) ...{
    'crop': 'Crop',
    'mask': 'Mask',
    'chroma': 'Background',
    'remove': 'Remove',
  },
};

const ratios = {
  '9:16': (1080, 1920),
  '16:9': (1920, 1080),
  '1:1': (1080, 1080),
  '4:5': (1080, 1350),
  '21:9': (2520, 1080),
};

String? ratioOf(int w, int h) {
  for (final e in ratios.entries) {
    if (e.value.$1 * h == e.value.$2 * w) return e.key;
  }
  return null;
}

class ProjectPanel extends StatelessWidget {
  const ProjectPanel(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => column([
    const Label('Shape'),
    Seg({for (final r in ratios.keys) r: r}, ratioOf(s.width, s.height), (v) {
      final (w, h) = ratios[v]!;
      s.edit('canvas', {'width': w, 'height': h});
    }),
    if (s.isEmpty) ...[
      const Label('Frame rate'),
      Seg(
        const {24: '24', 25: '25', 30: '30', 60: '60'},
        s.fps.round(),
        (v) => s.edit('fps', {'fps': v}),
      ),
    ] else
      Empty('${s.fps.round()} frames a second, fixed once clips are added.'),
    ColorRow(
      'Background',
      fromRgba(s.project!['background']),
      (v) => s.edit('background', {'color': rgba(v).take(3).toList()}),
    ),
    Dial(
      'Blurred picture behind',
      value: (s.project!['backdrop'] as num).toDouble(),
      min: 0,
      max: 1,
      reset: 0,
      show: percent,
      group: s.group,
      onChanged: (v, g) => s.edit('backdrop', {'amount': v}, g),
    ),
    const Empty(
      'Fills the empty edges when a clip does not fit the frame. With “Keep only people” it softens what is behind them.',
    ),
    Credits(s),
    ...previewSettings(s),
    ValueListenableBuilder(
      valueListenable: s.dim,
      builder: (_, on, _) =>
          toggle('Show light brighter than white', on, s.setDim),
    ),
    const Empty(
      'For HDR videos: everything looks darker here, so that you can see what an HDR export keeps in bright places.',
    ),
    if (s.inside == null) ...[
      Btn(
        'Use this moment as the cover',
        icon: 'media',
        onTap: s.isEmpty
            ? null
            : () => s.edit('cover', {'at': s.playhead.value}),
      ),
      if (s.project!['cover'] case final int at)
        Row(
          children: [
            Expanded(
              child: Text(tr('Cover: ${clock(at, s.frame)}'), style: small),
            ),
            Btn('Go there', onTap: () => s.seek(at)),
            const SizedBox(width: 8),
            Btn('Remove', onTap: () => s.edit('cover', {})),
          ],
        ),
      const Empty(
        'Stands for the project here, and is kept in the video for apps that show covers.',
      ),
    ],
    ValueListenableBuilder(
      valueListenable: s.packing,
      builder: (_, done, _) => Btn(
        done == null ? 'Save as one file' : 'Saving… ${percent(done)}. Stop',
        icon: done == null ? 'folder' : 'x',
        onTap: s.isEmpty
            ? null
            : done == null
            ? s.pack
            : () => s.run('stop_packing'),
      ),
    ),
    const Empty(
      'Holds the project with its videos, photos and sound, to keep safe or open on another device.',
    ),
    Btn(
      'Save as a template',
      icon: 'copy',
      onTap: s.isEmpty
          ? null
          : () async {
              final name = await askName(
                context,
                'Save as a template',
                action: 'Save',
                label: 'Template name',
                name: s.name,
              );
              if (name != null &&
                  s.run('save_template', {'name': name}, true) != null) {
                s.say('Saved. Find “$name” on the start page.');
              }
            },
    ),
  ]);
}

/// How the preview is shown. Also part of the settings on the start page.
List<Widget> previewSettings(Session s) => [
  const Label('Preview quality'),
  ValueListenableBuilder(
    valueListenable: s.previewQuality,
    builder: (_, now, _) => Seg(
      const {0: 'Auto', 360: '360p', 720: '720p', 1080: '1080p'},
      now,
      s.setQuality,
    ),
  ),
  ValueListenableBuilder(
    valueListenable: s.lightCopies,
    builder: (_, on, _) => toggle(
      'Make light copies of videos above 1080p, for a smooth preview',
      on,
      s.setLightCopies,
    ),
  ),
  const Empty('Exports always use the originals at full quality.'),
  ValueListenableBuilder(
    valueListenable: s.hard,
    builder: (_, on, _) => toggle(
      Platform.isAndroid
          ? 'Decode and show videos with the phone’s video chip'
          : 'Decode videos with the graphics chip',
      on,
      s.setHard,
    ),
  ),
  Empty(
    s.hardWorks == false
        ? 'Tried on your videos: this device decodes them without it.'
        : 'Faster and cooler with large videos. Turns itself off if it causes trouble.',
  ),
];

const _off = [0.0, 0.0, 0.0, 0.0];

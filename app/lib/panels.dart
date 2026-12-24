import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'captions.dart';
import 'session.dart';
import 'ui.dart';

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
  'flv',
];
const imageTypes = ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif', 'tif', 'tiff'];
const soundTypes = ['mp3', 'wav', 'm4a', 'aac', 'flac', 'ogg', 'opus', 'wma'];

List<String> _anyCase(List<String> x) => [
  ...x,
  ...x.map((e) => e.toUpperCase()),
];

Future<List<String>> pickMedia({bool soundOnly = false}) async {
  final files = await openFiles(
    acceptedTypeGroups: [
      if (!soundOnly)
        XTypeGroup(
          label: 'Media',
          extensions: _anyCase([...videoTypes, ...imageTypes, ...soundTypes]),
        ),
      XTypeGroup(label: 'Sound', extensions: _anyCase(soundTypes)),
    ],
  );
  return [for (final f in files) f.path];
}

/// Which property editors make sense for a clip.
bool isSound(Session s, Clip c) => s.trackOf(c).kind == 'audio';
bool hasSound(Session s, Clip c) =>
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

  Future<void> _import() async =>
      widget.s.import(await pickMedia(soundOnly: widget.soundOnly));

  Future<void> _relink(Asset a) async {
    final paths = await pickMedia();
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
    return column([
      Btn(
        widget.soundOnly ? 'Import sound' : 'Import',
        icon: 'plus',
        primary: true,
        onTap: _import,
      ),
      if (all.isEmpty)
        Empty(
          widget.soundOnly
              ? 'Import music, voice or effects. Added sound starts at the playhead.'
              : 'Import videos, photos and sound. Your files stay where they are and never leave this device.',
        )
      else ...[
        if (all.length > 6)
          Field(
            query,
            (_) {},
            label: 'Search media',
            hint: 'Search media',
            onChanged: (v) => setState(() => query = v),
          ),
        if (!widget.soundOnly)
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

  Widget _tile(Asset a) {
    final s = widget.s;
    final gone = s.missing.contains(a.id);
    return Tile(
      label: a.name,
      onTap: () => gone ? _relink(a) : s.addMedia(a),
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (gone)
            const Center(
              child: Text(
                'Missing. Tap to find it',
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
          if (!gone && a.kind != 'audio')
            Positioned(
              right: 2,
              top: 2,
              child: Container(
                decoration: BoxDecoration(
                  color: C.ink.withValues(alpha: 0.7),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: IconBtn(
                  'copy',
                  'Add ${a.name} as overlay',
                  size: 26,
                  iconSize: 14,
                  onTap: () => s.addMedia(a, overlay: true),
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _sound(Asset a) => Container(
    padding: const EdgeInsets.fromLTRB(12, 6, 4, 6),
    decoration: BoxDecoration(
      color: C.raised,
      borderRadius: BorderRadius.circular(10),
    ),
    child: Row(
      children: [
        const Ico('audio', color: C.quiet),
        const SizedBox(width: 10),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                a.name,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
              Text(short(a.duration), style: small),
            ],
          ),
        ),
        IconBtn('plus', 'Add ${a.name}', onTap: () => widget.s.addMedia(a)),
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
      shadows: j['shadow'] == null
          ? null
          : const [Shadow(offset: Offset(1, 2), blurRadius: 3)],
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
              'Title',
              style: style.copyWith(
                color: null,
                foreground: Paint()
                  ..style = PaintingStyle.stroke
                  ..strokeWidth = 4
                  ..color = Colors.black,
              ),
            ),
          Text('Title', style: style),
        ],
      ),
    );
  }
}

class CaptionsPanel extends StatelessWidget {
  const CaptionsPanel(this.s, {super.key});
  final Session s;

  /// Captions are the text clips low in the frame that share a track.
  Track? get track {
    final c = s.clip;
    if (c?.text != null) return s.trackOf(c!);
    return s.tracks
        .where((t) => t.kind == 'text')
        .fold<Track?>(
          null,
          (a, b) => a == null || b.clips.length > a.clips.length ? b : a,
        );
  }

  static const style = {
    'size': 0.06,
    'background': [0.07, 0.07, 0.09, 0.8],
  };

  Future<void> _import() async {
    final f = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(label: 'Captions', extensions: _anyCase(['srt', 'vtt'])),
      ],
    );
    if (f == null) return;
    try {
      if (await f.length() > 4 << 20) throw const FormatException();
      final cues = parseCaptions(await f.readAsString());
      s.edit('add_captions', {
        'items': [
          for (final c in cues)
            {'start': c.start, 'end': c.end, 'text': c.text},
        ],
        'style': style,
      });
    } on Exception {
      s.say('That caption file could not be read');
    }
  }

  Future<void> _export(Track t) async {
    final to = await getSaveLocation(suggestedName: '${s.name}.srt');
    if (to == null) return;
    try {
      await File(to.path).writeAsString(
        writeSrt([
          for (final c in t.clips) Cue(c.start, c.end, c.text!['text']),
        ]),
      );
      s.say('Captions saved');
    } on FileSystemException {
      s.say('Could not write to that folder');
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = track;
    return column([
      Btn(
        'Add a caption here',
        icon: 'plus',
        primary: true,
        onTap: () => s.edit('add_text', {
          'at': s.playhead.value,
          'style': {...style, 'text': 'Caption'},
          'props': {'y': 0.36},
        }),
      ),
      Btn('Import SRT or VTT', icon: 'folder', onTap: _import),
      if (t == null)
        const Empty('Captions you add or import appear here, ready to edit.')
      else ...[
        for (final c in t.clips)
          Row(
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
          ),
        Btn('Export SRT', icon: 'down', onTap: () => _export(t)),
      ],
    ]);
  }
}

class StickerPanel extends StatelessWidget {
  const StickerPanel(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => TileGrid(width: 84, [
    for (final x in (s.options['shapes'] as List).cast<String>())
      Tile(
        label: title(x),
        aspect: 1,
        onTap: () => s.edit('add_shape', {
          'at': s.playhead.value,
          'shape': x,
          'color': rgba(C.accent),
        }),
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: look('shape_$x'),
        ),
      ),
  ]);
}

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
      if (now != 'none')
        Dial(
          'Strength',
          value: c.prop('${kind}_amount'),
          min: 0,
          max: 1,
          show: percent,
          group: s.group,
          onChanged: (v, g) => s.setProp(c, '${kind}_amount', v, g),
        ),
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

class FilterPanel extends StatefulWidget {
  const FilterPanel(this.s, {super.key});
  final Session s;
  @override
  State<FilterPanel> createState() => _FilterPanelState();
}

class _FilterPanelState extends State<FilterPanel> {
  bool adjust = false;
  @override
  Widget build(BuildContext context) => column([
    Seg(
      const {false: 'Filters', true: 'Adjust'},
      adjust,
      (v) => setState(() => adjust = v),
    ),
    adjust ? AdjustPanel(widget.s) : LookPanel(widget.s, 'filter'),
  ]);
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
    'vignette',
    'grain',
  ];
  @override
  Widget build(BuildContext context) {
    final c = s.target;
    if (c == null) return const Empty('Add a clip to the timeline first.');
    return column([
      for (final n in _names)
        Dial(
          title(n),
          value: c.prop(n),
          min: n == 'vignette' || n == 'grain' ? 0 : -1,
          max: 1,
          reset: 0,
          show: (v) => '${(v * 100).round()}',
          group: s.group,
          onChanged: (v, g) => s.setProp(c, n, v, g),
        ),
      dial(s, c, 'blur', 'Blur', 0, 1, percent, 0),
      Btn(
        'Reset all',
        icon: 'undo',
        onTap: () => s.edit('props', {
          'clip': c.id,
          'patch': {
            for (final n in [..._names, 'blur']) n: 0.0,
          },
        }),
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
    'sound' => _sound(),
    'speed' => _speed(),
    _ => _motion(),
  });

  List<Widget> _picture() => [
    dial(s, c, 'scale', 'Scale', 0.05, 4, percent, 1),
    dial(s, c, 'x', 'Across', -1, 1, percent, 0),
    dial(s, c, 'y', 'Down', -1, 1, percent, 0),
    dial(s, c, 'rotation', 'Rotation', -180, 180, (v) => '${v.round()}°', 0),
    dial(s, c, 'opacity', 'Opacity', 0, 1, percent, 1),
    if (c.media != null)
      Seg(
        const {false: 'Fit frame', true: 'Fill frame'},
        c.props['fill'] as bool,
        (v) => _patch({'fill': v}),
      ),
    Row(
      children: [
        Expanded(
          child: Btn(
            'Flip across',
            icon: 'trans',
            onTap: () => _patch({'flip_h': !(c.props['flip_h'] as bool)}),
          ),
        ),
        const SizedBox(width: 8),
        Expanded(
          child: Btn(
            'Flip down',
            icon: 'trans',
            onTap: () => _patch({'flip_v': !(c.props['flip_v'] as bool)}),
          ),
        ),
      ],
    ),
    Pick(
      'Blend',
      (s.options['blends'] as List).cast(),
      c.props['blend'],
      (v) => _patch({'blend': v}),
    ),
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

  List<Widget> _mask() => [
    Pick(
      'Shape',
      (s.options['masks'] as List).cast(),
      c.props['mask'],
      (v) => _patch({'mask': v}),
    ),
    if (c.props['mask'] != 'none') ...[
      _plain('mask_size', 'Size', 0.05, 2, 0.5),
      _plain('mask_feather', 'Feather', 0, 1, 0.05),
      _toggle('Show the outside instead', 'mask_invert'),
    ],
  ];

  List<Widget> _chroma() => [
    _toggle('Remove one colour', 'chroma'),
    if (c.props['chroma'] == true) ...[
      Seg(
        const {'g': 'Green', 'b': 'Blue'},
        null,
        (v) => _patch({
          'chroma_color': v == 'g' ? [0, 1, 0] : [0, 0, 1],
        }),
      ),
      ColorRow(
        'Colour',
        fromRgba(c.props['chroma_color']),
        (v) => _patch({'chroma_color': rgba(v).take(3).toList()}),
      ),
      _plain('chroma_range', 'Range', 0, 1, 0.3),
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

  Widget _toggle(String label, String prop) => MergeSemantics(
    child: Row(
      children: [
        Expanded(child: Text(label, style: const TextStyle(fontSize: 13))),
        Switch(
          value: c.props[prop] as bool,
          activeThumbColor: C.onAccent,
          activeTrackColor: C.accent,
          onChanged: (v) => _patch({prop: v}),
        ),
      ],
    ),
  );

  List<Widget> _sound() {
    final half = (secondsOf(c.duration) / 2).clamp(0.1, 10.0);
    return [
      dial(s, c, 'volume', 'Volume', 0, 2, percent, 1),
      _time(s, c, 'fade_in', 'Fade in', half),
      _time(s, c, 'fade_out', 'Fade out', half),
      if (!isSound(s, c))
        Btn(
          'Move sound to its own track',
          icon: 'link',
          onTap: () => s.edit('detach_audio', {'clip': c.id}),
        ),
    ];
  }

  List<Widget> _speed() => [
    Dial(
      'Speed',
      value: c.speed,
      min: 0.1,
      max: 4,
      reset: 1,
      show: (v) => '${v.toStringAsFixed(2)}×',
      group: s.group,
      onChanged: (v, g) =>
          s.edit('speed', {'clip': c.id, 'speed': (v * 20).round() / 20}, g),
    ),
    Seg(
      {0.25: '0.25×', 0.5: '0.5×', 1.0: '1×', 2.0: '2×', 4.0: '4×', 8.0: '8×'},
      c.speed,
      (v) => s.edit('speed', {'clip': c.id, 'speed': v}),
    ),
    Btn(
      c.media!['reversed'] == true ? 'Play forwards' : 'Play in reverse',
      icon: 'reverse',
      onTap: () => s.edit('reverse', {'clip': c.id}),
    ),
    const Empty('Sound changes pitch with speed.'),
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
    const Empty(
      'For your own movement, press the diamond beside Scale, Across, Down, Rotation or Opacity, move the playhead, then change the value.',
    ),
  ];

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
      ColorRow('Fill', fromRgba(t['color']), (v) => _style({'color': rgba(v)})),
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
  if (c.text != null) 'style': 'Text',
  if (c.shape != null) 'style': 'Colour',
  if (!isSound(s, c)) 'picture': 'Picture',
  if (hasSound(s, c)) 'sound': 'Sound',
  if (hasSpeed(s, c)) 'speed': 'Speed',
  if (!isSound(s, c)) 'motion': 'Motion',
  if (c.media != null && !isSound(s, c)) ...{
    'crop': 'Crop',
    'mask': 'Mask',
    'chroma': 'Key colour',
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
    const Label('Preview quality'),
    ListenableBuilder(
      listenable: s.previewQuality,
      builder: (context, _) => Seg(
        const {0: 'Auto', 360: '360p', 720: '720p', 1080: '1080p'},
        s.previewQuality.value,
        (v) {
          s.previewQuality.value = v;
          s.run('quality', {'short': v});
        },
      ),
    ),
    const Empty('Exports always use full quality.'),
  ]);
}

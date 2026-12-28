import 'dart:math' as math;
import 'dart:ui' show PointMode;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'platform.dart' show touch;
import 'session.dart';
import 'ui.dart';

const _ruler = 26.0, _gap = 6.0, _handle = 8.0;

class _Row {
  _Row(this.track, this.top, this.height);
  final Track track;
  final double top, height;
}

double _height(String kind) => switch (kind) {
  'main' => 52,
  'overlay' => 40,
  'audio' => 40,
  _ => 30,
};

/// Rows from top to bottom: text and overlays above the main track, sound below.
List<_Row> _layout(List<Track> tracks) {
  var y = _ruler + 4;
  return [
    for (final t in [
      ...tracks.where((t) => t.kind != 'audio').toList().reversed,
      ...tracks.where((t) => t.kind == 'audio'),
    ])
      () {
        final row = _Row(t, y, _height(t.kind));
        y += row.height + _gap;
        return row;
      }(),
  ];
}

/// Scroll and zoom, shared between the lanes, the headers and the toolbar.
class TimelineView extends ChangeNotifier {
  double perSecond = 60, x = 0, y = 0;
  bool snap = true;
  double? snapLine;

  void update(VoidCallback f) {
    f();
    notifyListeners();
  }

  void zoom(double factor, double anchor) => update(() {
    final t = (x + anchor) / perSecond;
    perSecond = (perSecond * factor).clamp(2.0, 800.0);
    x = t * perSecond - anchor;
  });
}

enum _Drag { none, scrub, pan, move, trimStart, trimEnd }

class Timeline extends StatefulWidget {
  const Timeline(
    this.s,
    this.view, {
    super.key,
    required this.phone,
    required this.onTransition,
  });
  final Session s;
  final TimelineView view;
  final bool phone;
  final ValueChanged<Clip> onTransition;
  @override
  State<Timeline> createState() => _TimelineState();
}

class _TimelineState extends State<Timeline> {
  Session get s => widget.s;
  TimelineView get v => widget.view;
  double _width = 0, _height = 0;
  Offset _down = Offset.zero;
  var _drag = _Drag.none;
  Clip? _grabbed;
  Offset _moved = Offset.zero;
  double _scale = 1;
  String _group = '';
  var _cursor = MouseCursor.defer;

  /// On phones the playhead stays in the middle and the lanes move under it.
  bool get phone => widget.phone;
  double get _left => phone ? _width / 2 : 10;

  @override
  void initState() {
    super.initState();
    s.playhead.addListener(_follow);
    s.addListener(_reveal);
    // Both may have changed while something else was on screen.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _follow();
      _reveal();
    });
  }

  @override
  void dispose() {
    s.playhead.removeListener(_follow);
    s.removeListener(_reveal);
    super.dispose();
  }

  String? _shown;

  /// Scrolls up or down to the track of what was just selected, such as a new clip.
  void _reveal() {
    if (s.selected == _shown || _drag != _Drag.none) return;
    _shown = s.selected;
    if (_shown == null || _height == 0) return;
    for (final r in _layout(s.tracks)) {
      if (!r.track.clips.any((c) => c.id == _shown)) continue;
      final low = r.top + r.height + 8 - _height, high = r.top - _ruler - 4;
      if (v.y < low || v.y > high) {
        v.update(() => v.y = v.y > high ? high : math.min(low, high));
      }
      return;
    }
  }

  void _follow() {
    if (_width == 0) return;
    final px = secondsOf(s.playhead.value) * v.perSecond;
    if (phone) {
      if (_drag != _Drag.move) v.update(() => v.x = px);
    } else if (_drag == _Drag.none &&
        (px - v.x > _width * (s.playing.value ? 0.9 : 1) - _left || px < v.x)) {
      v.update(() => v.x = math.max(0, px - _width * 0.1));
    }
  }

  double _xOf(int t) => _left + secondsOf(t) * v.perSecond - v.x;
  int _timeAt(double x) => timeOf((x - _left + v.x) / v.perSecond);

  void _clampScroll() {
    final total = secondsOf(s.duration) * v.perSecond;
    v.x = phone
        ? v.x.clamp(0.0, total)
        : v.x.clamp(0.0, math.max(0.0, total + 200 - _width));
    final rows = _layout(s.tracks);
    // On a phone the button to add media must not hide the last track.
    final under = phone ? 64.0 : 8.0;
    final bottom = rows.isEmpty
        ? 0.0
        : rows.last.top + rows.last.height + under;
    v.y = v.y.clamp(0.0, math.max(0.0, bottom - _height));
  }

  (Clip, _Row)? _hit(Offset p) {
    if (p.dy < _ruler) return null;
    for (final r in _layout(s.tracks)) {
      if (p.dy + v.y < r.top || p.dy + v.y > r.top + r.height) continue;
      // The selected clip's handles reach a little outside it.
      final sel = r.track.clips.where((c) => c.id == s.selected && !s.several);
      for (final c in [...sel, ...r.track.clips]) {
        final reach = c.id == s.selected && !s.several ? _handle : 0.0;
        if (p.dx >= _xOf(c.start) - reach && p.dx <= _xOf(c.end) + reach) {
          return (c, r);
        }
      }
    }
    return null;
  }

  Clip? _hitTransition(Offset p) {
    for (final r in _layout(s.tracks)) {
      if (r.track.kind != 'main') continue;
      for (final c in r.track.clips.skip(1)) {
        final at = Offset(_xOf(c.start), r.top + r.height / 2 - v.y);
        if ((p - at).distance < (phone ? 16 : 12)) return c;
      }
    }
    return null;
  }

  _Drag _edge(Offset p, Clip c) {
    final a = _xOf(c.start), b = _xOf(c.end);
    final reach = math.min(phone ? 22.0 : 9.0, (b - a) / 3);
    if (s.several || (phone && c.id != s.selected)) return _Drag.none;
    if (p.dx < a + reach) return _Drag.trimStart;
    if (p.dx > b - reach) return _Drag.trimEnd;
    return _Drag.none;
  }

  void _tap(TapUpDetails d) {
    final p = d.localPosition;
    if (p.dy < _ruler) {
      final near = s.markers.where((t) => (_xOf(t) - p.dx).abs() < 14);
      s.seek(near.firstOrNull ?? _timeAt(p.dx));
      return;
    }
    final keys = HardwareKeyboard.instance;
    if (s.picking.value || keys.isShiftPressed || primaryModifier) {
      final hit = _hit(p);
      if (hit != null && !hit.$2.track.locked) s.toggle(hit.$1.id);
      return;
    }
    final cut = _hitTransition(p);
    if (cut != null) return widget.onTransition(cut);
    final hit = _hit(p);
    s.selected = hit?.$1.id;
    if (hit == null && !phone) s.seek(_timeAt(p.dx));
  }

  void _begin(_Drag d, [Clip? c]) {
    _drag = d;
    _grabbed = c;
    _moved = Offset.zero;
    _group = s.group();
    if (c != null && !s.isSelected(c.id)) s.selected = c.id;
    if (s.playing.value) s.togglePlay();
  }

  void _scaleStart(ScaleStartDetails d) {
    _scale = 1;
    if (d.pointerCount > 1 || d.kind == PointerDeviceKind.trackpad) {
      return _begin(_Drag.pan);
    }
    // A finger on a wide screen scrolls, since there is no wheel; a selected clip it moves.
    final finger = !phone && d.kind == PointerDeviceKind.touch;
    final hit = _hit(_down);
    if (hit != null && !hit.$2.track.locked) {
      final e = _edge(_down, hit.$1);
      if (e != _Drag.none) return _begin(e, hit.$1);
      if (!phone && (!finger || s.isSelected(hit.$1.id))) {
        return _begin(_Drag.move, hit.$1);
      }
    }
    final pan = phone || finger && _down.dy >= _ruler;
    _begin(pan ? _Drag.pan : _Drag.scrub);
    if (!pan) s.seek(_timeAt(_down.dx));
  }

  void _scaleUpdate(ScaleUpdateDetails d) {
    if (d.pointerCount > 1 && _drag != _Drag.pan) return;
    if (d.scale != 1) {
      v.zoom(d.scale / _scale, phone ? 0 : d.localFocalPoint.dx - _left);
      _scale = d.scale;
    }
    _dragBy(d.focalPointDelta, d.localFocalPoint);
  }

  void _dragBy(Offset delta, Offset at) {
    _moved += delta;
    switch (_drag) {
      case _Drag.none:
        break;
      case _Drag.scrub:
        s.seek(_timeAt(at.dx));
      case _Drag.pan:
        v.update(() {
          v.x -= delta.dx;
          v.y -= delta.dy;
          _clampScroll();
        });
        if (phone && _scale == 1) s.seek(timeOf(v.x / v.perSecond));
      case _Drag.move:
        v.update(() => v.snapLine = _moveTarget().$2);
      case _Drag.trimStart || _Drag.trimEnd:
        _trim();
    }
  }

  /// Nearest edge, playhead or start within reach, or null.
  int? _snapTo(int t, String ignore) {
    if (!v.snap) return null;
    int? best;
    var reach = timeOf(9 / v.perSecond);
    for (final x in [
      0,
      s.playhead.value,
      ...s.markers,
      for (final c in s.clips)
        if (c.id != ignore && !(_drag == _Drag.move && s.isSelected(c.id))) ...[
          c.start,
          c.end,
          ...c.beatsBetween(t - reach, t + reach),
        ],
    ]) {
      if ((x - t).abs() < reach) {
        reach = (x - t).abs();
        best = x;
      }
    }
    return best;
  }

  /// Where the dragged clip would start, and the snap line's position if any.
  (int, double?) _moveTarget() {
    final c = _grabbed!;
    var start = c.start + timeOf(_moved.dx / v.perSecond);
    final a = _snapTo(start, c.id);
    final b = _snapTo(start + c.duration, c.id);
    int? line;
    if (a != null &&
        (b == null || (a - start).abs() <= (b - start - c.duration).abs())) {
      start = line = a;
    } else if (b != null) {
      start = b - c.duration;
      line = b;
    }
    return (math.max(0, start), line == null ? null : secondsOf(line));
  }

  void _trim() {
    final c = _grabbed!;
    final now = s.find(c.id);
    if (now == null) return;
    var want = timeOf(_moved.dx / v.perSecond);
    final left = _drag == _Drag.trimStart;
    // The main track closes gaps, so its left edge stays put: no snapping there.
    if (!(left && s.trackOf(c).kind == 'main')) {
      final edge = left ? c.start : c.end;
      final to = _snapTo(edge + want, c.id);
      if (to != null) want = to - edge;
    }
    if (left) {
      final done = c.duration - now.duration;
      s.edit('trim', {'clip': c.id, 'start': now.start + want - done}, _group);
    } else {
      s.edit('trim', {
        'clip': c.id,
        'end': now.start + c.duration + want,
      }, _group);
    }
    final after = s.find(c.id)!;
    if (!phone) s.seek(left ? after.start : after.end - s.frame);
  }

  void _end() {
    if (_drag == _Drag.move && _moved.distance > 3) {
      final c = _grabbed!;
      final from = s.trackOf(c);
      final (start, _) = _moveTarget();
      if (s.several) {
        s.edit('move_many', {
          'clips': [for (final x in s.selection) x.id],
          'by': start - c.start,
        });
      } else {
        final row = _rowFor(c, from);
        s.edit('move', {'clip': c.id, 'track': row, 'start': start});
      }
    }
    _drag = _Drag.none;
    _grabbed = null;
    v.update(() {
      v.snapLine = null;
      if (!phone) _clampScroll();
    });
    if (phone) _follow();
  }

  /// Track under the pointer when it can hold the clip, null for a new or free one.
  String? _rowFor(Clip c, Track from) {
    final y = _down.dy + _moved.dy + v.y;
    final picture =
        c.isFilm || c.media != null && s.assetOf(c)?.kind != 'audio';
    bool fits(Track t) =>
        !t.locked &&
        (t.kind == from.kind ||
            (picture && {'main', 'overlay'}.containsAll([t.kind, from.kind])));
    for (final r in _layout(s.tracks)) {
      if (y >= r.top - _gap && y < r.top + r.height) {
        return fits(r.track) ? r.track.id : from.id;
      }
    }
    return null;
  }

  void _signal(PointerSignalEvent e) {
    if (e is! PointerScrollEvent) return;
    GestureBinding.instance.pointerSignalResolver.register(e, (_) {
      if (primaryModifier) {
        v.zoom(math.exp(-e.scrollDelta.dy / 300), e.localPosition.dx - _left);
      } else {
        final sideways = HardwareKeyboard.instance.isShiftPressed;
        v.update(() {
          v.x += sideways ? e.scrollDelta.dy : e.scrollDelta.dx;
          if (!sideways) v.y += e.scrollDelta.dy;
        });
      }
      v.update(_clampScroll);
    });
  }

  void _hover(PointerHoverEvent e) {
    final hit = _hit(e.localPosition);
    final next = _hitTransition(e.localPosition) != null
        ? SystemMouseCursors.click
        : hit == null
        ? MouseCursor.defer
        : _edge(e.localPosition, hit.$1) == _Drag.none
        ? SystemMouseCursors.click
        : SystemMouseCursors.resizeLeftRight;
    if (next != _cursor) setState(() => _cursor = next);
  }

  @override
  Widget build(BuildContext context) {
    final lanes = LayoutBuilder(
      builder: (context, box) {
        _width = box.maxWidth;
        _height = box.maxHeight;
        return Listener(
          onPointerDown: (e) => _down = e.localPosition,
          onPointerSignal: _signal,
          child: MouseRegion(
            cursor: _cursor,
            onHover: _hover,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapUp: _tap,
              onScaleStart: _scaleStart,
              onScaleUpdate: _scaleUpdate,
              onScaleEnd: (_) => _end(),
              onLongPressStart: !phone
                  ? null
                  : (d) {
                      final hit = _hit(d.localPosition);
                      if (hit == null || hit.$2.track.locked) return;
                      HapticFeedback.selectionClick();
                      _begin(_Drag.move, hit.$1);
                    },
              onLongPressMoveUpdate: !phone
                  ? null
                  : (d) {
                      if (_drag != _Drag.move) return;
                      _dragBy(
                        d.localOffsetFromOrigin - _moved,
                        d.localPosition,
                      );
                    },
              onLongPressEnd: !phone ? null : (_) => _end(),
              child: ClipRect(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    RepaintBoundary(
                      child: CustomPaint(painter: _LanesPainter(this)),
                    ),
                    IgnorePointer(
                      child: RepaintBoundary(
                        child: CustomPaint(painter: _HeadPainter(this)),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
    return Semantics(
      label: tr('Timeline'),
      child: phone
          ? lanes
          : Row(
              children: [
                SizedBox(width: touch ? 136 : 112, child: _Headers(s, v)),
                Expanded(child: lanes),
              ],
            ),
    );
  }
}

class _Headers extends StatelessWidget {
  const _Headers(this.s, this.v);
  final Session s;
  final TimelineView v;

  @override
  Widget build(BuildContext context) => ClipRect(
    child: ListenableBuilder(
      listenable: Listenable.merge([s, v]),
      builder: (context, _) => Stack(
        children: [
          for (final r in _layout(s.tracks))
            Positioned(
              key: ValueKey(r.track.id),
              left: 8,
              right: 0,
              top: r.top - v.y,
              height: r.height,
              child: _header(r.track),
            ),
          // Covers rows scrolled under the ruler.
          const Positioned(
            left: 0,
            right: 0,
            top: 0,
            height: _ruler,
            child: ColoredBox(color: C.ink),
          ),
        ],
      ),
    ),
  );

  Widget _header(Track t) {
    return Container(
      decoration: BoxDecoration(
        color: C.panel,
        borderRadius: BorderRadius.circular(8),
      ),
      padding: const EdgeInsets.only(left: 8, right: 2),
      child: Row(
        children: [
          Expanded(
            child: Text(
              tr(title(t.kind)),
              style: small,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          ...trackFlags(s, t, size: touch ? 34 : 22, iconSize: touch ? 16 : 14),
        ],
      ),
    );
  }
}

/// Hides, silences and locks a track, as far as its kind can be.
List<Widget> trackFlags(
  Session s,
  Track t, {
  required double size,
  required double iconSize,
}) {
  Widget flag(String icon, String label, String name, bool on) => IconBtn(
    icon,
    label,
    size: size,
    iconSize: iconSize,
    color: on ? C.accent : C.quiet,
    onTap: () => s.edit('track_flags', {'track': t.id, name: !on}),
  );
  final sound = t.kind == 'audio';
  return [
    if (!sound)
      flag('eye', t.hidden ? 'Show track' : 'Hide track', 'hidden', t.hidden),
    if (sound || t.kind == 'main')
      flag('vol', t.muted ? 'Unmute track' : 'Mute track', 'muted', t.muted),
    if (t.kind != 'main')
      flag(
        'lock',
        t.locked ? 'Unlock track' : 'Lock track',
        'locked',
        t.locked,
      ),
  ];
}

/// The tracks from top to bottom, for phones, whose timeline has no room for their names.
class TracksPanel extends StatelessWidget {
  const TracksPanel(this.s, {super.key});
  final Session s;

  static String _what(Track t) =>
      t.clips.length == 1 ? '1 clip' : '${t.clips.length} clips';

  @override
  Widget build(BuildContext context) => Column(
    children: [
      for (final t in [
        ...s.tracks.where((t) => t.kind != 'audio').toList().reversed,
        ...s.tracks.where((t) => t.kind == 'audio'),
      ])
        Container(
          margin: const EdgeInsets.only(bottom: 8),
          padding: const EdgeInsets.fromLTRB(14, 4, 4, 4),
          constraints: const BoxConstraints(minHeight: 52),
          decoration: BoxDecoration(
            color: C.raised,
            borderRadius: BorderRadius.circular(10),
          ),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      tr(title(t.kind)),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(fontSize: 13),
                    ),
                    Text(tr(_what(t)), maxLines: 1, style: small),
                  ],
                ),
              ),
              ...trackFlags(s, t, size: 44, iconSize: 18),
            ],
          ),
        ),
    ],
  );
}

/// What a layer does to the film, in a few words.
String layerName(Clip c) {
  final p = c.props;
  final parts = [
    if (p['effect'] != 'none') tr(title(p['effect'])),
    if (p['filter'] != 'none') tr(title(p['filter'])),
    if (c.keys('blur').isNotEmpty || c.prop('blur') > 0) tr('Blur'),
  ];
  return parts.isEmpty ? tr('Layer') : '${tr('Layer')}: ${parts.join(', ')}';
}

class _LanesPainter extends CustomPainter {
  _LanesPainter(this.t) : super(repaint: Listenable.merge([t.s, t.v]));
  final _TimelineState t;

  static final _texts = <String, TextPainter>{};
  static TextPainter _text(String s, Color color, double max) {
    max = (max / 24).ceil() * 24;
    if (_texts.length > 400) {
      _texts.values.forEach(_dispose);
      _texts.clear();
    }
    return _texts['$s|${color.toARGB32()}|$max'] ??= TextPainter(
      text: TextSpan(
        text: s,
        style: TextStyle(
          fontFamily: 'Inter',
          fontSize: 11,
          fontWeight: FontWeight.w500,
          color: color,
        ),
      ),
      textDirection: TextDirection.ltr,
      maxLines: 1,
      ellipsis: '…',
    )..layout(maxWidth: max);
  }

  static void _dispose(TextPainter p) => p.dispose();

  @override
  void paint(Canvas canvas, Size size) {
    final s = t.s, v = t.v;
    if (!s.isOpen) return;
    final rows = _layout(s.tracks);
    canvas.save();
    canvas.clipRect(Rect.fromLTRB(0, _ruler, size.width, size.height));
    for (final r in rows) {
      final top = r.top - v.y;
      if (top > size.height || top + r.height < _ruler) continue;
      final faded =
          r.track.hidden ||
          (r.track.kind == 'audio' &&
              (r.track.muted ||
                  !r.track.solo && t.s.tracks.any((o) => o.solo)));
      if (faded) {
        canvas.saveLayer(
          Rect.fromLTWH(0, top, size.width, r.height),
          Paint()..color = const Color(0x66FFFFFF),
        );
      }
      for (final c in r.track.clips) {
        if (t._drag == _Drag.move && s.isSelected(c.id)) continue;
        final box = Rect.fromLTRB(
          t._xOf(c.start),
          top,
          t._xOf(c.end),
          top + r.height,
        );
        if (box.right < 0 || box.left > size.width) continue;
        _clip(canvas, size, c, r.track, box);
      }
      if (faded) canvas.restore();
      if (r.track.kind == 'main') {
        for (final c in r.track.clips.skip(1)) {
          _cut(
            canvas,
            Offset(t._xOf(c.start), top + r.height / 2),
            c.transition != null,
          );
        }
      }
    }
    final moving = t._grabbed;
    if (t._drag == _Drag.move && moving != null) {
      final by = t._moveTarget().$1 - moving.start;
      // Several clips keep their tracks, so only one follows the pointer up and down.
      final down = s.several ? 0.0 : t._moved.dy;
      for (final row in rows) {
        for (final c in row.track.clips.where((c) => s.isSelected(c.id))) {
          _clip(
            canvas,
            size,
            c,
            row.track,
            Rect.fromLTWH(
              t._xOf(c.start + by),
              row.top - v.y + down,
              secondsOf(c.duration) * v.perSecond,
              row.height,
            ),
          );
        }
      }
    }
    if (v.snapLine case final double x) {
      final px = t._left + x * v.perSecond - v.x;
      canvas.drawLine(
        Offset(px, _ruler),
        Offset(px, size.height),
        Paint()..color = C.accent.withValues(alpha: 0.7),
      );
    }
    canvas.restore();
    _drawRuler(canvas, size);
  }

  void _drawRuler(Canvas canvas, Size size) {
    const steps = [
      0.5,
      1.0,
      2.0,
      5.0,
      10.0,
      15.0,
      30.0,
      60.0,
      120.0,
      300.0,
      600.0,
      1800.0,
    ];
    final step = steps.firstWhere(
      (x) => x * t.v.perSecond > 72,
      orElse: () => 3600,
    );
    final first = math.max(
      0,
      ((t.v.x - t._left) / t.v.perSecond / step).floor(),
    );
    for (var i = first; ; i++) {
      final x = t._left + i * step * t.v.perSecond - t.v.x;
      if (x > size.width) break;
      canvas.drawLine(Offset(x, 6), Offset(x, 18), Paint()..color = C.line);
      final at = i * step;
      final label = step < 1 && i.isOdd
          ? '${at.toStringAsFixed(1)} s'
          : short(timeOf(at.toDouble()));
      _text(label, C.quiet, 72).paint(canvas, Offset(x + 5, 5));
    }
    final flag = Paint()..color = C.title;
    for (final m in t.s.markers) {
      final x = t._xOf(m);
      if (x < -10 || x > size.width + 10) continue;
      canvas.drawLine(
        Offset(x, 14),
        Offset(x, size.height),
        Paint()..color = C.title.withValues(alpha: 0.35),
      );
      canvas.drawPath(
        Path()
          ..moveTo(x - 5, 12)
          ..lineTo(x + 5, 12)
          ..lineTo(x + 5, 19)
          ..lineTo(x, 25)
          ..lineTo(x - 5, 19)
          ..close(),
        flag,
      );
    }
  }

  void _clip(Canvas canvas, Size size, Clip c, Track track, Rect box) {
    final s = t.s;
    final selected = s.isSelected(c.id);
    final asset = s.assetOf(c);
    final sound = track.kind == 'audio';
    final color = switch (track.kind) {
      'main' => C.video,
      _ when c.isLayer => C.layer,
      'overlay' => C.overlay,
      'text' => C.title,
      _ => C.audio,
    };
    final shape = RRect.fromRectAndRadius(
      Rect.fromLTRB(
        box.left + 0.5,
        box.top,
        math.max(box.left + 2, box.right - 0.5),
        box.bottom,
      ),
      const Radius.circular(8),
    );
    canvas.save();
    canvas.clipRRect(shape);
    canvas.drawRect(box, Paint()..color = color);
    // Only what is on screen, however long the clip is.
    final from = math.max(box.left, 0.0), to = math.min(box.right, size.width);
    final strip = asset == null || sound ? null : s.thumbs[asset.id];
    if (strip != null) _thumbs(canvas, c, asset!, strip, box, from, to);
    if (sound && asset != null) _wave(canvas, c, asset, box, from, to);
    _beats(canvas, c, box, from, to);
    canvas.restore();

    final missing = asset != null && s.missing.contains(asset.id);
    var label =
        c.text?['text'] as String? ??
        (c.shape != null
            ? tr(title(c.shape!['shape']))
            : c.isLayer
            ? layerName(c)
            : c.isFilm
            ? tr('Combined clip')
            : asset?.name ?? '');
    label = label.replaceAll('\n', ' ');
    if (missing) label = '${tr('Missing')}: $label';
    if (c.curve.isNotEmpty) label += '  ${tr('Curve')}';
    if (c.speed != 1) label += '  ${_speed(c.speed)}';
    final room = to - from - 20;
    if (room > 16 && label.isNotEmpty) {
      final chip = strip != null || missing;
      final p = _text(
        label,
        missing
            ? C.danger
            : track.kind == 'text'
            ? C.onAccent
            : Colors.white,
        room,
      );
      final at = Offset(
        math.max(box.left, 0) + (selected ? 13 : 7),
        chip || sound ? box.top + 3 : box.center.dy - p.height / 2,
      );
      canvas.save();
      canvas.clipRRect(shape);
      if (chip) {
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(at.dx - 4, at.dy - 1, p.width + 8, p.height + 2),
            const Radius.circular(4),
          ),
          Paint()..color = const Color(0xD9111318),
        );
      }
      p.paint(canvas, at);
      canvas.restore();
    }
    if (c.group != null && box.width > 40) {
      final at = Offset(box.right - 20, box.top + 3);
      drawIcon(canvas, 'link', at, 12, selected ? C.accent : Colors.white);
    }
    if (selected) {
      canvas.drawRRect(
        shape,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = C.accent,
      );
      if (!track.locked && !s.several && box.width > 24) {
        for (final left in [true, false]) {
          final x = left ? box.left : box.right - _handle;
          canvas.drawRRect(
            RRect.fromRectAndCorners(
              Rect.fromLTWH(x, box.top, _handle, box.height),
              topLeft: Radius.circular(left ? 8 : 0),
              bottomLeft: Radius.circular(left ? 8 : 0),
              topRight: Radius.circular(left ? 0 : 8),
              bottomRight: Radius.circular(left ? 0 : 8),
            ),
            Paint()..color = C.accent,
          );
          canvas.drawLine(
            Offset(x + _handle / 2, box.center.dy - 6),
            Offset(x + _handle / 2, box.center.dy + 6),
            Paint()
              ..color = C.onAccent
              ..strokeWidth = 1.5,
          );
        }
      }
      final times = {
        for (final k in (c.j['keys'] as Map).values)
          for (final p in k as List) p['t'] as int,
      };
      for (final k in times) {
        final at = Offset(
          box.left + secondsOf(k) * t.v.perSecond,
          box.bottom - 7,
        );
        canvas.drawPath(
          Path()
            ..moveTo(at.dx, at.dy - 5)
            ..lineTo(at.dx + 5, at.dy)
            ..lineTo(at.dx, at.dy + 5)
            ..lineTo(at.dx - 5, at.dy)
            ..close(),
          Paint()..color = C.accent,
        );
      }
    }
  }

  static String _speed(double v) =>
      '${v.toStringAsFixed(v == v.roundToDouble() ? 0 : 2)}×';

  void _thumbs(
    Canvas canvas,
    Clip c,
    Asset a,
    Strip strip,
    Rect box,
    double from,
    double to,
  ) {
    final tw = strip.image.width / strip.tiles,
        th = strip.image.height.toDouble();
    final w = math.max(12.0, box.height * tw / th);
    final paint = Paint()..filterQuality = FilterQuality.medium;
    for (
      var x = box.left + ((from - box.left) / w).floor() * w;
      x < to;
      x += w
    ) {
      final mid = t._timeAt(math.min(x + w / 2, box.right));
      final i = strip.tiles == 1 || a.duration == 0
          ? 0
          : ((a.repeats ? c.sourceTime(mid) % a.duration : c.sourceTime(mid)) *
                    strip.tiles ~/
                    a.duration)
                .clamp(0, strip.tiles - 1);
      canvas.drawImageRect(
        strip.image,
        Rect.fromLTWH(i * tw, 0, tw, th),
        Rect.fromLTWH(x, box.top, w + 0.5, box.height),
        paint,
      );
    }
  }

  void _beats(Canvas canvas, Clip c, Rect box, double from, double to) {
    // Too close to tell apart: show every second, fourth... beat instead.
    final all = c.beatsBetween(t._timeAt(from), t._timeAt(to)).toList();
    if (all.isEmpty) return;
    var every = 1;
    while ((to - from) / all.length * every < 5) {
      every *= 2;
    }
    // Counted from the clip's first beat so that dots keep still while scrolling.
    final first = every == 1 ? 0 : c.beatsBetween(c.start, all.first).length;
    canvas.drawPoints(
      PointMode.points,
      [
        for (final (i, b) in all.indexed)
          if ((first + i) % every == 0) Offset(t._xOf(b), box.bottom - 4),
      ],
      Paint()
        ..strokeWidth = 4
        ..strokeCap = StrokeCap.round
        ..color = const Color(0xFFFFE08A),
    );
  }

  void _wave(Canvas canvas, Clip c, Asset a, Rect box, double from, double to) {
    final peaks = t.s.peaks[a.id];
    if (peaks == null) return;
    const stride = 3.0;
    final mid = box.top + 16 + (box.height - 18) / 2,
        half = (box.height - 20) / 2;
    final volume = c.prop('volume').clamp(0.0, 1.5);
    final pts = <Offset>[];
    double at(double x) => secondsOf(c.sourceTime(t._timeAt(x))) * t.s.peakRate;
    // Bars stay glued to the clip, not to the screen.
    for (
      var x = box.left + ((from - box.left) / stride).floor() * stride;
      x < to;
      x += stride
    ) {
      var a = at(x).floor(), b = at(x + stride).ceil();
      if (a > b) (a, b) = (b, a);
      var p = 0;
      for (var i = math.max(0, a); i < math.min(b, peaks.length); i++) {
        p = math.max(p, peaks[i]);
      }
      final h = math.max(
        0.5,
        math.min(1.0, math.pow(p / 255, 0.7) * volume) * half,
      );
      pts
        ..add(Offset(x + 1, mid - h))
        ..add(Offset(x + 1, mid + h));
    }
    canvas.drawPoints(
      PointMode.lines,
      pts,
      Paint()
        ..strokeWidth = 1.6
        ..color = const Color(0xCCD5F5EC),
    );
  }

  void _cut(Canvas canvas, Offset at, bool on) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromCenter(center: at, width: 18, height: 18),
        const Radius.circular(5),
      ),
      Paint()..color = on ? C.accent : C.text,
    );
    drawIcon(
      canvas,
      on ? 'trans' : 'plus',
      at - const Offset(6, 6),
      12,
      C.onAccent,
    );
  }

  @override
  bool shouldRepaint(_LanesPainter old) => true;
}

class _HeadPainter extends CustomPainter {
  _HeadPainter(this.t) : super(repaint: Listenable.merge([t.s.playhead, t.v]));
  final _TimelineState t;
  @override
  void paint(Canvas canvas, Size size) {
    final x = t._xOf(t.s.playhead.value);
    if (x < -8 || x > size.width + 8) return;
    final p = Paint()..color = C.accent;
    canvas.drawRect(Rect.fromLTWH(x - 0.75, 4, 1.5, size.height), p);
    canvas.drawRRect(
      RRect.fromRectAndCorners(
        Rect.fromLTWH(x - 6, 2, 12, 13),
        topLeft: const Radius.circular(4),
        topRight: const Radius.circular(4),
        bottomLeft: const Radius.circular(6),
        bottomRight: const Radius.circular(6),
      ),
      p,
    );
  }

  @override
  bool shouldRepaint(_HeadPainter old) => true;
}

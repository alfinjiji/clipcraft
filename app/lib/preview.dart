import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart' hide Clip;

import 'session.dart';
import 'ui.dart';

/// The picture, with handles on the selected clip.
class Preview extends StatefulWidget {
  const Preview(this.s, this.texture, {super.key});
  final Session s;
  final int? texture;
  @override
  State<Preview> createState() => _PreviewState();
}

class _PreviewState extends State<Preview> {
  Session get s => widget.s;
  Clip? _held;
  Map<String, dynamic>? _box;
  bool _resize = false;
  Offset _down = Offset.zero, _total = Offset.zero;
  double _x = 0, _y = 0, _scale = 1, _turn = 0;
  String _group = '';
  bool _midX = false, _midY = false;

  // Drawing a mask: the corner that is held, or the line being drawn freely.
  int? _corner;
  List<Offset>? _line;

  /// The frame a mask is drawn in.
  Map<String, dynamic>? get _canvas => s.find(s.drawing.value)?.isLayer ?? false
      ? const {'x': 0.5, 'y': 0.5, 'w': 1, 'h': 1, 'rotation': 0}
      : _boundsOf(s.drawing.value);

  static Offset _toMask(Map b, Offset p, Size size) {
    final l = _local(b, p, size), h = _half(b, size);
    return Offset(
      (l.dx / h.width).clamp(-2.0, 2.0),
      (l.dy / h.height).clamp(-2.0, 2.0),
    );
  }

  static Offset _inClip(Offset m, Size half) =>
      Offset(m.dx * half.width, m.dy * half.height);

  int? _nearCorner(Offset p, Size size) {
    final b = _canvas;
    if (b == null) return null;
    final l = _local(b, p, size), h = _half(b, size);
    int? best;
    var reach = 22.0;
    for (final (i, m) in s.outline.value.indexed) {
      final d = (_inClip(m, h) - l).distance;
      if (d < reach) (best, reach) = (i, d);
    }
    return best;
  }

  void _drawTap(Offset p, Size size) {
    final b = _canvas;
    if (b == null) return;
    final now = [...s.outline.value];
    final hit = _nearCorner(p, size);
    if (hit != null) {
      now.removeAt(hit);
    } else if (now.length < 32) {
      final h = _half(b, size), l = _local(b, p, size);
      // On a side it goes between the two corners, otherwise at the end.
      var at = now.length;
      for (var i = 0; now.length > 2 && i < now.length; i++) {
        final u = _inClip(now[i], h), v = _inClip(now[(i + 1) % now.length], h);
        if (distanceToLine(l, u, v) < 10) at = i + 1;
      }
      now.insert(at, _toMask(b, p, size));
    }
    s.outline.value = now;
  }

  void _drawStart(Size size) {
    _corner = _nearCorner(_down, size);
    final b = _canvas;
    _line = _corner == null && s.outline.value.length < 3 && b != null
        ? [_toMask(b, _down, size)]
        : null;
  }

  void _drawUpdate(Offset p, Size size) {
    final b = _canvas;
    if (b == null) return;
    final m = _toMask(b, p, size);
    if (_corner case final i?) {
      s.outline.value = [...s.outline.value]..[i] = m;
    } else if (_line case final l?) {
      l.add(m);
      s.outline.value = [...l];
    }
  }

  void _drawEnd() {
    if (_line case final l?) s.outline.value = fewer(l, 32);
    _corner = null;
    _line = null;
  }

  Map<String, dynamic>? _boundsOf(String? id) =>
      s.bounds.value.where((b) => b['id'] == id).lastOrNull;

  static double _n(Map b, String k) => (b[k] as num).toDouble();

  /// Pointer position in the clip's own unrotated frame, in pixels from its centre.
  static Offset _local(Map b, Offset p, Size size) {
    final d = p - Offset(_n(b, 'x') * size.width, _n(b, 'y') * size.height);
    final a = -_n(b, 'rotation') * math.pi / 180;
    return Offset(
      d.dx * math.cos(a) - d.dy * math.sin(a),
      d.dx * math.sin(a) + d.dy * math.cos(a),
    );
  }

  static Size _half(Map b, Size size) =>
      Size(_n(b, 'w') * size.width / 2, _n(b, 'h') * size.height / 2);

  String? _hit(Offset p, Size size) {
    final t = s.playhead.value;
    final under = [
      for (final b in s.bounds.value.reversed)
        if (_local(b, p, size) case final l
            when l.dx.abs() <= math.max(_half(b, size).width, 14) &&
                l.dy.abs() <= math.max(_half(b, size).height, 14))
          ?s.find(b['id']),
    ];
    // During a transition the leaving clip is drawn too; prefer the current one.
    return (under.where((c) => t >= c.start && t < c.end).firstOrNull ??
            under.firstOrNull)
        ?.id;
  }

  bool _onCorner(Offset p, Size size) {
    final b = _boundsOf(s.selected);
    if (b == null) return false;
    final l = _local(b, p, size), h = _half(b, size);
    return (Offset(l.dx.abs(), l.dy.abs()) - Offset(h.width, h.height))
            .distance <
        20;
  }

  void _start(ScaleStartDetails d, Size size) {
    _held = null;
    _resize = d.pointerCount == 1 && _onCorner(_down, size);
    final id = _resize
        ? s.selected
        : (_boundsOf(s.selected) != null && _hitSelected(_down, size))
        ? s.selected
        : _hit(_down, size);
    final c = s.find(id);
    if (c == null || s.trackOf(c).locked) return;
    if (s.playing.value) s.togglePlay();
    s.selected = c.id;
    _held = c;
    _box = _boundsOf(c.id);
    _group = s.group();
    _total = Offset.zero;
    final t = s.playhead.value;
    _x = c.propAt('x', t);
    _y = c.propAt('y', t);
    _scale = c.propAt('scale', t);
    _turn = c.propAt('rotation', t);
  }

  bool _hitSelected(Offset p, Size size) {
    final b = _boundsOf(s.selected)!;
    final l = _local(b, p, size), h = _half(b, size);
    return l.dx.abs() <= h.width && l.dy.abs() <= h.height;
  }

  void _update(ScaleUpdateDetails d, Size size) {
    final c = _held;
    final now = c == null ? null : s.find(c.id);
    if (now == null) return;
    _total += d.focalPointDelta;
    if (_resize) {
      final b = _box!;
      final mid = Offset(_n(b, 'x') * size.width, _n(b, 'y') * size.height);
      final from = math.max((_down - mid).distance, 1.0);
      final k = (d.localFocalPoint - mid).distance / from;
      return s.setProp(now, 'scale', (_scale * k).clamp(0.02, 20.0), _group);
    }
    if (d.pointerCount > 1) {
      s.setProp(now, 'scale', (_scale * d.scale).clamp(0.02, 20.0), _group);
      if (d.rotation.abs() > 0.05) {
        s.setProp(
          s.find(c!.id)!,
          'rotation',
          _turn + d.rotation * 180 / math.pi,
          _group,
        );
      }
    }
    var x = _x + _total.dx / size.width, y = _y + _total.dy / size.height;
    _midX = x.abs() * size.width < 6;
    _midY = y.abs() * size.height < 6;
    if (_midX) x = 0;
    if (_midY) y = 0;
    s.setProp(s.find(c!.id)!, 'x', x.clamp(-10.0, 10.0), _group);
    s.setProp(s.find(c.id)!, 'y', y.clamp(-10.0, 10.0), _group);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: s,
    builder: (context, _) => Center(
      child: AspectRatio(
        aspectRatio: s.isOpen ? s.width / s.height : 1,
        child: LayoutBuilder(
          builder: (context, box) {
            final size = box.biggest;
            return Semantics(
              label: 'Preview',
              image: true,
              child: Listener(
                onPointerDown: (e) => _down = e.localPosition,
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapUp: (d) => s.drawing.value != null
                      ? _drawTap(d.localPosition, size)
                      : s.selected = _hit(d.localPosition, size),
                  onScaleStart: (d) => s.drawing.value != null
                      ? _drawStart(size)
                      : _start(d, size),
                  onScaleUpdate: (d) => s.drawing.value != null
                      ? _drawUpdate(d.localFocalPoint, size)
                      : _update(d, size),
                  onScaleEnd: (_) => setState(() {
                    _drawEnd();
                    _held = null;
                    _midX = _midY = false;
                  }),
                  child: Stack(
                    fit: StackFit.expand,
                    clipBehavior: ui.Clip.none,
                    children: [
                      const ColoredBox(color: Colors.black),
                      if (widget.texture != null)
                        Texture(
                          textureId: widget.texture!,
                          filterQuality: FilterQuality.medium,
                        ),
                      IgnorePointer(
                        child: CustomPaint(painter: _HandlePainter(this)),
                      ),
                    ],
                  ),
                ),
              ),
            );
          },
        ),
      ),
    ),
  );
}

double distanceToLine(Offset p, Offset a, Offset b) {
  final e = b - a, w = p - a;
  final f = e.distanceSquared == 0
      ? 0.0
      : ((w.dx * e.dx + w.dy * e.dy) / e.distanceSquared).clamp(0.0, 1.0);
  return (w - e * f).distance;
}

/// The same outline with at most [most] corners, leaving out those that matter least.
List<Offset> fewer(List<Offset> line, int most) {
  List<Offset> thin(List<Offset> l, double off) {
    if (l.length < 3) return l;
    var far = 0.0, at = 0;
    for (var i = 1; i < l.length - 1; i++) {
      final d = distanceToLine(l[i], l.first, l.last);
      if (d > far) (far, at) = (d, i);
    }
    if (far <= off) return [l.first, l.last];
    return [
      ...thin(l.sublist(0, at + 1), off),
      ...thin(l.sublist(at), off).skip(1),
    ];
  }

  // The line ends about where it began: its last point adds nothing.
  if (line.length > 4 && (line.last - line.first).distance < 0.05) {
    line = line.sublist(0, line.length - 1);
  }
  for (var off = 0.008; ; off *= 1.4) {
    final l = thin(line, off);
    if (l.length <= most) return l;
  }
}

class _HandlePainter extends CustomPainter {
  _HandlePainter(this.t)
    : super(
        repaint: Listenable.merge([
          t.s,
          t.s.bounds,
          t.s.playing,
          t.s.guides,
          t.s.drawing,
          t.s.outline,
        ]),
      );
  final _PreviewState t;
  @override
  void paint(Canvas canvas, Size size) {
    if (t.s.guides.value) _guides(canvas, size);
    if (t.s.drawing.value != null) return _drawing(canvas, size);
    final b = t._boundsOf(t.s.selected);
    if (b == null || t.s.playing.value) return;
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.5
      ..color = C.accent;
    if (t._held != null) {
      final guide = Paint()..color = C.accent.withValues(alpha: 0.6);
      if (t._midX) {
        canvas.drawLine(
          Offset(size.width / 2, 0),
          Offset(size.width / 2, size.height),
          guide,
        );
      }
      if (t._midY) {
        canvas.drawLine(
          Offset(0, size.height / 2),
          Offset(size.width, size.height / 2),
          guide,
        );
      }
    }
    final h = _PreviewState._half(b, size);
    canvas.translate(
      _PreviewState._n(b, 'x') * size.width,
      _PreviewState._n(b, 'y') * size.height,
    );
    canvas.rotate(_PreviewState._n(b, 'rotation') * math.pi / 180);
    final box = Rect.fromCenter(
      center: Offset.zero,
      width: h.width * 2,
      height: h.height * 2,
    );
    canvas.drawRect(box, line);
    for (final p in [
      box.topLeft,
      box.topRight,
      box.bottomLeft,
      box.bottomRight,
    ]) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(center: p, width: 10, height: 10),
          const Radius.circular(3),
        ),
        Paint()..color = C.accent,
      );
    }
  }

  /// Thirds, and the part that no phone or app covers.
  void _guides(Canvas canvas, Size size) {
    final thin = Paint()..color = const Color(0x66FFFFFF);
    for (final f in [1 / 3, 2 / 3]) {
      canvas.drawLine(
        Offset(size.width * f, 0),
        Offset(size.width * f, size.height),
        thin,
      );
      canvas.drawLine(
        Offset(0, size.height * f),
        Offset(size.width, size.height * f),
        thin,
      );
    }
    // In upright videos apps put their buttons at the right and words at the bottom.
    final safe = size.height > size.width * 1.5
        ? Rect.fromLTRB(
            size.width * 0.06,
            size.height * 0.1,
            size.width * 0.86,
            size.height * 0.8,
          )
        : Rect.fromLTRB(
            size.width * 0.05,
            size.height * 0.05,
            size.width * 0.95,
            size.height * 0.95,
          );
    canvas.drawRect(
      safe,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5
        ..color = const Color(0xCCFFE08A),
    );
  }

  void _drawing(Canvas canvas, Size size) {
    final b = t._canvas;
    if (b == null) return;
    final h = _PreviewState._half(b, size);
    canvas.translate(
      _PreviewState._n(b, 'x') * size.width,
      _PreviewState._n(b, 'y') * size.height,
    );
    canvas.rotate(_PreviewState._n(b, 'rotation') * math.pi / 180);
    final at = [for (final m in t.s.outline.value) _PreviewState._inClip(m, h)];
    if (at.isEmpty) return;
    final path = Path()..addPolygon(at, t._line == null && at.length > 2);
    if (t._line == null && at.length > 2) {
      canvas.drawPath(path, Paint()..color = C.accent.withValues(alpha: 0.2));
    }
    for (final (width, color) in [(4.0, C.ink), (2.0, C.accent)]) {
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = width
          ..color = color,
      );
    }
    if (t._line != null) return;
    for (final p in at) {
      canvas.drawCircle(p, 7, Paint()..color = C.ink);
      canvas.drawCircle(p, 5.5, Paint()..color = C.accent);
    }
  }

  @override
  bool shouldRepaint(_HandlePainter old) => true;
}

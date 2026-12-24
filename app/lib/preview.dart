import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'session.dart';
import 'ui.dart';

/// Asks the platform runner for the texture the engine draws into.
Future<int?> attachTexture() async {
  try {
    return await const MethodChannel('clipcraft/preview')
        .invokeMethod<int>('attach');
  } on MissingPluginException {
    return null;
  }
}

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
                  onTapUp: (d) => s.selected = _hit(d.localPosition, size),
                  onScaleStart: (d) => _start(d, size),
                  onScaleUpdate: (d) => _update(d, size),
                  onScaleEnd: (_) => setState(() {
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

class _HandlePainter extends CustomPainter {
  _HandlePainter(this.t)
    : super(repaint: Listenable.merge([t.s, t.s.bounds, t.s.playing]));
  final _PreviewState t;
  @override
  void paint(Canvas canvas, Size size) {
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

  @override
  bool shouldRepaint(_HandlePainter old) => true;
}

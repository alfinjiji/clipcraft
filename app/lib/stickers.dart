import 'dart:io';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:path/path.dart' as p;

import 'platform.dart';
import 'ui.dart';

/// ClipCraft's own stickers. They are drawn here, so nothing is loaded and nothing has to be
/// credited.

/// What is drawn, in the room it needs.
class Drawing {
  const Drawing(this.size, this.paint, {this.edge = true});
  final Size size;
  final void Function(Canvas) paint;

  /// Whether a white border as of cut paper goes round it.
  final bool edge;
}

/// How the words of a sticker look.
enum Lettering { comic, script, block, neon, burst, speech, tape, plain }

const letteringNames = {
  Lettering.comic: 'Comic',
  Lettering.script: 'Handwritten',
  Lettering.block: 'Block',
  Lettering.neon: 'Neon',
  Lettering.burst: 'Burst',
  Lettering.speech: 'Speech bubble',
  Lettering.tape: 'Paper tape',
  Lettering.plain: 'Plain',
};

/// The longest text of a sticker.
const mostLetters = 80;

Color _on(Color c) =>
    c.computeLuminance() > 0.4 ? const Color(0xFF17181C) : C.text;

TextPainter _text(
  String text,
  String font,
  double size, {
  Color? color,
  Paint? paint,
  double height = 1.05,
  double space = 0,
  FontWeight weight = FontWeight.w700,
  List<Shadow>? shadows,
}) => TextPainter(
  text: TextSpan(
    text: text,
    style: TextStyle(
      fontFamily: font,
      fontFamilyFallback: const ['Noto Color Emoji'],
      fontSize: size,
      color: color,
      foreground: paint,
      height: height,
      letterSpacing: space,
      fontWeight: weight,
      shadows: shadows,
    ),
  ),
  textAlign: TextAlign.center,
  textDirection: TextDirection.ltr,
)..layout(maxWidth: 760);

void _tilted(Canvas c, Size s, double by, void Function() then) {
  c.save();
  c.translate(s.width / 2, s.height / 2);
  c.rotate(by);
  c.translate(-s.width / 2, -s.height / 2);
  then();
  c.restore();
}

/// Words as a sticker.
Drawing lettered(String text, Lettering how, Color color) {
  final words = text.trim().isEmpty
      ? '…'
      : text.trim().characters.take(mostLetters).toString();
  switch (how) {
    case Lettering.comic:
      const ink = Color(0xFF17181C);
      final outline = Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 26
        ..strokeJoin = StrokeJoin.round
        ..color = ink;
      final back = _text(
        words.toUpperCase(),
        'Bangers',
        150,
        paint: outline,
        space: 5,
        weight: FontWeight.w400,
      );
      final front = _text(
        words.toUpperCase(),
        'Bangers',
        150,
        color: color.computeLuminance() < 0.05 ? C.text : color,
        space: 5,
        weight: FontWeight.w400,
      );
      final size = Size(back.width + 90, back.height + 90);
      return Drawing(size, (c) {
        _tilted(c, size, -0.06, () {
          back.paint(c, const Offset(51, 55));
          back.paint(c, const Offset(45, 45));
          front.paint(c, const Offset(45, 45));
        });
      });
    case Lettering.script:
      final t = _text(words, 'Caveat', 150, color: _on(color), height: 0.95);
      final size = Size(t.width + 130, t.height + 70);
      return Drawing(size, (c) {
        c.drawRRect(
          RRect.fromRectAndRadius(
            Offset.zero & size,
            Radius.circular(min(size.height / 2, 110)),
          ),
          Paint()..color = color,
        );
        t.paint(c, const Offset(65, 32));
      });
    case Lettering.block:
      final t = _text(
        words.toUpperCase(),
        'Space Grotesk',
        110,
        color: _on(color),
        space: -2,
      );
      final size = Size(t.width + 110, t.height + 110);
      return Drawing(size, (c) {
        _tilted(c, size, -0.05, () {
          final box = Rect.fromLTWH(20, 25, t.width + 70, t.height + 50);
          c.drawRect(
            box.shift(const Offset(12, 12)),
            Paint()..color = const Color(0xFF17181C),
          );
          c.drawRect(box, Paint()..color = color);
          t.paint(c, const Offset(55, 50));
        });
      });
    case Lettering.neon:
      final t = _text(
        words,
        'Caveat',
        160,
        color: Color.lerp(color, const Color(0xFFFFFFFF), 0.75),
        shadows: [
          Shadow(color: color, blurRadius: 12),
          Shadow(color: color, blurRadius: 30),
          Shadow(color: color, blurRadius: 60),
        ],
      );
      final size = Size(t.width + 140, t.height + 120);
      return Drawing(
        size,
        (c) => t.paint(c, const Offset(70, 60)),
        edge: false,
      );
    case Lettering.burst:
      final t = _text(
        words.toUpperCase(),
        'Bangers',
        130,
        color: _on(color),
        space: 4,
        weight: FontWeight.w400,
      );
      final size = Size(t.width * 1.35 + 150, t.height * 1.7 + 150);
      return Drawing(size, (c) {
        final path = Path(), m = size.center(Offset.zero);
        const points = 18;
        for (var i = 0; i < points * 2; i++) {
          final r = i.isEven ? 0.5 : 0.41, a = i * pi / points - pi / 2;
          final at = m + Offset(cos(a) * size.width, sin(a) * size.height) * r;
          i == 0 ? path.moveTo(at.dx, at.dy) : path.lineTo(at.dx, at.dy);
        }
        c.drawPath(path..close(), Paint()..color = color);
        _tilted(
          c,
          size,
          -0.08,
          () => t.paint(c, m - Offset(t.width / 2, t.height / 2)),
        );
      });
    case Lettering.speech:
      final t = _text(words, 'Space Grotesk', 96, color: _on(color));
      final box = Rect.fromLTWH(0, 0, t.width + 120, t.height + 80);
      final size = Size(box.width, box.height + 60);
      return Drawing(size, (c) {
        final path = Path()
          ..addRRect(RRect.fromRectAndRadius(box, const Radius.circular(60)))
          ..moveTo(75, box.bottom - 30)
          ..lineTo(60, box.bottom + 58)
          ..lineTo(165, box.bottom - 2)
          ..close();
        c.drawPath(path, Paint()..color = color);
        t.paint(c, const Offset(60, 38));
      });
    case Lettering.tape:
      final t = _text(
        words,
        'Caveat',
        120,
        color: const Color(0xFF2A2620),
        height: 1,
      );
      final size = Size(t.width + 150, t.height + 100);
      return Drawing(size, (c) {
        _tilted(c, size, -0.04, () {
          final box = Rect.fromLTWH(15, 25, size.width - 30, t.height + 50);
          final path = Path()..moveTo(box.left, box.top);
          path.lineTo(box.right, box.top);
          // Torn at both ends.
          const teeth = 7;
          for (var i = 1; i <= teeth; i++) {
            path.lineTo(
              box.right - (i.isOdd ? 12 : 0),
              box.top + box.height * i / teeth,
            );
          }
          path.lineTo(box.left, box.bottom);
          for (var i = teeth - 1; i > 0; i--) {
            path.lineTo(
              box.left + (i.isOdd ? 12 : 0),
              box.top + box.height * i / teeth,
            );
          }
          c.drawPath(
            path..close(),
            Paint()..color = Color.lerp(color, const Color(0xFFFFF6DC), 0.55)!,
          );
          t.paint(c, Offset(75, box.top + 25));
        });
      }, edge: false);
    case Lettering.plain:
      final t = _text(words, 'Space Grotesk', 130, color: color);
      final size = Size(t.width + 20, t.height + 20);
      return Drawing(size, (c) => t.paint(c, const Offset(10, 10)));
  }
}

/// Kinds of tags, each with its icon and what stands in it at first.
enum Tag { place, time, day, mention, hash }

const tagNames = {
  Tag.place: 'Place',
  Tag.time: 'Time',
  Tag.day: 'Date',
  Tag.mention: 'Mention',
  Tag.hash: 'Hashtag',
};
const _tagIcons = {
  Tag.place: 'place',
  Tag.time: 'clock',
  Tag.day: 'day',
  Tag.mention: 'mention',
  Tag.hash: 'hash',
};

/// How many looks a tag has.
const tagLooks = 5;

/// A place, time, date, name or topic on a small plate.
Drawing tagged(String text, Tag kind, int look) {
  var words = text.trim().characters.take(40).toString();
  // The icon says so already.
  while (words.startsWith(kind == Tag.mention ? '@' : '#') &&
      (kind == Tag.mention || kind == Tag.hash)) {
    words = words.substring(1);
  }
  if (words.isEmpty) words = '…';
  const dark = Color(0xFF17181C), white = Color(0xFFFFFFFF);
  final (Color ink, Color mark, Paint plate) = switch (look % tagLooks) {
    0 => (dark, const Color(0xFFB0507E), Paint()..color = white),
    1 => (C.text, C.accent, Paint()..color = const Color(0xF0191C23)),
    2 => (dark, dark, Paint()..color = C.accent),
    3 => (
      white,
      white,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset.zero,
          const Offset(700, 160),
          const [Color(0xFF3E7C8C), Color(0xFF8E68B4)],
        ),
    ),
    _ => (
      white,
      white,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 7
        ..color = white,
    ),
  };
  final t = _text(words, 'Space Grotesk', 84, color: ink, height: 1.15);
  final size = Size(t.width + 210, t.height + 66);
  return Drawing(size, (c) {
    c.drawRRect(
      RRect.fromRectAndRadius(
        (Offset.zero & size).deflate(4),
        const Radius.circular(36),
      ),
      plate,
    );
    drawIcon(c, _tagIcons[kind]!, Offset(38, size.height / 2 - 42), 84, mark);
    t.paint(c, const Offset(150, 33));
  }, edge: false);
}

/// A line drawn by hand: its colour, its width, and where it goes.
typedef Stroke = ({Color color, double width, List<Offset> at});

void drawStroke(Canvas c, Stroke s) {
  final paint = Paint()
    ..color = s.color
    ..strokeWidth = s.width
    ..style = PaintingStyle.stroke
    ..strokeCap = StrokeCap.round
    ..strokeJoin = StrokeJoin.round;
  if (s.at.length == 1) {
    c.drawCircle(s.at.first, s.width / 2, Paint()..color = s.color);
    return;
  }
  // Through the middles of the lines between the points, which rounds the corners off.
  final path = Path()..moveTo(s.at.first.dx, s.at.first.dy);
  for (var i = 1; i < s.at.length - 1; i++) {
    final a = s.at[i], m = (a + s.at[i + 1]) / 2;
    path.quadraticBezierTo(a.dx, a.dy, m.dx, m.dy);
  }
  path.lineTo(s.at.last.dx, s.at.last.dy);
  c.drawPath(path, paint);
}

/// What was drawn by hand, without the empty room round it. Null if there is nothing.
Drawing? drawn(List<Stroke> strokes, {bool edge = true}) {
  Rect? all;
  for (final s in strokes) {
    for (final o in s.at) {
      final r = Rect.fromCircle(center: o, radius: s.width / 2 + 2);
      all = all?.expandToInclude(r) ?? r;
    }
  }
  if (all == null) return null;
  final from = all, k = 800 / max(from.width, from.height);
  return Drawing(from.size * k, (c) {
    c.scale(k);
    c.translate(-from.left, -from.top);
    for (final s in strokes) {
      drawStroke(c, s);
    }
  }, edge: edge);
}

/// A picture, or what of it is inside [outline] (in shares of its sides).
Drawing? cutPicture(ui.Image from, {List<Offset>? outline, bool edge = true}) {
  final full = Size(from.width.toDouble(), from.height.toDouble());
  var box = Offset.zero & full;
  Path? path;
  if (outline != null) {
    if (outline.length < 3) return null;
    path = Path()
      ..addPolygon([
        for (final o in outline) Offset(o.dx * full.width, o.dy * full.height),
      ], true);
    box = box.intersect(path.getBounds());
    if (box.width < 8 || box.height < 8) return null;
  }
  return Drawing(box.size, (c) {
    c.translate(-box.left, -box.top);
    if (path != null) c.clipPath(path);
    c.drawImage(from, Offset.zero, Paint()..filterQuality = FilterQuality.high);
  }, edge: edge);
}

/// Draws it with its white border, its longer side [side] pixels.
Future<ui.Image> render(Drawing d, {int side = 720}) async {
  const share = 0.022;
  final longest = max(d.size.width, d.size.height);
  // The border goes round it, so it takes room on both sides.
  final wide = d.edge ? longest * share : 0.0;
  final k = side / (longest + 2 * wide);
  final width = max(1, ((d.size.width + 2 * wide) * k).ceil());
  final height = max(1, ((d.size.height + 2 * wide) * k).ceil());
  Future<ui.Image> shot(void Function(Canvas) paint) async {
    final to = ui.PictureRecorder();
    paint(Canvas(to));
    final picture = to.endRecording();
    try {
      return await picture.toImage(width, height);
    } finally {
      picture.dispose();
    }
  }

  final plain = await shot((c) {
    c.scale(k);
    c.translate(wide, wide);
    d.paint(c);
  });
  if (!d.edge) return plain;
  final bordered = await shot((c) {
    // The shape in white, moved round in a circle: a border as wide everywhere.
    final white = Paint()
      ..filterQuality = FilterQuality.low
      ..colorFilter = const ColorFilter.mode(
        Color(0xFFFFFFFF),
        BlendMode.srcIn,
      );
    for (final r in const [1.0, 0.5]) {
      for (var i = 0; i < 40; i++) {
        final a = i * pi / 20;
        c.drawImage(plain, Offset(cos(a), sin(a)) * wide * k * r, white);
      }
    }
    c.drawImage(plain, Offset.zero, Paint());
  });
  plain.dispose();
  return bordered;
}

Future<Uint8List> _png(Drawing d) async {
  final image = await render(d);
  try {
    final all = await image.toByteData(format: ui.ImageByteFormat.png);
    return all!.buffer.asUint8List();
  } finally {
    image.dispose();
  }
}

// ---- The packs ----

/// One of the app's own stickers.
class Ready {
  const Ready(this.name, this.pack, this.draw);
  final String name, pack;
  final Drawing Function() draw;
}

const _red = Color(0xFFE5533D), _pink = Color(0xFFE77BA4);
const _yellow = Color(0xFFF7C948), _lime = C.accent;
const _blue = Color(0xFF4AA3DF), _teal = Color(0xFF2FA58E);
const _violet = Color(0xFF8E68B4), _white = Color(0xFFFFFFFF);
const _orange = Color(0xFFF08A3C), _dark = Color(0xFF17181C);

/// The names of the packs, in their order.
const packs = [
  'Doodles',
  'Festive',
  'Reactions',
  'Greetings',
  'Moments',
  'For viewers',
];

const _words = <String, List<(String, Lettering, Color)>>{
  'Reactions': [
    ('Wow!', Lettering.burst, _yellow),
    ('LOL', Lettering.comic, _lime),
    ('OMG', Lettering.comic, _pink),
    ('Yes!', Lettering.block, _lime),
    ('Nope', Lettering.block, _red),
    ('Love it', Lettering.script, _pink),
    ('So good', Lettering.neon, _orange),
    ('Haha', Lettering.speech, _white),
    ('Oops', Lettering.speech, _yellow),
    ('Boom!', Lettering.burst, _red),
    ('No way', Lettering.comic, _blue),
    ('Same', Lettering.tape, _blue),
    ('Mood', Lettering.neon, _violet),
    ('What?!', Lettering.speech, _blue),
    ('Epic', Lettering.comic, _orange),
    ('Cute', Lettering.script, _violet),
  ],
  'Greetings': [
    ('Hello', Lettering.speech, _lime),
    ('Namaste', Lettering.script, _orange),
    ('Good morning', Lettering.script, _yellow),
    ('Good night', Lettering.neon, _blue),
    ('Thank you', Lettering.script, _teal),
    ('Happy birthday', Lettering.comic, _pink),
    ('Congrats!', Lettering.burst, _lime),
    ('Welcome', Lettering.block, _yellow),
    ('Miss you', Lettering.neon, _pink),
    ('Best wishes', Lettering.tape, _pink),
    ('Happy Diwali', Lettering.neon, _yellow),
    ('Happy Onam', Lettering.script, _yellow),
    ('Eid Mubarak', Lettering.neon, _teal),
    ('Merry Christmas', Lettering.script, _red),
    ('Happy New Year', Lettering.comic, _yellow),
  ],
  'Moments': [
    ('On the road', Lettering.block, _yellow),
    ('Holiday mode', Lettering.neon, _teal),
    ('Beach day', Lettering.script, _blue),
    ('Weekend', Lettering.comic, _orange),
    ('Best day ever', Lettering.tape, _yellow),
    ('Yummy', Lettering.burst, _orange),
    ('Chai time', Lettering.script, _orange),
    ('Coffee first', Lettering.tape, _orange),
    ('Family', Lettering.script, _pink),
    ('Besties', Lettering.neon, _pink),
    ('Gym time', Lettering.block, _red),
    ('Game on', Lettering.comic, _lime),
    ('Home', Lettering.tape, _teal),
    ('Party!', Lettering.burst, _violet),
  ],
  'For viewers': [
    ('New video', Lettering.block, _red),
    ('Wait for it', Lettering.speech, _yellow),
    ('Watch this', Lettering.comic, _lime),
    ('Part 1', Lettering.block, _lime),
    ('Part 2', Lettering.block, _blue),
    ('Before', Lettering.tape, _blue),
    ('After', Lettering.tape, _teal),
    ('Step 1', Lettering.script, _teal),
    ('Step 2', Lettering.script, _blue),
    ('Step 3', Lettering.script, _violet),
    ('Follow for more', Lettering.script, _violet),
    ('Link below', Lettering.speech, _white),
    ('Pro tip', Lettering.burst, _blue),
    ('Sale', Lettering.burst, _red),
  ],
};

final List<Ready> ready = [
  for (final e in _doodles.entries)
    Ready(e.key, 'Doodles', () => Drawing(const Size(400, 400), e.value)),
  for (final e in _festive.entries)
    Ready(e.key, 'Festive', () => Drawing(const Size(400, 400), e.value)),
  for (final e in _words.entries)
    for (final (text, how, color) in e.value)
      Ready(text, e.key, () => lettered(text, how, color)),
];

Paint _fill(Color c) => Paint()..color = c;
Paint _pen([double width = 14, Color c = _dark]) => Paint()
  ..color = c
  ..style = PaintingStyle.stroke
  ..strokeWidth = width
  ..strokeCap = StrokeCap.round
  ..strokeJoin = StrokeJoin.round;

/// Filled and outlined, as all doodles are.
void _shape(Canvas c, Path at, Color color) {
  c.drawPath(at, _fill(color));
  c.drawPath(at, _pen());
}

Path _around(double x, double y, double r) =>
    Path()..addOval(Rect.fromCircle(center: Offset(x, y), radius: r));
Path _box(double l, double t, double w, double h, [double r = 24]) => Path()
  ..addRRect(
    RRect.fromRectAndRadius(Rect.fromLTWH(l, t, w, h), Radius.circular(r)),
  );

Path _star(double x, double y, double r, int points, double inner) {
  final path = Path();
  for (var i = 0; i < points * 2; i++) {
    final a = i * pi / points - pi / 2, d = i.isEven ? r : r * inner;
    final at = Offset(x + cos(a) * d, y + sin(a) * d);
    i == 0 ? path.moveTo(at.dx, at.dy) : path.lineTo(at.dx, at.dy);
  }
  return path..close();
}

/// Two eyes and a smile.
void _face(Canvas c, double x, double y, [double k = 1]) {
  c.drawCircle(Offset(x - 40 * k, y), 11 * k, _fill(_dark));
  c.drawCircle(Offset(x + 40 * k, y), 11 * k, _fill(_dark));
  c.drawArc(
    Rect.fromCenter(
      center: Offset(x, y + 12 * k),
      width: 56 * k,
      height: 48 * k,
    ),
    0.25,
    pi - 0.5,
    false,
    _pen(10 * k),
  );
}

final _doodles = <String, void Function(Canvas)>{
  'Heart': (c) {
    _shape(
      c,
      Path()
        ..moveTo(200, 350)
        ..cubicTo(60, 250, 25, 190, 40, 125)
        ..cubicTo(60, 45, 160, 40, 200, 115)
        ..cubicTo(240, 40, 340, 45, 360, 125)
        ..cubicTo(375, 190, 340, 250, 200, 350)
        ..close(),
      _red,
    );
    c.drawArc(
      const Rect.fromLTWH(75, 85, 90, 90),
      pi,
      pi / 2.4,
      false,
      _pen(16, _white),
    );
  },
  'Star': (c) {
    _shape(c, _star(200, 215, 180, 5, 0.5), _yellow);
    _face(c, 200, 205);
  },
  'Sun': (c) {
    for (var i = 0; i < 12; i++) {
      final a = i * pi / 6, at = Offset(cos(a), sin(a));
      c.drawLine(
        const Offset(200, 200) + at * 140,
        const Offset(200, 200) + at * 180,
        _pen(22, _orange),
      );
    }
    _shape(c, _around(200, 200, 110), _yellow);
    _face(c, 200, 190);
  },
  'Cloud': (c) {
    _shape(
      c,
      Path()
        ..moveTo(100, 290)
        ..arcToPoint(const Offset(95, 185), radius: const Radius.circular(54))
        ..arcToPoint(const Offset(195, 120), radius: const Radius.circular(75))
        ..arcToPoint(const Offset(305, 180), radius: const Radius.circular(68))
        ..arcToPoint(const Offset(305, 290), radius: const Radius.circular(55))
        ..close(),
      const Color(0xFFCFE6F5),
    );
    _face(c, 200, 215);
  },
  'Flower': (c) {
    for (var i = 0; i < 6; i++) {
      final a = i * pi / 3;
      _shape(c, _around(200 + cos(a) * 95, 200 + sin(a) * 95, 66), _pink);
    }
    c.drawCircle(const Offset(200, 200), 90, _fill(_pink));
    _shape(c, _around(200, 200, 62), _yellow);
    _face(c, 200, 192, 0.7);
  },
  'Lightning': (c) => _shape(
    c,
    Path()..addPolygon(const [
      Offset(235, 30), Offset(85, 225), Offset(185, 225), //
      Offset(150, 370), Offset(315, 160), Offset(210, 160),
    ], true),
    _yellow,
  ),
  'Sparkles': (c) {
    _shape(c, _star(165, 220, 145, 4, 0.34), _lime);
    _shape(c, _star(315, 95, 70, 4, 0.34), _white);
    _shape(c, _star(320, 310, 52, 4, 0.34), _pink);
  },
  'Crown': (c) {
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(65, 310), Offset(40, 125), Offset(130, 210), //
        Offset(200, 75), Offset(270, 210), Offset(360, 125), Offset(335, 310),
      ], true),
      _yellow,
    );
    for (final (x, y, col) in const [
      (40.0, 115.0, _red),
      (200.0, 68.0, _blue),
      (360.0, 115.0, _red),
    ]) {
      _shape(c, _around(x.clamp(30, 370).toDouble(), y, 22), col);
    }
    c.drawLine(const Offset(85, 270), const Offset(315, 270), _pen(12));
  },
  'Coffee': (c) {
    c.drawArc(
      const Rect.fromLTWH(245, 180, 110, 110),
      -pi / 2,
      pi,
      false,
      _pen(26),
    );
    _shape(
      c,
      Path()
        ..moveTo(70, 160)
        ..lineTo(300, 160)
        ..lineTo(280, 320)
        ..quadraticBezierTo(275, 350, 240, 350)
        ..lineTo(130, 350)
        ..quadraticBezierTo(95, 350, 90, 320)
        ..close(),
      _teal,
    );
    _face(c, 185, 235);
    for (final x in const [135.0, 185.0, 235.0]) {
      c.drawPath(
        Path()
          ..moveTo(x, 125)
          ..cubicTo(x - 25, 95, x + 25, 80, x, 45),
        _pen(12),
      );
    }
  },
  'Balloon': (c) {
    c.drawPath(
      Path()
        ..moveTo(200, 275)
        ..cubicTo(170, 310, 235, 330, 200, 375),
      _pen(10),
    );
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(200, 250),
        Offset(175, 290),
        Offset(225, 290),
      ], true),
      _red,
    );
    _shape(c, Path()..addOval(const Rect.fromLTWH(85, 20, 230, 245)), _red);
    c.drawArc(
      const Rect.fromLTWH(120, 55, 110, 110),
      pi,
      pi / 2.4,
      false,
      _pen(15, _white),
    );
  },
  'Present': (c) {
    _shape(c, _box(75, 175, 250, 180, 14), _violet);
    _shape(c, _box(50, 125, 300, 65, 14), _pink);
    c.drawRect(const Rect.fromLTWH(180, 132, 40, 216), _fill(_yellow));
    c.drawLine(const Offset(176, 132), const Offset(176, 350), _pen(10));
    c.drawLine(const Offset(224, 132), const Offset(224, 350), _pen(10));
    for (final k in const [-1.0, 1.0]) {
      _shape(
        c,
        Path()
          ..moveTo(200, 122)
          ..cubicTo(200 + 20 * k, 40, 200 + 130 * k, 30, 200 + 105 * k, 95)
          ..quadraticBezierTo(200 + 90 * k, 122, 200, 122)
          ..close(),
        _yellow,
      );
    }
  },
  'Camera': (c) {
    _shape(c, _box(140, 75, 120, 60, 18), _violet);
    _shape(c, _box(40, 115, 320, 220, 40), _violet);
    _shape(c, _around(200, 225, 78), _white);
    _shape(c, _around(200, 225, 45), _blue);
    c.drawCircle(const Offset(185, 210), 13, _fill(_white));
    c.drawCircle(const Offset(310, 160), 14, _fill(_yellow));
  },
  'Plane': (c) {
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(35, 190),
        Offset(365, 45),
        Offset(265, 340),
        Offset(185, 250),
      ], true),
      _white,
    );
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(365, 45),
        Offset(140, 235),
        Offset(150, 345),
        Offset(190, 260),
      ], true),
      _blue,
    );
  },
  'Paw': (c) {
    for (final (x, y, r) in const [
      (85.0, 175.0, 40.0),
      (155.0, 95.0, 45.0),
      (250.0, 95.0, 45.0),
      (320.0, 175.0, 40.0),
    ]) {
      _shape(c, _around(x, y, r), _orange);
    }
    _shape(
      c,
      Path()
        ..moveTo(200, 180)
        ..cubicTo(270, 180, 325, 270, 300, 325)
        ..cubicTo(275, 370, 235, 335, 200, 335)
        ..cubicTo(165, 335, 125, 370, 100, 325)
        ..cubicTo(75, 270, 130, 180, 200, 180)
        ..close(),
      _orange,
    );
  },
  'Music': (c) {
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(140, 90), Offset(330, 50), Offset(330, 110), //
        Offset(180, 142), Offset(180, 290), Offset(140, 290),
      ], true),
      _blue,
    );
    _shape(c, _box(290, 100, 40, 165, 4), _blue);
    _shape(c, Path()..addOval(const Rect.fromLTWH(60, 255, 125, 90)), _blue);
    _shape(c, Path()..addOval(const Rect.fromLTWH(210, 225, 125, 90)), _blue);
  },
  'Arrow': (c) {
    final line = Path()
      ..moveTo(60, 95)
      ..cubicTo(80, 270, 190, 300, 315, 265);
    c.drawPath(line, _pen(56));
    c.drawPath(
      Path()
        ..moveTo(250, 185)
        ..lineTo(330, 260)
        ..lineTo(265, 340),
      _pen(56),
    );
    c.drawPath(line, _pen(30, _red));
    c.drawPath(
      Path()
        ..moveTo(250, 185)
        ..lineTo(330, 260)
        ..lineTo(265, 340),
      _pen(30, _red),
    );
  },
  'Smile': (c) {
    _shape(c, _around(200, 200, 165), _yellow);
    c.drawCircle(const Offset(145, 165), 20, _fill(_dark));
    c.drawCircle(const Offset(255, 165), 20, _fill(_dark));
    _shape(
      c,
      Path()
        ..moveTo(115, 220)
        ..quadraticBezierTo(200, 245, 285, 220)
        ..quadraticBezierTo(275, 320, 200, 320)
        ..quadraticBezierTo(125, 320, 115, 220)
        ..close(),
      _red,
    );
  },
  'Cool': (c) {
    _shape(c, _around(200, 200, 165), _lime);
    c.drawPath(_box(85, 130, 105, 75, 26), _fill(_dark));
    c.drawPath(_box(210, 130, 105, 75, 26), _fill(_dark));
    c.drawLine(const Offset(50, 145), const Offset(350, 145), _pen(18));
    c.drawLine(const Offset(110, 150), const Offset(130, 180), _pen(9, _white));
    c.drawLine(const Offset(235, 150), const Offset(255, 180), _pen(9, _white));
    c.drawArc(
      const Rect.fromLTWH(145, 210, 120, 80),
      0.3,
      2.1,
      false,
      _pen(14),
    );
  },
};

const _green = Color(0xFF3F9A5B), _gold = Color(0xFFE2B33C);

final _festive = <String, void Function(Canvas)>{
  'Tree': (c) {
    _shape(c, _box(172, 318, 56, 62, 8), const Color(0xFF8A5A3B));
    for (final (y, w) in const [
      (330.0, 150.0),
      (250.0, 120.0),
      (170.0, 88.0),
    ]) {
      _shape(
        c,
        Path()
          ..moveTo(200, y - 130)
          ..lineTo(200 + w, y)
          ..quadraticBezierTo(200, y + 26, 200 - w, y)
          ..close(),
        _green,
      );
    }
    for (final (x, y, col) in const [
      (185.0, 130.0, _red), (232.0, 178.0, _yellow), (155.0, 205.0, _blue), //
      (205.0, 250.0, _red), (275.0, 290.0, _pink), (130.0, 292.0, _yellow),
      (200.0, 312.0, _blue),
    ]) {
      c.drawCircle(Offset(x, y), 14, _fill(col));
    }
    _shape(c, _star(200, 48, 40, 5, 0.5), _yellow);
  },
  'Bell': (c) {
    _shape(c, _around(200, 330, 28), _gold);
    _shape(
      c,
      Path()
        ..moveTo(200, 95)
        ..cubicTo(300, 95, 290, 230, 330, 300)
        ..quadraticBezierTo(200, 335, 70, 300)
        ..cubicTo(110, 230, 100, 95, 200, 95)
        ..close(),
      _gold,
    );
    for (final k in const [-1.0, 1.0]) {
      _shape(
        c,
        Path()
          ..moveTo(200, 95)
          ..lineTo(200 + 105 * k, 40)
          ..quadraticBezierTo(200 + 130 * k, 95, 200 + 105 * k, 150)
          ..close(),
        _red,
      );
    }
    _shape(c, _around(200, 95, 26), _red);
    c.drawArc(
      const Rect.fromLTWH(125, 160, 90, 150),
      pi,
      1,
      false,
      _pen(13, _white),
    );
  },
  'Santa hat': (c) {
    _shape(
      c,
      Path()
        ..moveTo(70, 270)
        ..cubicTo(90, 120, 190, 40, 270, 75)
        ..quadraticBezierTo(330, 105, 345, 205)
        ..lineTo(290, 170)
        ..quadraticBezierTo(320, 215, 320, 270)
        ..close(),
      _red,
    );
    _shape(c, _around(345, 225, 34), _white);
    _shape(c, _box(45, 255, 300, 72, 36), _white);
  },
  'Snowman': (c) {
    _shape(c, _around(200, 285, 92), _white);
    _shape(c, _around(200, 150, 70), _white);
    _shape(c, _box(145, 20, 110, 75, 8), _dark);
    c.drawRect(const Rect.fromLTWH(148, 66, 104, 16), _fill(_red));
    _shape(c, _box(115, 84, 170, 18, 9), _dark);
    _shape(c, _box(130, 200, 140, 32, 16), _red);
    _shape(c, _box(222, 212, 32, 70, 10), _red);
    c.drawCircle(const Offset(176, 142), 9, _fill(_dark));
    c.drawCircle(const Offset(224, 142), 9, _fill(_dark));
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(195, 152),
        Offset(262, 168),
        Offset(195, 174),
      ], true),
      _orange,
    );
    c.drawCircle(const Offset(200, 275), 9, _fill(_dark));
    c.drawCircle(const Offset(200, 318), 9, _fill(_dark));
    for (final k in const [-1.0, 1.0]) {
      c.drawLine(
        Offset(200 + 85 * k, 255),
        Offset(200 + 165 * k, 195),
        _pen(12),
      );
      c.drawLine(
        Offset(200 + 140 * k, 213),
        Offset(200 + 140 * k, 180),
        _pen(9),
      );
    }
  },
  'Candy cane': (c) {
    final cane = Path()
      ..moveTo(160, 360)
      ..lineTo(160, 145)
      ..cubicTo(160, 25, 310, 25, 310, 140)
      ..lineTo(310, 165);
    c.drawPath(cane, _pen(70));
    c.drawPath(cane, _pen(44, _white));
    for (final m in cane.computeMetrics()) {
      for (var d = 10.0; d < m.length; d += 62) {
        c.drawPath(
          m.extractPath(d, d + 28),
          _pen(44, _red)..strokeCap = StrokeCap.butt,
        );
      }
    }
  },
  'Snowflake': (c) {
    for (final (w, col) in [(38.0, _dark), (18.0, const Color(0xFFBFE3F5))]) {
      for (var i = 0; i < 6; i++) {
        final a = i * pi / 3 - pi / 2, m = const Offset(200, 200);
        Offset at(double r, double by) =>
            m + Offset(cos(a + by), sin(a + by)) * r;
        c.drawLine(m, at(165, 0), _pen(w, col));
        c.drawLine(at(95, 0), at(145, 0.36), _pen(w, col));
        c.drawLine(at(95, 0), at(145, -0.36), _pen(w, col));
      }
    }
  },
  'Fairy lights': (c) {
    c.drawPath(_box(32, 32, 336, 336, 40), _pen(9, _green));
    const lamps = [_red, _yellow, _blue, _pink, _lime];
    for (final m in _box(32, 32, 336, 336, 40).computeMetrics()) {
      const n = 20;
      for (var i = 0; i < n; i++) {
        final at = m.getTangentForOffset(m.length * i / n)!.position;
        c.drawCircle(at, 15, _fill(_dark));
        c.drawCircle(at, 11, _fill(lamps[i % lamps.length]));
      }
    }
  },
  'Oil lamp': (c) {
    _shape(
      c,
      Path()
        ..moveTo(200, 45)
        ..cubicTo(265, 130, 250, 205, 200, 210)
        ..cubicTo(150, 205, 135, 130, 200, 45)
        ..close(),
      _orange,
    );
    c.drawOval(const Rect.fromLTWH(180, 125, 40, 72), _fill(_yellow));
    _shape(
      c,
      Path()
        ..moveTo(40, 215)
        ..quadraticBezierTo(200, 265, 360, 215)
        ..cubicTo(340, 330, 270, 350, 200, 350)
        ..cubicTo(130, 350, 60, 330, 40, 215)
        ..close(),
      const Color(0xFFC0623A),
    );
    for (final x in const [115.0, 170.0, 230.0, 285.0]) {
      c.drawCircle(
        Offset(x, x == 115 || x == 285 ? 280 : 295),
        11,
        _fill(_yellow),
      );
    }
  },
  'Lantern': (c) {
    c.drawArc(const Rect.fromLTWH(165, 15, 70, 70), pi, pi, false, _pen(12));
    _shape(
      c,
      Path()
        ..moveTo(200, 45)
        ..lineTo(285, 125)
        ..lineTo(115, 125)
        ..close(),
      _violet,
    );
    _shape(
      c,
      Path()..addPolygon(const [
        Offset(115, 125), Offset(285, 125), Offset(310, 215), //
        Offset(270, 320), Offset(130, 320), Offset(90, 215),
      ], true),
      _yellow,
    );
    c.drawLine(const Offset(165, 128), const Offset(165, 317), _pen(10));
    c.drawLine(const Offset(235, 128), const Offset(235, 317), _pen(10));
    c.drawCircle(const Offset(200, 225), 22, _fill(_orange));
    _shape(c, _box(115, 318, 170, 48, 12), _violet);
  },
};

/// Other words the stickers are found by.
const _tags = <String, String>{
  'christmas xmas winter santa': 'Tree,Bell,Santa hat,Snowman,Candy cane,Snowflake,Fairy lights,Present,Merry Christmas',
  'diwali deepavali lights pooja': 'Oil lamp,Lantern,Fairy lights,Happy Diwali',
  'eid ramadan': 'Lantern,Eid Mubarak,Star',
  'onam kerala': 'Happy Onam,Flower,Oil lamp',
  'birthday party celebration':
      'Balloon,Present,Happy birthday,Party!,Congrats!,Crown,Best wishes',
  'new year celebration': 'Happy New Year,Sparkles,Congrats!',
  'love valentine romantic': 'Heart,Love it,Miss you,Flower,Cute',
  'food drink cafe': 'Coffee,Coffee first,Chai time,Yummy,Candy cane',
  'travel trip vacation':
      'Plane,On the road,Holiday mode,Beach day,Camera,Sun,Weekend',
  'weather sky': 'Sun,Cloud,Lightning,Snowflake',
  'funny laugh': 'LOL,Haha,OMG,Oops,Smile,Cool',
  'animal dog cat pet': 'Paw',
  'frame border': 'Fairy lights',
  'music song dance': 'Music,Party!',
  'photo picture': 'Camera',
  'point pointer': 'Arrow',
  'friends family': 'Besties,Family,Best day ever',
  'subscribe follow like': 'Follow for more,Link below,Heart',
  'face emoji': 'Smile,Cool,Star,Sun',
  'sport fitness': 'Gym time,Game on',
};

/// The app's own for what is typed: each word begins one of theirs.
List<Ready> matching(String words) {
  final want = words.toLowerCase().split(RegExp(r'\s+'))
    ..removeWhere((w) => w.isEmpty);
  if (want.isEmpty) return const [];
  return [
    for (final x in ready)
      if ([
                x.name,
                x.pack,
                for (final t in _tags.entries)
                  if (t.value.split(',').contains(x.name)) t.key,
              ]
              .join(' ')
              .toLowerCase()
              .split(RegExp(r'[^\p{L}\p{N}]+', unicode: true))
          case final List<String> own
          when want.every((w) => own.any((o) => o.startsWith(w))))
        x,
  ];
}

/// Small pictures of the packs, made once.
final _small = <Ready, Future<ui.Image>>{};
Future<ui.Image> smallOf(Ready x) => _small[x] ??= render(x.draw(), side: 240);

// ---- Stickers the person made ----

/// Where the app keeps its files.
Future<String> Function() stickerHome = () async => (await folders()).$1;

/// The most that are kept and shown.
const mostOwn = 300;

Future<Directory> _own() async =>
    Directory(p.join(await stickerHome(), 'stickers')).create(recursive: true);

/// What the person made, the newest first.
Future<List<File>> ownStickers() async {
  final all = [
    await for (final f in (await _own()).list())
      if (f is File && f.path.endsWith('.png')) (f, (await f.stat()).modified),
  ]..sort((a, b) => b.$2.compareTo(a.$2));
  return [for (final (f, _) in all.take(mostOwn)) f];
}

/// Keeps it among the person's own.
Future<File> keepSticker(Drawing d) async {
  final to = File(p.join((await _own()).path, '${randomId()}.png'));
  return to.writeAsBytes(await _png(d), flush: true);
}

/// Writes it where the files of projects are, and answers with its path there.
Future<String> stickerFile(String name, {Drawing? drawing, File? file}) async {
  final dir = Directory(p.join(await stickerHome(), 'media', randomId()));
  await dir.create(recursive: true);
  final safe = name.replaceAll(
    RegExp(r'[^\p{L}\p{M}\p{N} ]', unicode: true),
    '',
  );
  final to = p.join(
    dir.path,
    '${safe.trim().isEmpty ? 'Sticker' : safe.trim().characters.take(40)}.png',
  );
  if (file != null) {
    await file.copy(to);
  } else {
    await File(to).writeAsBytes(await _png(drawing!), flush: true);
  }
  return to;
}

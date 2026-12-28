import 'dart:ui';

/// ClipCraft's own icon set: 24 px outlines, drawn from SVG path data.
const icons = <String, String>{
  'media': 'M4 5h16v14H4zM4 15l5-5 4 4 3-3 4 4',
  'audio': 'M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
  'text': 'M5 6V4h14v2M12 4v16M9 20h6',
  'sticker': 'M5 4h14v9l-6 7H5zM13 20v-7h6M9 9v.5M14 9v.5',
  'effect':
      'M12 3v5M12 16v5M3 12h5M16 12h5M6 6l3 3M15 15l3 3M18 6l-3 3M9 15l-3 3',
  'trans': 'M4 5h8v14H4zM12 5l8 0v14h-8M8 12h8M13 9l3 3-3 3',
  'filter': 'M14 9a5 5 0 1 1-10 0 5 5 0 0 1 10 0zM20 9a5 5 0 1 1-10 0 5 5 0 0 1 10 0zM17 15a5 5 0 1 1-10 0 5 5 0 0 1 10 0z',
  'caption': 'M3 5h18v14H3zM7 11h4M7 15h7M14 11h3',
  'undo': 'M8 5L4 9l4 4M4 9h10a5 5 0 0 1 0 10h-3',
  'redo': 'M16 5l4 4-4 4M20 9H10a5 5 0 0 0 0 10h3',
  'split': 'M12 3v18M8 7H4v10h4M16 7h4v10h-4',
  'trash': 'M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13',
  'copy': 'M9 9h11v11H9zM5 15H4V4h11v1',
  'twin': 'M4 4h11v11H4zM9 20h11V9M9.5 7v5M7 9.5h5',
  'over': 'M3 5h18v14H3zM11 11h7v5h-7z',
  'tracks': 'M4 5h10v4H4zM8 11h12v4H8zM4 17h8v3H4z',
  'share': 'M3 10h5v4H3zM16 4h5v4h-5zM16 16h5v4h-5zM8 11l8-4M8 13l8 4',
  'open': 'M12 15V5M8 9l4-4 4 4M4 14v6h16v-6',
  'fliph': 'M12 3v18M9 7L4 17h5zM15 7l5 10h-5z',
  'flipv': 'M3 12h18M7 9L17 4v5zM7 15l10 5v-5z',
  'flag': 'M6 21V4M6 5h11l-3 4 3 4H6',
  'many': 'M4 4h10v10H4zM8 18h12V8M10 9l2 2',
  'paste': 'M8 5H5v15h14V5h-3M9 3h6v4H9zM9 12h6M9 16h4',
  'brush': 'M6 4h12v6H6zM18 6h2v7h-8v3M10 16h4v5h-4z',
  'freeze': 'M12 3v18M4 7.5l16 9M20 7.5l-16 9',
  'reverse': 'M11 6l-7 6 7 6zM20 6l-7 6 7 6z',
  'speed': 'M4 17a8 8 0 1 1 16 0M12 17l4-6',
  'magnet': 'M6 4v8a6 6 0 0 0 12 0V4h-4v8a2 2 0 0 1-4 0V4z',
  'play': 'M7 4l13 8-13 8z',
  'pause': 'M7 5h3v14H7zM14 5h3v14h-3z',
  'prev': 'M6 5v14M19 5l-10 7 10 7z',
  'next': 'M18 5v14M5 5l10 7-10 7z',
  'grid': 'M4 4h16v16H4zM9.3 4v16M14.7 4v16M4 9.3h16M4 14.7h16',
  'pen': 'M4 20l1-5L16 4l4 4L9 19zM13 7l4 4',
  'layer': 'M12 3l9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5',
  'full': 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',
  'eye': 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
  'screen': 'M3 4h18v12H3zM8 20h8M12 16v4',
  'lock': 'M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3',
  'vol': 'M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6',
  'plus': 'M12 5v14M5 12h14',
  'search': 'M17 11a6 6 0 1 1-12 0 6 6 0 0 1 12 0zM16 16l4 4',
  'back': 'M15 5l-7 7 7 7',
  'x': 'M6 6l12 12M18 6L6 18',
  'more': 'M5 12h.01M12 12h.01M19 12h.01',
  'key': 'M12 4l7 8-7 8-7-8z',
  'mic': 'M9 4h6v9H9zM6 11a6 6 0 0 0 12 0M12 17v4',
  'adjust': 'M4 7h9M17 7h3M4 17h3M11 17h9M13 5v4M7 15v4',
  'crop': 'M7 3v14h14M3 7h14v14',
  'anim': 'M4 18c6 0 4-12 10-12M14 6h6M14 12h6M14 18h6',
  'check': 'M5 12l5 5 9-10',
  'folder': 'M3 6h6l2 3h10v10H3z',
  'person': 'M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM4 21c0-5 3.5-7 8-7s8 2 8 7',
  'target': 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0z',
  'gear': 'M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM19 12a7 7 0 1 1-14 0 7 7 0 0 1 14 0zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9l-2.1 2.1M7 17l-2.1 2.1',
  'colour':
      'M12 3c4 5 6 8 6 11a6 6 0 0 1-12 0c0-3 2-6 6-11zM9 14a3 3 0 0 0 3 3',
  'get': 'M12 4v11M8 11l4 4 4-4M4 14v6h16v-6',
  'mask': 'M4 4h16v16H4zM16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0z',
  'bg': 'M4 4h16v16H4zM4 14L14 4M4 20L20 4M10 20L20 10',
  'heart': 'M12 20C4 14 3 10 3 8.5A4.5 4.5 0 0 1 12 7a4.5 4.5 0 0 1 9 1.5C21 10 20 14 12 20z',
  'down': 'M6 9l6 6 6-6',
  'go': 'M9 5l7 7-7 7',
  'help': 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 16.8v.1',
  'clock': 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM12 7v5l3.5 2',
  'safe': 'M4 4h16v5H4zM5.5 9v11h13V9M10 13h4',
  'smile': 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 14c1 1.7 2.4 2.5 4 2.5s3-.8 4-2.5M9 9v.6M15 9v.6',
  'place': 'M12 21c-4.5-5-7-8.300-7-11.500a7 7 0 0 1 14 0c0 3.200-2.500 6.500-7 11.500zM14.500 9.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z',
  'day': 'M4 6h16v14H4zM4 10h16M8 3v4M16 3v4',
  'mention': 'M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0zM15.5 8.5v5a2 2 0 0 0 4 0V12A7.5 7.5 0 1 0 12 19.5',
  'hash': 'M9.500 4l-2 16M16.500 4l-2 16M4.500 9h16M3.500 15h16',
  'cutout': 'M9 6.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM9 17.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM8.500 8.500L20 18M8.500 15.500L20 6',
  'back_up': 'M5 12.5a7 7 0 1 0 2-4.9L4.5 10M4.5 5.5V10H9M12 9v4l2.5 1.5',
  'link': 'M9 15l6-6M8 11l-3 3a3.5 3.5 0 0 0 5 5l3-3M16 13l3-3a3.5 3.5 0 0 0-5-5l-3 3',
};

final _cache = <String, Path>{};

Path iconPath(String name) => _cache[name] ??= parsePath(icons[name]!);

/// Parses the subset of SVG path data the icons use (every command but Q and T).
Path parsePath(String d) {
  final tokens = RegExp(r'[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)')
      .allMatches(d)
      .map((m) => m[0]!)
      .toList();
  final path = Path();
  var i = 0, cmd = '';
  var at = Offset.zero, start = Offset.zero;
  Offset? handle; // Second control point of the previous curve, for S.
  double n() => double.parse(tokens[i++]);
  while (i < tokens.length) {
    if (RegExp('[A-Za-z]').hasMatch(tokens[i])) cmd = tokens[i++];
    final previous = handle;
    handle = null;
    final base = cmd == cmd.toLowerCase() ? at : Offset.zero;
    Offset p() => base + Offset(n(), n());
    switch (cmd.toUpperCase()) {
      case 'M':
        at = start = p();
        path.moveTo(at.dx, at.dy);
        cmd = cmd == 'm' ? 'l' : 'L';
      case 'L':
        at = p();
        path.lineTo(at.dx, at.dy);
      case 'H':
        at = Offset(base.dx + n(), at.dy);
        path.lineTo(at.dx, at.dy);
      case 'V':
        at = Offset(at.dx, base.dy + n());
        path.lineTo(at.dx, at.dy);
      case 'C':
        final a = p(), b = p();
        at = p();
        path.cubicTo(a.dx, a.dy, b.dx, b.dy, at.dx, at.dy);
        handle = b;
      case 'S':
        final a = previous == null ? at : at * 2 - previous, b = p();
        at = p();
        path.cubicTo(a.dx, a.dy, b.dx, b.dy, at.dx, at.dy);
        handle = b;
      case 'A':
        final r = Radius.elliptical(n(), n()), turn = n();
        final large = n() == 1, sweep = n() == 1;
        at = p();
        path.arcToPoint(
          at,
          radius: r,
          rotation: turn,
          largeArc: large,
          clockwise: sweep,
        );
      case 'Z':
        path.close();
        at = start;
      default:
        throw FormatException('unsupported path command', cmd);
    }
  }
  return path;
}

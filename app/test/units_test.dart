import 'dart:convert';
import 'dart:typed_data';

import 'package:clipcraft/captions.dart';
import 'package:clipcraft/export.dart';
import 'package:clipcraft/icons.dart';
import 'package:clipcraft/platform.dart';
import 'package:clipcraft/session.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;

void main() {
  test('captions survive a round trip and bad blocks are skipped', () {
    const srt =
        '\uFEFF1\r\n00:00:01,500 --> 00:00:03,000\r\n<i>Hello</i>\r\nthere\r\n\r\n'
        'nonsense\r\n\r\n2\r\n01:00:00,000 --> 01:00:02,250\r\nLater\r\n\r\n'
        '3\r\n00:00:09,000 --> 00:00:08,000\r\nBackwards';
    final cues = parseCaptions(srt);
    expect(cues.map((c) => c.text), ['Hello\nthere', 'Later']);
    expect(cues.first.start, flicks * 3 ~/ 2);
    expect(cues.last.end, flicks * 3602 + flicks ~/ 4);
    final again = parseCaptions(writeSrt(cues));
    expect(
      again.map((c) => (c.start, c.end, c.text)),
      cues.map((c) => (c.start, c.end, c.text)),
    );
    expect(
      parseCaptions('WEBVTT\n\n00:01.000 --> 00:02.000\nShort').single.start,
      flicks,
    );
    expect(parseCaptions(''), isEmpty);
  });

  test('text files need not be UTF-8', () {
    const text = '1\n00:00:01,000 --> 00:00:02,000\nCafé';
    Uint8List wide(bool little) => Uint8List.fromList([
      ...little ? [0xFF, 0xFE] : [0xFE, 0xFF],
      for (final c in text.codeUnits)
        ...little ? [c & 255, c >> 8] : [c >> 8, c & 255],
    ]);
    expect(textOf(utf8.encode(text)), text);
    expect(textOf(latin1.encode(text)), text);
    expect(textOf(wide(true)), text);
    expect(textOf(wide(false)), text);
    // Cut short or empty, it is still text.
    expect(textOf(Uint8List.fromList([0xFF, 0xFE, 65])), '');
    expect(textOf(Uint8List(0)), '');
  });

  test('ramps and beats map between clip and source both ways', () {
    for (final reversed in [false, true]) {
      final c = Clip({
        'start': flicks,
        'duration': 4 * flicks,
        'beats': [for (var i = 0; i < 40; i++) i * flicks ~/ 2],
        'content': {
          'type': 'media',
          'source_in': flicks,
          'speed': 1.0,
          'reversed': reversed,
          'curve': [
            [0, 1],
            [0.5, 1],
            [1, 3],
          ],
        },
      });
      // 2 s at 1x, then 2 s averaging 2x: 6 s of source.
      final ends = (c.sourceTime(c.start), c.sourceTime(c.end));
      expect(ends, reversed ? (7 * flicks, flicks) : (flicks, 7 * flicks));
      final shown = c.beatsBetween(c.start, c.end).toList();
      expect(shown.length, 12);
      for (final b in shown) {
        final off = c.sourceTime(b) % (flicks ~/ 2);
        expect(off < flicks ~/ 300 || off > flicks * 149 ~/ 300, isTrue);
      }
    }
  });

  test('every icon parses and stays inside its 24 px box', () {
    for (final name in icons.keys) {
      final b = iconPath(name).getBounds();
      expect(
        b.left >= 0 && b.top >= 0 && b.right <= 24 && b.bottom <= 24,
        isTrue,
        reason: '$name $b',
      );
    }
  });

  test('file names cannot leave the chosen folder', () {
    expect(safeName('../../etc/passwd'), 'etc passwd');
    expect(safeName(' .hidden. '), 'hidden');
    expect(safeName('///'), 'Video');
    expect(safeName('യാത്ര 1'), 'യാത്ര 1');
    expect(freePath('/nowhere', 'a', 'gif'), p.join('/nowhere', 'a.gif'));
  });

  test('clock counts frames', () {
    expect(clock(flicks * 65 + flicks ~/ 30 * 7, flicks ~/ 30), '1:05.07');
    expect(short(flicks * 3725), '1:02:05');
  });
}

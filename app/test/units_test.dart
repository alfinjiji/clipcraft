import 'package:clipcraft/captions.dart';
import 'package:clipcraft/export.dart';
import 'package:clipcraft/icons.dart';
import 'package:clipcraft/session.dart';
import 'package:flutter_test/flutter_test.dart';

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
  });

  test('clock counts frames', () {
    expect(clock(flicks * 65 + flicks ~/ 30 * 7, flicks ~/ 30), '1:05.07');
    expect(short(flicks * 3725), '1:02:05');
  });
}

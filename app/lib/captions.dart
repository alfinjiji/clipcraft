import 'session.dart';

class Cue {
  Cue(this.start, this.end, this.text);
  final int start, end;
  final String text;
}

final _time = RegExp(
  r'(?:(\d+):)?(\d{1,2}):(\d{1,2})[,.](\d{1,3})\s*-->\s*(?:(\d+):)?(\d{1,2}):(\d{1,2})[,.](\d{1,3})',
);

/// Reads SubRip and WebVTT. Unreadable blocks are skipped.
List<Cue> parseCaptions(String source) {
  final cues = <Cue>[];
  final blocks = source
      .replaceFirst('\uFEFF', '')
      .replaceAll(RegExp(r'\r\n?'), '\n')
      .split(RegExp(r'\n\s*\n'));
  for (final block in blocks) {
    final lines = block.trim().split('\n');
    final i = lines.indexWhere(_time.hasMatch);
    if (i < 0) continue;
    final m = _time.firstMatch(lines[i])!;
    int at(int g) =>
        ((int.parse(m[g] ?? '0') * 3600 +
                    int.parse(m[g + 1]!) * 60 +
                    int.parse(m[g + 2]!)) *
                1000 +
            int.parse(m[g + 3]!.padRight(3, '0'))) *
        (flicks ~/ 1000);
    final text = lines
        .skip(i + 1)
        .join('\n')
        .replaceAll(RegExp(r'<[^>]*>|\{\\[^}]*\}'), '')
        .trim();
    if (text.isNotEmpty && at(5) > at(1)) cues.add(Cue(at(1), at(5), text));
  }
  return cues..sort((a, b) => a.start.compareTo(b.start));
}

String writeSrt(Iterable<Cue> cues) {
  String at(int t) {
    final ms = (t / flicks * 1000).round();
    String two(int v) => v.toString().padLeft(2, '0');
    return '${two(ms ~/ 3600000)}:${two(ms ~/ 60000 % 60)}:${two(ms ~/ 1000 % 60)},${(ms % 1000).toString().padLeft(3, '0')}';
  }

  var i = 0;
  return cues
      .map((c) => '${++i}\n${at(c.start)} --> ${at(c.end)}\n${c.text}\n')
      .join('\n');
}

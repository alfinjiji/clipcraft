import 'dart:io';

import 'package:clipcraft/keys.dart';
import 'package:clipcraft/words.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  tearDown(() => language.value = '');

  test('the menus speak three languages', () {
    language.value = 'hi';
    expect(tr('Export'), 'एक्सपोर्ट');
    expect(tr('Zoom 40%'), 'ज़ूम 40%');
    expect(tr('A name the user chose'), 'A name the user chose');
    language.value = 'ml';
    expect(tr('From 0:01 to 0:03.5, 2.5 s'), '0:01 മുതൽ 0:03.5 വരെ, 2.5 സെ.');
    language.value = 'en';
    expect(tr('Export'), 'Export');
  });

  test('every translated text is complete and still in use', () {
    final code = [
      for (final f in Directory('lib').listSync().whereType<File>())
        if (!f.path.endsWith('words.dart')) f.readAsStringSync(),
      File('../engine/src/model.rs').readAsStringSync(),
      File('../engine/src/template.rs').readAsStringSync(),
    ].join();
    // Pieces between numbers, as they stand in the code.
    final names = {
      for (final m in RegExp(r'''['"]([a-z_]+)['"]''').allMatches(code)) m[1]!,
    };
    final gone = <String>[];
    for (final MapEntry(key: en, value: to) in allWords.entries) {
      int marks(String t) => '#'.allMatches(t).length;
      for (final t in to.values) {
        expect(t.trim(), isNotEmpty, reason: en);
        expect(marks(t), marks(en), reason: en);
      }
      final parts = en
          .split('#')
          .map((p) => p.startsWith('%') ? p.substring(1) : p)
          .where((p) => p.trim().length > 3);
      if (!parts.every(code.contains) &&
          !names.contains(en.toLowerCase().replaceAll(' ', '_'))) {
        gone.add(en);
      }
    }
    expect(gone, isEmpty, reason: 'no longer in the app');
  });

  test('no key does two things', () {
    final all = [for (final (_, _, keys) in actions) ...keys];
    expect(all.toSet().length, all.length);
    expect(actionFor(const {}, 'Ctrl+Z'), 'undo');
    expect(actionFor(const {'undo': 'U'}, 'Ctrl+Z'), null);
    expect(actionFor(const {'undo': 'U'}, 'U'), 'undo');
    expect(hint('Undo', const {'undo': 'U'}, 'undo'), 'Undo (U)');
  });
}

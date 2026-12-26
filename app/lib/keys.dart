import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'panels.dart' show column;
import 'session.dart';
import 'ui.dart';

/// What can be done from the keyboard: a name for the settings file, what it says there, and the
/// keys it has at first.
const actions = <(String, String, List<String>)>[
  ('play', 'Play or pause', ['Space']),
  ('split', 'Split', ['S', 'Ctrl+B']),
  ('delete', 'Delete', ['Delete', 'Backspace']),
  ('undo', 'Undo', ['Ctrl+Z']),
  ('redo', 'Redo', ['Ctrl+Shift+Z', 'Ctrl+Y']),
  ('copy', 'Copy a clip', ['Ctrl+C']),
  ('paste', 'Paste it', ['Ctrl+V']),
  ('paste_look', 'Paste only its look', ['Ctrl+Shift+V']),
  ('duplicate', 'Duplicate', ['Ctrl+D']),
  ('select_all', 'Select everything', ['Ctrl+A']),
  ('join', 'Join the selected clips', ['Ctrl+G']),
  ('part', 'Part them', ['Ctrl+Shift+G']),
  ('marker', 'Set or remove a marker', ['M']),
  ('marker_back', 'To the marker before', ['Arrow Up']),
  ('marker_next', 'To the next marker', ['Arrow Down']),
  ('back', 'A frame back', ['Arrow Left']),
  ('next', 'A frame on', ['Arrow Right']),
  ('back_ten', 'Ten frames back', ['Shift+Arrow Left']),
  ('next_ten', 'Ten frames on', ['Shift+Arrow Right']),
  ('start', 'To the start', ['Home']),
  ('end', 'To the end', ['End']),
  ('export', 'Export', ['Ctrl+E']),
];

/// The key with those held down, as in `actions`, or null for a key that is only held down.
String? chordOf(KeyEvent e) {
  final k = e.logicalKey;
  final held = [
    LogicalKeyboardKey.shiftLeft,
    LogicalKeyboardKey.shiftRight,
    LogicalKeyboardKey.controlLeft,
    LogicalKeyboardKey.controlRight,
    LogicalKeyboardKey.metaLeft,
    LogicalKeyboardKey.metaRight,
    LogicalKeyboardKey.altLeft,
    LogicalKeyboardKey.altRight,
    LogicalKeyboardKey.capsLock,
    LogicalKeyboardKey.fn,
  ];
  if (held.contains(k)) return null;
  final name = k == LogicalKeyboardKey.space ? 'Space' : k.keyLabel;
  if (name.trim().isEmpty) return null;
  final keys = HardwareKeyboard.instance;
  return [
    if (primaryModifier) 'Ctrl',
    if (keys.isAltPressed) 'Alt',
    if (keys.isShiftPressed) 'Shift',
    name.length == 1 ? name.toUpperCase() : name,
  ].join('+');
}

/// The keys of an action: those chosen in the settings, or the first ones.
List<String> keysFor(Map<String, String> chosen, String action) =>
    switch (chosen[action]) {
      final k? => [if (k.isNotEmpty) k],
      null => actions.firstWhere((a) => a.$1 == action).$3,
    };

/// [label] in the language of the menus, with the first key of [action].
String hint(String label, Map<String, String> chosen, String action) {
  final keys = keysFor(chosen, action);
  return [
    tr(label),
    if (keys.isNotEmpty) '(${keys.first.replaceAll('Delete', 'Del')})',
  ].join(' ');
}

String? actionFor(Map<String, String> chosen, String chord) {
  for (final (id, _, _) in actions) {
    if (keysFor(chosen, id).contains(chord)) return id;
  }
  return null;
}

/// Shows and changes the keys.
class KeysDialog extends StatefulWidget {
  const KeysDialog(this.s, {super.key});
  final Session s;
  @override
  State<KeysDialog> createState() => _KeysDialogState();
}

class _KeysDialogState extends State<KeysDialog> {
  /// The action that waits for a key.
  String? _waiting;
  String _note = '';
  final _focus = FocusNode();

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  KeyEventResult _key(FocusNode _, KeyEvent e) {
    final id = _waiting;
    if (id == null) return KeyEventResult.ignored;
    if (e is! KeyDownEvent) return KeyEventResult.handled;
    if (e.logicalKey == LogicalKeyboardKey.escape) {
      setState(() => _waiting = null);
      return KeyEventResult.handled;
    }
    final chord = chordOf(e);
    if (chord == null) return KeyEventResult.handled;
    final now = widget.s.keys.value;
    final other = actionFor(now, chord);
    // A key does one thing: what it did before has to get another.
    if (other != null && other != id) {
      final what = actions.firstWhere((a) => a.$1 == other).$2;
      setState(
        () => _note = '${tr(what)}: $chord. ${tr('Choose another key.')}',
      );
      return KeyEventResult.handled;
    }
    widget.s.setKeys({...now, id: chord});
    setState(() {
      _waiting = null;
      _note = '';
    });
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(tr('Keyboard shortcuts'), style: heading),
    content: Focus(
      focusNode: _focus,
      onKeyEvent: _key,
      child: SizedBox(
        width: 420,
        child: ValueListenableBuilder(
          valueListenable: widget.s.keys,
          builder: (_, chosen, _) => SingleChildScrollView(
            child: column([
              Text(
                _note.isEmpty
                    ? tr('Choose one, then press the keys it should have.')
                    : _note,
                style: small,
              ),
              for (final (id, label, _) in actions)
                Row(
                  children: [
                    Expanded(child: Text(tr(label))),
                    Btn(
                      _waiting == id
                          ? 'Press keys…'
                          : keysFor(chosen, id).join('  ·  '),
                      onTap: () {
                        setState(() {
                          _waiting = id;
                          _note = '';
                        });
                        _focus.requestFocus();
                      },
                    ),
                  ],
                ),
            ]),
          ),
        ),
      ),
    ),
    actions: [
      Btn('As at first', onTap: () => widget.s.setKeys(const {})),
      Btn('Close', onTap: () => Navigator.pop(context)),
    ],
  );
}

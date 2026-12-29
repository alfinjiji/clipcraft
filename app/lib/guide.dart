import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart' hide Clip;
import 'package:path/path.dart' as p;

import 'session.dart';
import 'ui.dart';

/// One hint, shown until the person has read it or done what it says.
typedef Tip = ({
  String id,
  String icon,
  String text,
  bool Function(Session) when,
});

/// In the order they matter. Only the first that fits is shown.
final tips = <Tip>[
  (
    id: 'tap',
    icon: 'split',
    text: 'Tap a clip in the timeline to cut it, change it or delete it.',
    when: (s) => !s.isEmpty && s.clip == null,
  ),
  (
    id: 'trim',
    icon: 'crop',
    text: 'Drag the bright ends of the clip to make it shorter. The buttons below do everything else.',
    when: (s) => s.clip != null && !s.several,
  ),
  (
    id: 'move',
    icon: 'anim',
    text: 'Slide the timeline to move through your video. Spread two fingers to see it larger.',
    when: (s) => !s.isEmpty && s.clip == null,
  ),
  (
    id: 'sound',
    icon: 'audio',
    text: 'Add music with Audio, words with Text, and fun with Stickers.',
    when: (s) => !s.isEmpty && s.clip == null,
  ),
  (
    id: 'export',
    icon: 'share',
    text: 'Finished? Export makes the video and puts it into your gallery.',
    when: (s) => !s.isEmpty && s.clip == null,
  ),
];

/// Which hints the person has had. Until [load], as in tests, all of them.
class Guide extends ChangeNotifier {
  File? _file;
  Set<String> _done = {for (final t in tips) t.id, _welcome};
  static const _welcome = 'welcome';

  void load(String data) {
    _file = File(p.join(data, 'guide.json'));
    _done = {};
    try {
      if (jsonDecode(_file!.readAsStringSync()) case final List<Object?> x) {
        _done = {...x.whereType<String>()};
      }
    } on FileSystemException {
      // The first start.
    } on FormatException {
      // Damaged: the hints are shown once more.
    }
    notifyListeners();
  }

  bool get isNew => !_done.contains(_welcome);
  void welcomed() => done(_welcome);

  void done(String id) {
    if (!_done.add(id)) return;
    _keep();
  }

  void allDone() {
    _done.addAll([for (final t in tips) t.id]);
    _keep();
  }

  void again() {
    _done = {_welcome};
    _keep();
  }

  Tip? next(Session s) {
    for (final t in tips) {
      if (!_done.contains(t.id) && t.when(s)) return t;
    }
    return null;
  }

  void _keep() {
    notifyListeners();
    try {
      _file?.writeAsStringSync(jsonEncode([..._done]));
    } on FileSystemException {
      // They are shown once more next time, then.
    }
  }
}

final guide = Guide();

/// The hint for what the person is doing now, or nothing.
class TipCard extends StatelessWidget {
  const TipCard(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([s, guide]),
    builder: (_, _) {
      final tip = s.isOpen ? guide.next(s) : null;
      return AnimatedSwitcher(
        duration: const Duration(milliseconds: 200),
        child: tip == null
            ? const SizedBox(width: double.infinity)
            : Container(
                key: ValueKey(tip.id),
                margin: const EdgeInsets.fromLTRB(12, 0, 12, 8),
                padding: const EdgeInsets.fromLTRB(12, 4, 4, 4),
                decoration: BoxDecoration(
                  color: C.raised,
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(color: C.accent.withValues(alpha: 0.45)),
                ),
                child: Row(
                  children: [
                    Ico(tip.icon, size: 20, color: C.accent),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 6),
                        child: Text(
                          tr(tip.text),
                          style: const TextStyle(fontSize: 12.5, height: 1.4),
                        ),
                      ),
                    ),
                    TextButton(
                      onPressed: () => guide.done(tip.id),
                      child: Text(
                        tr('Got it'),
                        style: const TextStyle(
                          fontSize: 13,
                          fontWeight: FontWeight.w600,
                          color: C.accent,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
      );
    },
  );
}

const _steps = [
  (
    'media',
    'Choose your videos and photos',
    'Tap “Choose files”, pick everything you want at once, then tap Add.',
  ),
  (
    'split',
    'Cut what you do not need',
    'Tap a clip in the timeline and drag its bright ends, or use Split and Delete.',
  ),
  (
    'audio',
    'Add music and words',
    'Audio has free songs and effects. Text and Captions put words on the picture.',
  ),
  (
    'sticker',
    'Make it yours',
    'Add stickers, filters and transitions, or make a sticker from your own photo.',
  ),
  (
    'share',
    'Export and share',
    'Export saves the video in your gallery, ready for Instagram, WhatsApp or YouTube.',
  ),
];

/// The way from files to a finished video, in five steps.
class GuideSheet extends StatelessWidget {
  const GuideSheet({super.key});
  @override
  Widget build(BuildContext context) => SheetFrame(
    title: 'How to make a video',
    about: 'Five steps. You can undo everything, and it is saved by itself.',
    actions: [
      Btn(
        'Let’s start',
        primary: true,
        height: 48,
        onTap: () => Navigator.pop(context),
      ),
    ],
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, (icon, title, about)) in _steps.indexed)
          IntrinsicHeight(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Column(
                  children: [
                    IconTile(icon),
                    if (i < _steps.length - 1)
                      Expanded(
                        child: Container(
                          width: 2,
                          margin: const EdgeInsets.symmetric(vertical: 4),
                          color: C.line,
                        ),
                      ),
                  ],
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Padding(
                    padding: const EdgeInsets.only(top: 2, bottom: 18),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          '${i + 1}. ${tr(title)}',
                          style: const TextStyle(
                            fontSize: 14.5,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          tr(about),
                          style: small.copyWith(fontSize: 13, height: 1.45),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton(
            onPressed: () {
              guide.again();
              Navigator.pop(context);
            },
            child: Text(
              tr('Show the hints in the editor again'),
              style: small.copyWith(color: C.accent),
            ),
          ),
        ),
      ],
    ),
  );
}

/// Shows it, and remembers that it was shown.
Future<void> showGuide(BuildContext context) async {
  guide.welcomed();
  await showSheet<void>(context, const GuideSheet());
}

import 'dart:async';
import 'dart:io';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart' hide Clip;
import 'package:path/path.dart' as p;

import 'panels.dart' show chooseMedia, column;
import 'platform.dart';
import 'session.dart';
import 'sticker_search.dart';
import 'stickers.dart';
import 'ui.dart';

/// Puts a sticker over the film at the playhead.
Future<void> addSticker(
  Session s,
  String name, {
  Drawing? drawing,
  File? file,
}) async {
  try {
    final path = await stickerFile(name, drawing: drawing, file: file);
    if (s.isOpen) s.import([path], over: true);
  } on FileSystemException {
    s.say('It could not be saved. Is the storage full?');
  }
}

/// The ways to make a sticker.
enum Making { photo, text, tag, draw }

/// What each is called, its icon, and what it does.
const makings = {
  Making.photo: ('From a photo', 'cutout', C.accent),
  Making.text: ('Your words', 'text', C.title),
  Making.tag: ('Place, time, tag', 'place', Color(0xFFE77BA4)),
  Making.draw: ('Draw your own', 'pen', Color(0xFF6FA8DC)),
};

/// Opens the page to make one. True if one was made.
Future<bool> makeSticker(BuildContext context, Session s, Making how) async {
  String? photo;
  if (how == Making.photo) {
    final files = await chooseMedia(context, s, kind: 'image', single: true);
    if (files.isEmpty || !context.mounted) return false;
    photo = files.first;
  }
  return await Navigator.of(context).push<bool>(
        MaterialPageRoute(
          fullscreenDialog: true,
          builder: (_) => switch (how) {
            Making.photo => CutOutPage(s, photo!),
            Making.text => WordsPage(s),
            Making.tag => TagPage(s),
            Making.draw => DrawPage(s),
          },
        ),
      ) ??
      false;
}

/// The frame of these pages: the sticker large above, what can be changed below.
class _Page extends StatefulWidget {
  const _Page(
    this.s, {
    required this.title,
    required this.name,
    required this.stage,
    required this.controls,
    required this.drawing,
  });
  final Session s;

  /// Of the page, and of the sticker.
  final String title, name;
  final Widget stage, controls;

  /// What is made; null while there is nothing to keep.
  final Drawing? Function()? drawing;
  @override
  State<_Page> createState() => _PageState();
}

class _PageState extends State<_Page> {
  bool busy = false;

  Future<void> _done() async {
    FocusManager.instance.primaryFocus?.unfocus();
    final s = widget.s, d = widget.drawing?.call();
    if (d == null || busy) return;
    setState(() => busy = true);
    try {
      final kept = await keepSticker(d);
      await addSticker(s, tr(widget.name), file: kept);
      if (mounted) Navigator.pop(context, true);
    } on FileSystemException {
      s.say('It could not be saved. Is the storage full?');
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(6, 6, 12, 6),
            child: Row(
              children: [
                IconBtn(
                  'x',
                  'Close',
                  size: 44,
                  onTap: () => Navigator.pop(context, false),
                ),
                const SizedBox(width: 4),
                Expanded(
                  child: Text(
                    tr(widget.title),
                    overflow: TextOverflow.ellipsis,
                    style: heading.copyWith(fontSize: 18),
                  ),
                ),
                Btn(
                  busy ? 'Adding…' : 'Add to film',
                  icon: 'check',
                  primary: true,
                  onTap: widget.drawing == null || busy ? null : _done,
                ),
              ],
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(18),
                child: CustomPaint(
                  painter: const _Checks(),
                  child: SizedBox.expand(child: widget.stage),
                ),
              ),
            ),
          ),
          ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: 640,
              maxHeight: MediaQuery.sizeOf(context).height * 0.45,
            ),
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
              child: widget.controls,
            ),
          ),
        ],
      ),
    ),
  );
}

/// The pattern that stands for “nothing is here”.
class _Checks extends CustomPainter {
  const _Checks();
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = C.panel);
    final other = Paint()..color = C.raised.withValues(alpha: 0.6);
    const side = 16.0;
    for (var y = 0; y * side < size.height; y++) {
      for (var x = y % 2; x * side < size.width; x += 2) {
        canvas.drawRect(Rect.fromLTWH(x * side, y * side, side, side), other);
      }
    }
  }

  @override
  bool shouldRepaint(_Checks old) => false;
}

/// Shows a drawing as the sticker it becomes.
class StickerView extends StatefulWidget {
  const StickerView(this.drawing, {super.key, this.side = 480});
  final Drawing drawing;
  final int side;
  @override
  State<StickerView> createState() => _StickerViewState();
}

class _StickerViewState extends State<StickerView> {
  ui.Image? image;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_draw());
  }

  @override
  void didUpdateWidget(StickerView old) {
    super.didUpdateWidget(old);
    if (old.drawing != widget.drawing) unawaited(_draw());
  }

  Future<void> _draw() async {
    final turn = ++_turn;
    final next = await render(widget.drawing, side: widget.side);
    if (!mounted || turn != _turn) return next.dispose();
    setState(() {
      image?.dispose();
      image = next;
    });
  }

  @override
  void dispose() {
    image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => image == null
      ? const SizedBox.expand()
      : RawImage(image: image, fit: BoxFit.contain);
}

// ---- Words ----

class WordsPage extends StatefulWidget {
  const WordsPage(this.s, {super.key});
  final Session s;
  @override
  State<WordsPage> createState() => _WordsPageState();
}

class _WordsPageState extends State<WordsPage> {
  String text = '';
  Lettering how = Lettering.comic;
  Color color = C.accent;
  bool edge = true;
  late Drawing drawing = _make();

  Drawing _make() {
    final d = lettered(text.isEmpty ? tr('Your words') : text, how, color);
    return Drawing(d.size, d.paint, edge: edge && d.edge);
  }

  void _set(void Function() change) => setState(() {
    change();
    drawing = _make();
  });

  @override
  Widget build(BuildContext context) => _Page(
    widget.s,
    title: 'Your words',
    name: text.isEmpty ? 'Sticker' : text,
    drawing: text.trim().isEmpty ? null : () => drawing,
    stage: Padding(
      padding: const EdgeInsets.all(28),
      child: StickerView(drawing),
    ),
    controls: column([
      Field(
        text,
        (v) => _set(() => text = v),
        label: 'What it says',
        hint: 'What it says',
        lines: 2,
        onChanged: (v) => _set(() => text = v),
      ),
      SizedBox(
        height: 64,
        child: ListView(
          scrollDirection: Axis.horizontal,
          children: [
            for (final x in Lettering.values)
              Padding(
                padding: const EdgeInsets.only(right: 8),
                child: _Choice(
                  label: letteringNames[x]!,
                  selected: x == how,
                  onTap: () => _set(() => how = x),
                  child: CustomPaint(painter: _DrawingPainter(_sample(x))),
                ),
              ),
          ],
        ),
      ),
      ColorRow('Colour', color, (v) => _set(() => color = v)),
      if (lettered('a', how, color).edge)
        toggle('White border', edge, (v) => _set(() => edge = v)),
    ]),
  );

  static final _samples = <Lettering, Drawing>{};
  static Drawing _sample(Lettering x) =>
      _samples[x] ??= lettered('Abc', x, C.accent);
}

/// A small picture to choose something by.
class _Choice extends StatelessWidget {
  const _Choice({
    required this.label,
    required this.selected,
    required this.onTap,
    required this.child,
  });
  final String label;
  final bool selected;
  final VoidCallback onTap;
  final Widget child;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    selected: selected,
    label: tr(label),
    excludeSemantics: true,
    onTap: onTap,
    child: GestureDetector(
      onTap: onTap,
      child: Container(
        width: 92,
        padding: const EdgeInsets.all(8),
        decoration: BoxDecoration(
          color: C.raised,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(width: 2, color: selected ? C.accent : C.line),
        ),
        child: SizedBox.expand(child: child),
      ),
    ),
  );
}

/// Draws one without its border, as large as fits.
class _DrawingPainter extends CustomPainter {
  _DrawingPainter(this.drawing);
  final Drawing drawing;
  @override
  void paint(Canvas canvas, Size size) {
    final d = drawing.size;
    final k = min(size.width / d.width, size.height / d.height);
    canvas.translate(
      (size.width - d.width * k) / 2,
      (size.height - d.height * k) / 2,
    );
    canvas.scale(k);
    drawing.paint(canvas);
  }

  @override
  bool shouldRepaint(_DrawingPainter old) => old.drawing != drawing;
}

// ---- Tags ----

class TagPage extends StatefulWidget {
  const TagPage(this.s, {super.key});
  final Session s;
  @override
  State<TagPage> createState() => _TagPageState();
}

class _TagPageState extends State<TagPage> {
  Tag kind = Tag.place;
  int look = 0;
  late final _typed = {Tag.time: _clock(TimeOfDay.now()), Tag.day: _today()};
  late Drawing drawing = _make();

  static String _clock(TimeOfDay t) =>
      '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';
  static String _today() {
    final d = DateTime.now();
    const months = [
      'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', //
      'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
    ];
    return '${d.day} ${months[d.month - 1]} ${d.year}';
  }

  static const _hints = {
    Tag.place: 'City, beach, café…',
    Tag.time: 'Time',
    Tag.day: 'Date',
    Tag.mention: 'Name without @',
    Tag.hash: 'Topic without #',
  };

  String get text => _typed[kind] ?? '';

  Drawing _make([int? other]) =>
      tagged(text.isEmpty ? tr(tagNames[kind]!) : text, kind, other ?? look);

  void _set(void Function() change) => setState(() {
    change();
    drawing = _make();
  });

  @override
  Widget build(BuildContext context) => _Page(
    widget.s,
    title: 'Place, time or tag',
    name: text.isEmpty ? 'Sticker' : text,
    drawing: text.trim().isEmpty ? null : () => drawing,
    stage: Padding(
      padding: const EdgeInsets.all(36),
      child: StickerView(drawing),
    ),
    controls: column([
      Seg(tagNames, kind, (v) => _set(() => kind = v)),
      Field(
        key: ValueKey(kind),
        text,
        (v) => _set(() => _typed[kind] = v),
        label: _hints[kind]!,
        hint: _hints[kind],
        onChanged: (v) => _set(() => _typed[kind] = v),
      ),
      SizedBox(
        height: 56,
        child: ListView(
          scrollDirection: Axis.horizontal,
          children: [
            for (var i = 0; i < tagLooks; i++)
              Padding(
                padding: const EdgeInsets.only(right: 8),
                child: _Choice(
                  label: 'Look ${i + 1}',
                  selected: i == look,
                  onTap: () => _set(() => look = i),
                  child: CustomPaint(painter: _DrawingPainter(_make(i))),
                ),
              ),
          ],
        ),
      ),
      const Empty(
        'A tag is a picture in the film. It cannot be tapped by those who watch.',
      ),
    ]),
  );
}

// ---- Drawing ----

class DrawPage extends StatefulWidget {
  const DrawPage(this.s, {super.key});
  final Session s;
  @override
  State<DrawPage> createState() => _DrawPageState();
}

class _DrawPageState extends State<DrawPage> {
  final strokes = <Stroke>[];
  Color color = C.accent;
  int width = 14;
  bool edge = true;

  /// So many points are enough for any drawing.
  static const _most = 20000;
  int get _points => strokes.fold(0, (n, s) => n + s.at.length);

  void _add(Offset at) {
    if (_points >= _most) return;
    setState(() => strokes.last.at.add(at));
  }

  @override
  Widget build(BuildContext context) => _Page(
    widget.s,
    title: 'Draw your own',
    name: 'Drawing',
    drawing: strokes.isEmpty ? null : () => drawn(strokes, edge: edge),
    stage: GestureDetector(
      behavior: HitTestBehavior.opaque,
      onPanDown: (d) => setState(
        () => strokes.add((
          color: color,
          width: width.toDouble(),
          at: [d.localPosition],
        )),
      ),
      onPanUpdate: (d) => _add(d.localPosition),
      child: strokes.isEmpty
          ? const Center(
              child: EmptyState(
                'pen',
                'Draw here',
                'Use your finger, a pen or the mouse.',
              ),
            )
          : CustomPaint(
              painter: _StrokesPainter(strokes, _points),
              child: const SizedBox.expand(),
            ),
    ),
    controls: column([
      Row(
        spacing: 8,
        children: [
          Expanded(
            child: Btn(
              'Undo',
              icon: 'undo',
              onTap: strokes.isEmpty
                  ? null
                  : () => setState(strokes.removeLast),
            ),
          ),
          Expanded(
            child: Btn(
              'Start again',
              icon: 'trash',
              onTap: strokes.isEmpty ? null : () => setState(strokes.clear),
            ),
          ),
        ],
      ),
      Seg(
        const {6: 'Fine', 14: 'Medium', 30: 'Thick'},
        width,
        (v) => setState(() => width = v),
      ),
      ColorRow('Colour', color, (v) => setState(() => color = v)),
      toggle('White border', edge, (v) => setState(() => edge = v)),
    ]),
  );
}

class _StrokesPainter extends CustomPainter {
  _StrokesPainter(this.strokes, this.points);
  final List<Stroke> strokes;

  /// The list is the same all the time; this tells when it has changed.
  final int points;
  @override
  void paint(Canvas canvas, Size size) {
    for (final s in strokes) {
      drawStroke(canvas, s);
    }
  }

  @override
  bool shouldRepaint(_StrokesPainter old) => true;
}

// ---- From a photo ----

class CutOutPage extends StatefulWidget {
  const CutOutPage(this.s, this.photo, {super.key});
  final Session s;
  final String photo;
  @override
  State<CutOutPage> createState() => _CutOutPageState();
}

class _CutOutPageState extends State<CutOutPage> {
  /// `person`, `outline` or `all`.
  String how = 'person';
  bool edge = true, drawing = false;
  String error = '';
  ui.Image? whole, person;
  List<Offset> line = [];
  Drawing? made;

  @override
  void initState() {
    super.initState();
    unawaited(_start());
  }

  @override
  void dispose() {
    whole?.dispose();
    person?.dispose();
    super.dispose();
  }

  /// The engine reads the photo, as it reads all files that come from elsewhere.
  Future<ui.Image> _read({required bool person}) async {
    final dir = await Directory(p.join(await stickerHome(), 'stickers', 'new'))
        .create(recursive: true);
    final to = File(p.join(dir.path, '${randomId()}.png'));
    try {
      await widget.s.cutOut(widget.photo, to.path, person: person);
      final codec = await ui.instantiateImageCodec(await to.readAsBytes());
      final frame = await codec.getNextFrame();
      codec.dispose();
      return frame.image;
    } finally {
      if (to.existsSync()) await to.delete();
    }
  }

  Future<void> _start() async {
    try {
      final all = await _read(person: false);
      if (!mounted) return all.dispose();
      setState(() => whole = all);
    } on Exception {
      if (mounted) setState(() => error = 'This photo cannot be opened.');
      return;
    }
    try {
      final one = await _read(person: true);
      if (!mounted) return one.dispose();
      person = one;
      _make();
    } on Exception {
      // Nobody is in it, so the finger has to say what is wanted.
      if (!mounted) return;
      setState(
        () => error =
            'No person was found. Draw a line around what you want to keep.',
      );
      if (how == 'person') how = 'outline';
    }
  }

  void _make() => setState(() {
    made = switch (how) {
      'person' when person != null => cutPicture(person!, edge: edge),
      'all' when whole != null => cutPicture(whole!, edge: edge),
      'outline' when whole != null && !drawing => cutPicture(
        whole!,
        outline: line,
        edge: edge,
      ),
      _ => null,
    };
  });

  @override
  Widget build(BuildContext context) => _Page(
    widget.s,
    title: 'Sticker from a photo',
    name: 'Sticker',
    drawing: made == null ? null : () => made,
    stage: made != null
        ? Padding(
            padding: const EdgeInsets.all(24),
            child: StickerView(made!, side: 640),
          )
        : how == 'outline' && whole != null
        ? _outline()
        : Center(
            child: error.isEmpty
                ? Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      const CircularProgressIndicator(color: C.accent),
                      const SizedBox(height: 14),
                      Text(tr('Looking for the person…'), style: small),
                    ],
                  )
                : EmptyState('media', 'That did not work', error),
          ),
    controls: column([
      Seg(
        const {
          'person': 'The person',
          'outline': 'Draw around it',
          'all': 'Whole photo',
        },
        how,
        (v) {
          how = v;
          if (v != 'person') error = '';
          _make();
        },
      ),
      if (how == 'outline') ...[
        Empty(
          error.isNotEmpty
              ? error
              : 'Draw a line around what you want to keep.',
        ),
        if (made != null)
          Btn(
            'Draw the line again',
            icon: 'pen',
            onTap: () {
              line = [];
              error = '';
              _make();
            },
          ),
      ],
      toggle('White border', edge, (v) {
        edge = v;
        _make();
      }),
    ]),
  );

  Widget _outline() => LayoutBuilder(
    builder: (context, box) {
      final from = Size(whole!.width.toDouble(), whole!.height.toDouble());
      final k = min(box.maxWidth / from.width, box.maxHeight / from.height);
      final size = from * k;
      Offset share(Offset at) => Offset(
        (at.dx / size.width).clamp(0, 1),
        (at.dy / size.height).clamp(0, 1),
      );
      return Center(
        child: SizedBox.fromSize(
          size: size,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onPanDown: (d) => setState(() {
              drawing = true;
              line = [share(d.localPosition)];
            }),
            onPanUpdate: (d) => setState(() {
              if (line.length < 5000) line.add(share(d.localPosition));
            }),
            onPanEnd: (_) {
              drawing = false;
              _make();
            },
            onPanCancel: () => drawing = false,
            child: CustomPaint(
              foregroundPainter: _LinePainter(line, line.length),
              child: RawImage(image: whole, fit: BoxFit.fill),
            ),
          ),
        ),
      );
    },
  );
}

class _LinePainter extends CustomPainter {
  _LinePainter(this.line, this.points);
  final List<Offset> line;
  final int points;
  @override
  void paint(Canvas canvas, Size size) {
    if (line.length < 2) return;
    final path = Path()
      ..addPolygon([
        for (final o in line) Offset(o.dx * size.width, o.dy * size.height),
      ], false);
    for (final (w, c) in const [(7.0, C.ink), (3.5, C.accent)]) {
      canvas.drawPath(
        path,
        Paint()
          ..color = c
          ..style = PaintingStyle.stroke
          ..strokeWidth = w
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round,
      );
    }
  }

  @override
  bool shouldRepaint(_LinePainter old) =>
      old.points != points || old.line != line;
}

// ---- The panel ----

/// The app's own stickers, those the person made, and the way to make more.
class OwnStickers extends StatefulWidget {
  const OwnStickers(this.s, {super.key});
  final Session s;
  @override
  State<OwnStickers> createState() => _OwnStickersState();
}

class _OwnStickersState extends State<OwnStickers> {
  /// A pack, or `mine`.
  String pack = packs.first;
  List<File> mine = [];
  bool removing = false;

  /// What is being added, so that a second tap does not add it twice.
  Object? coming;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    try {
      final all = await ownStickers();
      if (mounted) {
        setState(() {
          mine = all;
          if (all.isEmpty) removing = false;
        });
      }
    } on FileSystemException {
      // They are shown once the storage can be read.
    }
  }

  Future<void> _make(Making how) async {
    if (await makeSticker(context, widget.s, how)) {
      if (mounted) setState(() => pack = 'mine');
    }
    await _look();
  }

  Future<void> _add(Object what, String name, {Drawing? d, File? file}) async {
    if (coming != null) return;
    setState(() => coming = what);
    await addSticker(widget.s, name, drawing: d, file: file);
    if (mounted) setState(() => coming = null);
  }

  Future<void> _remove(File f) async {
    try {
      await f.delete();
    } on FileSystemException {
      widget.s.say('It could not be deleted.');
    }
    // A file may be written anew under the name of one that was shown.
    await FileImage(f).evict();
    await _look();
  }

  @override
  Widget build(BuildContext context) => column([
    Semantics(
      button: true,
      child: Material(
        color: C.raised,
        borderRadius: BorderRadius.circular(24),
        child: InkWell(
          borderRadius: BorderRadius.circular(24),
          onTap: () => searchStickers(context, widget.s),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 13),
            child: Row(
              spacing: 12,
              children: [
                const Ico('search', color: C.quiet),
                Expanded(
                  child: Text(
                    tr('Search stickers'),
                    style: const TextStyle(fontSize: 14, color: C.quiet),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
    const Label('Make your own'),
    TileGrid(width: 160, most: 4, [
      for (final e in makings.entries) _way(e.key, e.value),
    ]),
    SizedBox(
      height: tall,
      child: ListView(
        scrollDirection: Axis.horizontal,
        children: [
          for (final x in ['mine', ...packs])
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: _chip(x == 'mine' ? 'My stickers' : x, x),
            ),
        ],
      ),
    ),
    if (pack != 'mine')
      TileGrid(width: 84, [
        for (final x in ready)
          if (x.pack == pack)
            Tile(
              key: ValueKey(x),
              label: x.name,
              named: false,
              aspect: 1,
              onTap: () => _add(x, x.name, d: x.draw()),
              child: Padding(
                padding: const EdgeInsets.all(9),
                child: FutureBuilder(
                  future: smallOf(x),
                  builder: (_, now) =>
                      RawImage(image: now.data, fit: BoxFit.contain),
                ),
              ),
            ),
      ])
    else if (mine.isEmpty)
      const EmptyState(
        'sticker',
        'No stickers of your own yet',
        'Make one above. It stays here for all your projects.',
      )
    else ...[
      TileGrid(width: 84, [
        for (final (i, f) in mine.indexed)
          Stack(
            key: ValueKey(f.path),
            children: [
              Tile(
                label: 'My sticker ${i + 1}',
                named: false,
                aspect: 1,
                onTap: removing ? null : () => _add(f, 'Sticker', file: f),
                child: Padding(
                  padding: const EdgeInsets.all(9),
                  child: Image.file(
                    f,
                    cacheWidth: 240,
                    fit: BoxFit.contain,
                    errorBuilder: (_, _, _) => const SizedBox.expand(),
                  ),
                ),
              ),
              if (removing)
                Positioned(
                  right: 0,
                  top: 0,
                  child: IconBtn(
                    'trash',
                    'Delete sticker ${i + 1}',
                    color: C.danger,
                    onTap: () => _remove(f),
                  ),
                ),
            ],
          ),
      ]),
      Btn(
        removing ? 'Done' : 'Delete some',
        icon: removing ? 'check' : 'trash',
        onTap: () => setState(() => removing = !removing),
      ),
    ],
  ]);

  Widget _way(Making how, (String, String, Color) what) {
    final (name, icon, color) = what;
    return Semantics(
      button: true,
      child: Material(
        color: C.raised,
        clipBehavior: ui.Clip.antiAlias,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: const BorderSide(color: C.line),
        ),
        child: InkWell(
          onTap: () => _make(how),
          child: Padding(
            padding: const EdgeInsets.all(10),
            child: Row(
              children: [
                IconTile(icon, color: color, size: 38),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    tr(name),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _chip(String label, String value) {
    final on = pack == value;
    return Semantics(
      button: true,
      selected: on,
      child: Material(
        color: on ? C.accent : C.raised,
        borderRadius: BorderRadius.circular(tall / 2),
        child: InkWell(
          borderRadius: BorderRadius.circular(tall / 2),
          onTap: () => setState(() => pack = value),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Center(
              child: Text(
                tr(label),
                style: TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                  color: on ? C.onAccent : C.text,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

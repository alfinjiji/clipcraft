import 'dart:async';

import 'package:material_ui/material_ui.dart' hide Clip;

import 'maker.dart' show addSticker;
import 'online.dart';
import 'panels.dart' show badge;
import 'search.dart';
import 'session.dart';
import 'stickers.dart';
import 'ui.dart';

/// Opens the search over the editor. It closes once a sticker was chosen.
Future<void> searchStickers(BuildContext context, Session s) =>
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        fullscreenDialog: true,
        builder: (_) => StickerSearch(s),
      ),
    );

/// Stickers of the app and, with a key, of GIPHY. Both follow what is typed.
class StickerSearch extends StatefulWidget {
  const StickerSearch(this.s, {super.key});
  final Session s;
  @override
  State<StickerSearch> createState() => _StickerSearchState();
}

class _StickerSearchState extends State<StickerSearch> {
  final _text = TextEditingController();
  String? key;
  List<Gif> found = [];
  bool busy = false, more = false;
  String error = '';

  /// What is being added, so that a second tap does not add it twice.
  Object? coming;
  Timer? _wait;

  /// Counts searches, so that only the last one is heard.
  int _turn = 0;

  Session get s => widget.s;
  String get words => _text.text.trim();

  /// To begin with.
  static const _ideas = [
    'Love', 'Birthday', 'Christmas', 'Travel', 'Food', //
    'Funny', 'Arrow', 'Frame', 'Party', 'Music',
  ];

  @override
  void initState() {
    super.initState();
    unawaited(_start());
  }

  Future<void> _start() async {
    final k = await s.online.key('giphy');
    if (!mounted || k == null) return;
    key = k;
    unawaited(_search());
  }

  @override
  void dispose() {
    _wait?.cancel();
    _text.dispose();
    super.dispose();
  }

  /// The app's own follow at once, GIPHY when there is a pause: searches there are counted.
  void _typed() {
    _wait?.cancel();
    setState(() {});
    if (key != null) _wait = Timer(typingPause, () => unawaited(_search()));
  }

  void _say(String to) {
    _text.text = to;
    FocusManager.instance.primaryFocus?.unfocus();
    _wait?.cancel();
    setState(() {});
    unawaited(_search());
  }

  Future<void> _search({bool next = false}) async {
    final k = key;
    if (k == null || next && (busy || !more)) return;
    final turn = ++_turn;
    setState(() {
      busy = true;
      error = '';
      if (!next) {
        found = [];
        more = false;
      }
    });
    try {
      final got = await s.online.gifs(
        words,
        k,
        stickers: true,
        from: found.length,
      );
      if (!mounted || turn != _turn) return;
      setState(() {
        final have = {for (final g in found) g.full};
        found = [
          ...found,
          for (final g in got)
            if (have.add(g.full)) g,
        ];
        more = got.isNotEmpty;
        busy = false;
      });
    } on OnlineError catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() {
        error = e.message;
        more = busy = false;
      });
    }
  }

  Future<void> _add(Object what) async {
    if (coming != null) return;
    setState(() => coming = what);
    var done = true;
    if (what is Gif) {
      done = await addGif(s, what, wanted: () => mounted);
    } else if (what is Ready) {
      await addSticker(s, what.name, drawing: what.draw());
    }
    if (!mounted) return;
    done ? Navigator.pop(context) : setState(() => coming = null);
  }

  @override
  Widget build(BuildContext context) {
    final own = words.isEmpty ? const <Ready>[] : matching(words);
    const side = EdgeInsets.symmetric(horizontal: 16);
    return Scaffold(
      body: SafeArea(
        bottom: false,
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 900),
            child: Column(
              children: [
                _bar(),
                Expanded(
                  child: NotificationListener<ScrollNotification>(
                    onNotification: (n) {
                      if (n.metrics.extentAfter < 600) {
                        // Not while the list is being laid out.
                        scheduleMicrotask(() {
                          if (mounted) unawaited(_search(next: true));
                        });
                      }
                      return false;
                    },
                    child: CustomScrollView(
                      keyboardDismissBehavior:
                          ScrollViewKeyboardDismissBehavior.onDrag,
                      slivers: [
                        if (words.isEmpty)
                          SliverPadding(
                            padding: side.copyWith(top: 8),
                            sliver: SliverToBoxAdapter(child: _chips()),
                          ),
                        if (own.isNotEmpty) ...[
                          _title('In the app'),
                          SliverPadding(
                            padding: side,
                            sliver: _grid(own.length, (i) => _own(own[i])),
                          ),
                        ],
                        if (key != null) ...[
                          _title('GIPHY'),
                          SliverPadding(
                            padding: side,
                            sliver: _grid(found.length, (i) => _gif(found[i])),
                          ),
                        ],
                        SliverPadding(
                          padding: side.copyWith(top: 12, bottom: 28),
                          sliver: SliverToBoxAdapter(child: _end(own.isEmpty)),
                        ),
                      ],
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

  Widget _bar() => Padding(
    padding: const EdgeInsets.fromLTRB(16, 10, 6, 6),
    child: Row(
      children: [
        Expanded(
          child: Semantics(
            label: tr('Search stickers'),
            child: TextField(
              controller: _text,
              autofocus: true,
              textInputAction: TextInputAction.search,
              onChanged: (_) => _typed(),
              onSubmitted: (_) {
                _wait?.cancel();
                unawaited(_search());
              },
              style: const TextStyle(fontSize: 15),
              decoration: InputDecoration(
                isDense: true,
                filled: true,
                fillColor: C.raised,
                hintText: tr('Search stickers'),
                hintStyle: const TextStyle(color: C.quiet),
                contentPadding: const EdgeInsets.symmetric(vertical: 13),
                prefixIcon: const Padding(
                  padding: EdgeInsets.symmetric(horizontal: 14),
                  child: Ico('search', color: C.quiet),
                ),
                prefixIconConstraints: const BoxConstraints(),
                suffixIcon: _text.text.isEmpty
                    ? null
                    : IconBtn(
                        'x',
                        'Clear',
                        size: 40,
                        iconSize: 15,
                        onTap: () {
                          _text.clear();
                          _typed();
                        },
                      ),
                suffixIconConstraints: const BoxConstraints(),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                  borderSide: BorderSide.none,
                ),
              ),
            ),
          ),
        ),
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(tr('Cancel'), style: const TextStyle(color: C.text)),
        ),
      ],
    ),
  );

  Widget _chips() => Wrap(
    spacing: 8,
    runSpacing: 8,
    children: [
      for (final x in _ideas)
        Btn(x, height: 38, onTap: () => _say(x.toLowerCase())),
    ],
  );

  Widget _title(String text) => SliverPadding(
    padding: const EdgeInsets.fromLTRB(16, 20, 16, 10),
    sliver: SliverToBoxAdapter(child: Text(tr(text), style: heading)),
  );

  Widget _grid(int n, Widget Function(int) one) => SliverGrid(
    gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
      maxCrossAxisExtent: 98,
      mainAxisSpacing: 14,
      crossAxisSpacing: 14,
    ),
    delegate: SliverChildBuilderDelegate((_, i) => one(i), childCount: n),
  );

  /// On the ground of the page, without a tile, as stickers are.
  Widget _one(Object what, String name, Widget child) => Semantics(
    key: ValueKey(what),
    button: true,
    label: name,
    excludeSemantics: true,
    onTap: () => _add(what),
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () => _add(what),
      child: coming == what
          ? const Center(child: busySign)
          : SizedBox.expand(child: child),
    ),
  );

  Widget _own(Ready x) => _one(
    x,
    x.name,
    FutureBuilder(
      future: smallOf(x),
      builder: (_, now) => RawImage(image: now.data, fit: BoxFit.contain),
    ),
  );

  Widget _gif(Gif g) => _one(
    g,
    g.title.isEmpty ? 'Sticker' : g.title,
    MovingPicture(s.online, g.small),
  );

  Widget _end(bool noneOwn) => Column(
    spacing: 14,
    children: [
      if (error.isNotEmpty)
        EmptyState('sticker', 'That did not work', error)
      else if (busy)
        busySign
      else if (words.isNotEmpty && noneOwn && found.isEmpty)
        const EmptyState(
          'search',
          'Nothing matches.',
          'Try another word, such as a feeling, a day or a thing.',
        ),
      if (key != null) badge('Powered by GIPHY'),
    ],
  );
}

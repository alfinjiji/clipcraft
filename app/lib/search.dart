import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'online.dart';
import 'panels.dart' show badge, column;
import 'platform.dart';
import 'session.dart';
import 'ui.dart';

/// Asks which of the phone's galleries to open, and answers with what was chosen there.
/// Null if another way to choose files is wanted.
Future<List<String>?> chooseFromGallery(BuildContext context, Session s) async {
  final all = await galleries();
  if (all.isEmpty || !context.mounted) return null;
  final chosen = await showModalBottomSheet<(Gallery?, String)>(
    context: context,
    backgroundColor: C.panel,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => GallerySheet(all),
  );
  return switch (chosen) {
    null => const [],
    (null, _) => null,
    (final Gallery g, final String kind) => await pickFrom(g, kind),
  };
}

class GallerySheet extends StatefulWidget {
  const GallerySheet(this.all, {super.key});
  final List<Gallery> all;
  @override
  State<GallerySheet> createState() => _GallerySheetState();
}

class _GallerySheetState extends State<GallerySheet> {
  String kind = 'both';

  @override
  Widget build(BuildContext context) => SafeArea(
    child: ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.75,
      ),
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
        child: column([
          Text(tr('Choose from'), style: heading),
          Seg(
            const {
              'both': 'Videos and photos',
              'video': 'Videos',
              'image': 'Photos',
            },
            kind,
            (v) => setState(() => kind = v),
          ),
          for (final g in widget.all)
            _row(
              g.isSystem ? 'Photo picker of the phone' : g.name,
              g.icon.isEmpty
                  ? const Ico('media', size: 24, color: C.accent)
                  : Image.memory(
                      g.icon,
                      width: 36,
                      height: 36,
                      errorBuilder: (_, _, _) => const Ico('media', size: 24),
                    ),
              () => Navigator.pop(context, (g, kind)),
            ),
          _row(
            'Files',
            const Ico('folder', size: 24, color: C.quiet),
            () => Navigator.pop(context, (null, kind)),
          ),
          if (kind == 'both')
            const Empty(
              'Some galleries show only photos here. Choose “Videos” above to see the videos in them.',
            ),
        ]),
      ),
    ),
  );

  Widget _row(String name, Widget icon, VoidCallback tap) => Semantics(
    button: true,
    label: tr(name),
    excludeSemantics: true,
    onTap: tap,
    child: Material(
      color: C.raised,
      borderRadius: BorderRadius.circular(12),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: tap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          child: Row(
            children: [
              SizedBox.square(dimension: 36, child: Center(child: icon)),
              const SizedBox(width: 14),
              Expanded(
                child: Text(
                  tr(name),
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 15,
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

/// A line to write what is searched for, and a button to do it.
class _SearchLine extends StatelessWidget {
  const _SearchLine(this.words, this.label, this.onChanged, this.onSearch);
  final String words, label;
  final ValueChanged<String> onChanged;
  final VoidCallback onSearch;
  @override
  Widget build(BuildContext context) => Row(
    children: [
      Expanded(
        child: Field(
          words,
          (v) {
            onChanged(v);
            onSearch();
          },
          label: label,
          hint: label,
          onChanged: onChanged,
        ),
      ),
      const SizedBox(width: 8),
      IconBtn(
        'search',
        'Search',
        color: C.accent,
        onTap: () {
          FocusManager.instance.primaryFocus?.unfocus();
          onSearch();
        },
      ),
    ],
  );
}

const _busySign = SizedBox.square(
  dimension: 18,
  child: CircularProgressIndicator(strokeWidth: 2, color: C.accent),
);

/// Takes the free key a site wants, and keeps it.
class KeyForm extends StatefulWidget {
  const KeyForm(
    this.online,
    this.site,
    this.name,
    this.how,
    this.then, {
    super.key,
  });
  final Online online;

  /// As the key is kept, and as people call it.
  final String site, name, how;
  final VoidCallback then;
  @override
  State<KeyForm> createState() => _KeyFormState();
}

class _KeyFormState extends State<KeyForm> {
  String typed = '';
  bool wrong = false;

  Future<void> _save() async {
    FocusManager.instance.primaryFocus?.unfocus();
    final good = await widget.online.setKey(widget.site, typed);
    if (!mounted) return;
    if (good) return widget.then();
    setState(() => wrong = true);
  }

  @override
  Widget build(BuildContext context) => column([
    Empty(widget.how),
    Field(
      typed,
      (v) => typed = v,
      label: widget.name,
      hint: widget.name,
      onChanged: (v) => typed = v,
    ),
    if (wrong) const Empty('That does not look like a key.'),
    Btn('Save the key', icon: 'check', primary: true, onTap: _save),
  ]);
}

/// Keeps the favourites, or says why that failed.
Future<void> _store(Session s, Favourites to) async {
  try {
    await s.online.keepFavourites(to);
  } on FileSystemException {
    s.say('It could not be saved. Is the storage full?');
  }
}

/// Looks for music in a free library and on the phone.
class SongSearch extends StatefulWidget {
  const SongSearch(this.s, {super.key});
  final Session s;
  @override
  State<SongSearch> createState() => _SongSearchState();
}

class _SongSearchState extends State<SongSearch> {
  String where = 'online', words = '', shown = '', error = '';
  List<Song> online = [];
  List<Song>? phone;
  int page = 0;
  bool more = false, busy = false, asked = false;

  /// Counts searches, so that only the last one is heard.
  int _turn = 0;

  /// Whether Jamendo is searched, and whether its key is being asked for.
  bool jamendo = false, keying = false;

  Favourites kept = (songs: <Song>[], gifs: <Gif>[]);

  /// What is being fetched to listen to or to add, and how much is there.
  Uri? wanted;
  double? got;

  Session get s => widget.s;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    final k = await s.online.key('jamendo');
    final mine = await s.online.favourites();
    if (!mounted) return;
    setState(() {
      kept = mine;
      jamendo = k != null;
      keying = false;
      error = '';
    });
  }

  @override
  void dispose() {
    // Nothing that is still coming is wanted any more.
    wanted = null;
    super.dispose();
  }

  Future<void> _search({bool next = false}) async {
    final what = next ? shown : words.trim();
    if (where != 'online' || what.isEmpty || busy && what == shown) return;
    final turn = ++_turn;
    setState(() {
      busy = true;
      error = '';
      shown = what;
      if (!next) {
        online = [];
        page = 0;
        more = false;
      }
    });
    try {
      final (found, rest) = await s.online.songs(what, page + 1);
      if (!mounted || turn != _turn) return;
      setState(() {
        online = [...online, ...found];
        page = page + 1;
        more = rest;
        busy = false;
      });
    } on OnlineError catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() {
        error = e.message;
        busy = false;
      });
    }
  }

  Future<void> _phone() async {
    setState(() {
      where = 'phone';
      _turn++;
      error = '';
      busy = phone == null;
    });
    if (phone != null) return;
    try {
      final all = await phoneSongs();
      if (!mounted) return;
      setState(() {
        busy = false;
        asked = all == null;
        phone = all == null
            ? null
            : [
                for (final (at, title, by, length) in all)
                  Song(
                    title: title,
                    by: by,
                    length: Duration(milliseconds: length),
                    where: at,
                  ),
              ];
      });
    } on FileSystemException catch (e) {
      if (mounted) {
        setState(() {
          error = e.message;
          busy = false;
        });
      }
    }
  }

  /// The song as a file of the app; null if that failed or something else is wanted by now.
  Future<String?> _file(Song x) async {
    if (s.fetched[x.where] case final String have) return have;
    if (wanted == x.where) return null;
    setState(() {
      wanted = x.where;
      got = null;
    });
    try {
      final path = x.where.scheme == 'content'
          ? await takeSong(x.where)
          : await s.online.fetch(
              x.where,
              name: x.title,
              kind: x.kind,
              credit: x.credit,
              wanted: () => wanted == x.where,
              told: (v) {
                if (mounted) setState(() => got = v);
              },
            );
      if (path != null) s.fetched[x.where] = path;
      return wanted == x.where ? path : null;
    } on OnlineError catch (e) {
      s.say(e.message);
    } on FileSystemException catch (e) {
      s.say(e.message);
    } finally {
      if (mounted && wanted == x.where) setState(() => wanted = null);
    }
    return null;
  }

  Future<void> _keep(Song x) async {
    final others = [
      for (final o in kept.songs)
        if (o.where != x.where) o,
    ];
    setState(
      () => kept = (
        songs: others.length < kept.songs.length ? others : [x, ...others],
        gifs: kept.gifs,
      ),
    );
    await _store(s, kept);
  }

  Future<void> _listen(Song x) async {
    final path = await _file(x);
    if (path != null && mounted) s.tryOut(file: path);
  }

  Future<void> _add(Song x) async {
    final path = await _file(x);
    if (path == null || !mounted) return;
    if (s.trial.value != null) s.tryOut(file: s.trial.value);
    s.import([path], at: s.playhead.value);
    if (x.credit != null) {
      s.say('Added. Whom to name for it is under Canvas, Credits.');
    }
  }

  @override
  Widget build(BuildContext context) {
    final look = words.trim().toLowerCase();
    final own = [
      for (final x in phone ?? const <Song>[])
        if (x.title.toLowerCase().contains(look) ||
            x.by.toLowerCase().contains(look))
          x,
    ];
    final list = switch (where) {
      'online' => online,
      'kept' => kept.songs,
      _ => own.take(150).toList(),
    };
    return column([
      if (Platform.isAndroid || kept.songs.isNotEmpty || where == 'kept')
        Seg(
          {
            'online': 'Free songs online',
            if (Platform.isAndroid) 'phone': 'On this phone',
            'kept': 'Favourites',
          },
          where,
          (v) => v == 'phone'
              ? _phone()
              : setState(() {
                  where = v;
                  error = '';
                  // An answer that is still on its way belongs to the other list.
                  _turn++;
                  busy = false;
                }),
        ),
      if (where != 'kept')
        _SearchLine(
          words,
          'Song, artist or mood',
          (v) => setState(() => words = v),
          _search,
        ),
      if (busy) const Center(child: _busySign),
      if (error.isNotEmpty) Empty(error),
      if (error.startsWith('Too many') && !jamendo)
        const Empty(
          'Without a key only about ten searches a day are possible. Choose “Search more often” below.',
        ),
      if (where == 'phone' && asked && !busy)
        const Empty(
          'Allow music for ClipCraft in the phone settings to see the songs here.',
        ),
      if (!busy && error.isEmpty && list.isEmpty)
        if (where == 'kept')
          const Empty('Tap the heart of a song to find it here again.')
        else if (where == 'phone' && phone != null || shown.isNotEmpty)
          const Empty('Nothing matches.')
        else if (where == 'online')
          const Empty(
            'Search for music that is free to use. Only the words you search for are sent. Film and chart songs are not in it; if you have the file, import it or look on this phone.',
          ),
      for (final x in list) _row(x),
      if (where == 'online' && more && !busy)
        Btn('More', icon: 'down', onTap: () => _search(next: true)),
      if (where == 'online')
        if (keying)
          KeyForm(
            s.online,
            'jamendo',
            'Jamendo key',
            'Jamendo lets you search its songs as often as you like with a free key. On devportal.jamendo.com, sign up, add an application, and copy its Client ID here. It stays on this device.',
            _look,
          )
        else
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              badge(jamendo ? 'Music from Jamendo' : 'Music from Openverse'),
              TextButton(
                onPressed: jamendo
                    ? () async {
                        await s.online.setKey('jamendo', null);
                        await _look();
                      }
                    : () => setState(() => keying = true),
                child: Text(
                  tr(jamendo ? 'Forget the key' : 'Search more often'),
                  style: small,
                ),
              ),
            ],
          ),
    ]);
  }

  static String _length(Duration d) =>
      '${d.inMinutes}:${(d.inSeconds % 60).toString().padLeft(2, '0')}';

  Widget _row(Song x) {
    final name = x.title.isEmpty ? 'Untitled' : x.title;
    return Container(
      padding: const EdgeInsets.all(4),
      decoration: BoxDecoration(
        color: C.raised,
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        children: [
          if (wanted == x.where)
            // As large as the button, so that the list stays in place.
            SizedBox.square(
              dimension: 36,
              child: Center(
                child: SizedBox.square(
                  dimension: 18,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    value: got,
                    color: C.accent,
                  ),
                ),
              ),
            )
          else
            ValueListenableBuilder(
              valueListenable: s.trial,
              builder: (_, now, _) {
                final on = now != null && now == s.fetched[x.where];
                return IconBtn(
                  on ? 'pause' : 'play',
                  on ? 'Stop $name' : 'Listen to $name',
                  color: on ? C.accent : C.text,
                  onTap: () => _listen(x),
                );
              },
            ),
          const SizedBox(width: 6),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  name,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                Text(
                  [
                    if (x.by.isNotEmpty) x.by,
                    if (x.length > Duration.zero) _length(x.length),
                    ?x.licence,
                  ].join(' · '),
                  overflow: TextOverflow.ellipsis,
                  style: small,
                ),
              ],
            ),
          ),
          IconBtn(
            'heart',
            kept.songs.any((o) => o.where == x.where)
                ? 'Forget $name'
                : 'Keep $name',
            color: kept.songs.any((o) => o.where == x.where)
                ? C.accent
                : C.quiet,
            onTap: () => _keep(x),
          ),
          IconBtn('plus', 'Add $name', onTap: () => _add(x)),
        ],
      ),
    );
  }
}

/// Looks for stickers and GIFs on GIPHY.
class GifSearch extends StatefulWidget {
  const GifSearch(this.s, {super.key});
  final Session s;
  @override
  State<GifSearch> createState() => _GifSearchState();
}

class _GifSearchState extends State<GifSearch> {
  bool ready = false, busy = false, more = false;

  /// `stickers`, `gifs` or `kept`.
  String what = 'stickers';
  Favourites kept = (songs: <Song>[], gifs: <Gif>[]);
  String? key;
  String words = '', error = '';
  List<Gif> found = [];
  Uri? coming;
  int _turn = 0;

  Session get s => widget.s;

  @override
  void initState() {
    super.initState();
    unawaited(_start());
  }

  Future<void> _start() async {
    final k = await s.online.key('giphy');
    final mine = await s.online.favourites();
    if (!mounted) return;
    setState(() {
      kept = mine;
      ready = true;
      key = k;
    });
    if (k != null) unawaited(_search());
  }

  Future<void> _forget() async {
    await s.online.setKey('giphy', null);
    if (mounted) {
      setState(() {
        key = null;
        found = [];
        error = '';
      });
    }
  }

  Future<void> _search({bool next = false}) async {
    final k = key;
    if (k == null || what == 'kept') return;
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
        words.trim(),
        k,
        stickers: what == 'stickers',
        from: found.length,
      );
      if (!mounted || turn != _turn) return;
      setState(() {
        found = [...found, ...got];
        more = got.isNotEmpty;
        busy = false;
      });
    } on OnlineError catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() {
        error = e.message;
        busy = false;
      });
    }
  }

  Future<void> _keep(Gif g) async {
    final others = [
      for (final o in kept.gifs)
        if (o.full != g.full) o,
    ];
    setState(
      () => kept = (
        songs: kept.songs,
        gifs: others.length < kept.gifs.length ? others : [g, ...others],
      ),
    );
    await _store(s, kept);
  }

  Future<void> _add(Gif g) async {
    if (coming != null) return;
    setState(() => coming = g.full);
    try {
      final path =
          s.fetched[g.full] ??
          await s.online.fetch(
            g.full,
            name: g.title.isEmpty ? 'Sticker' : g.title,
            kind: 'gif',
            credit: '“${g.title}”, GIPHY',
            wanted: () => mounted,
          );
      if (path == null || !mounted) return;
      s.fetched[g.full] = path;
      s.import([path], over: true);
    } on OnlineError catch (e) {
      s.say(e.message);
    } finally {
      if (mounted) setState(() => coming = null);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (!ready) return const Center(child: _busySign);
    if (key == null) {
      return KeyForm(
        s.online,
        'giphy',
        'GIPHY key',
        'Moving stickers and GIFs come from GIPHY, which needs a free key once. On developers.giphy.com, log in, choose “Create an API Key”, then “API”, and copy the key here. It stays on this device.',
        _start,
      );
    }
    final shown = what == 'kept' ? kept.gifs : found;
    return column([
      Seg(
        const {'stickers': 'Stickers', 'gifs': 'GIFs', 'kept': 'Favourites'},
        what,
        (v) {
          setState(() {
            what = v;
            error = '';
            // An answer that is still on its way belongs to the other list.
            _turn++;
            busy = false;
          });
          unawaited(_search());
        },
      ),
      if (what != 'kept')
        _SearchLine(
          words,
          'Search GIPHY',
          (v) => words = v,
          () => unawaited(_search()),
        ),
      if (error.isNotEmpty) Empty(error),
      if (!busy && error.isEmpty && shown.isEmpty)
        Empty(
          what == 'kept'
              ? 'Tap the heart of a sticker to find it here again.'
              : 'Nothing matches.',
        ),
      TileGrid(width: 100, [
        for (final (i, g) in shown.indexed)
          Stack(
            key: ValueKey((i, g.small)),
            children: [
              Tile(
                label: g.title.isEmpty ? 'Sticker' : g.title,
                named: false,
                aspect: 1,
                onTap: () => _add(g),
                child: coming == g.full
                    ? const Center(child: _busySign)
                    : MovingPicture(s.online, g.small),
              ),
              Positioned(
                right: 0,
                top: 0,
                child: IconBtn(
                  'heart',
                  kept.gifs.any((o) => o.full == g.full)
                      ? 'Forget it'
                      : 'Keep it',
                  iconSize: 16,
                  color: kept.gifs.any((o) => o.full == g.full)
                      ? C.accent
                      : C.quiet,
                  onTap: () => _keep(g),
                ),
              ),
            ],
          ),
      ]),
      if (busy) const Center(child: _busySign),
      if (more && !busy && what != 'kept')
        Btn('More', icon: 'down', onTap: () => unawaited(_search(next: true))),
      Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          badge('Powered by GIPHY'),
          TextButton(
            onPressed: _forget,
            child: Text(tr('Forget the key'), style: small),
          ),
        ],
      ),
    ]);
  }
}

/// A small GIF from the internet.
class MovingPicture extends StatefulWidget {
  const MovingPicture(this.online, this.from, {super.key});
  final Online online;
  final Uri from;
  @override
  State<MovingPicture> createState() => _MovingPictureState();
}

class _MovingPictureState extends State<MovingPicture> {
  Uint8List? bytes;

  @override
  void initState() {
    super.initState();
    widget.online.bytes(widget.from).then(
      (b) {
        if (mounted) setState(() => bytes = b);
      },
      // Only this picture stays empty; it can still be added.
      onError: (_) {},
    );
  }

  @override
  Widget build(BuildContext context) => bytes == null
      ? const SizedBox.expand()
      : Image.memory(
          bytes!,
          fit: BoxFit.contain,
          gaplessPlayback: true,
          errorBuilder: (_, _, _) => const SizedBox.expand(),
        );
}

/// Whom to name for what is in the film.
class Credits extends StatelessWidget {
  const Credits(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) {
    final all = creditsOf(s);
    if (all.isEmpty) return const SizedBox();
    return column([
      const Label('Credits'),
      const Empty(
        'Name these when you show the film to others, for example under the video.',
      ),
      for (final x in all)
        SelectableText(x, style: const TextStyle(fontSize: 13, height: 1.5)),
      Btn(
        'Copy the credits',
        icon: 'copy',
        onTap: () {
          unawaited(Clipboard.setData(ClipboardData(text: all.join('\n'))));
          s.say('Copied');
        },
      ),
    ]);
  }
}

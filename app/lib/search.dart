import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui show Clip;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'online.dart';
import 'panels.dart' show badge, column;
import 'platform.dart';
import 'session.dart';
import 'ui.dart';

/// Asks which of the phone's galleries to open, and answers with what was chosen there.
/// Null if another way to choose files is wanted.
Future<List<String>?> chooseFromApps(
  BuildContext context, {
  String kind = 'both',
}) async {
  final all = await galleries();
  if (all.isEmpty || !context.mounted) return null;
  final chosen = await showModalBottomSheet<(Gallery?, String)>(
    context: context,
    backgroundColor: C.panel,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => GallerySheet(all, kind: kind),
  );
  return switch (chosen) {
    null => const [],
    (null, _) => null,
    (final Gallery g, final String kind) => await pickFrom(g, kind),
  };
}

class GallerySheet extends StatefulWidget {
  const GallerySheet(this.all, {super.key, this.kind = 'both'});
  final List<Gallery> all;
  final String kind;
  @override
  State<GallerySheet> createState() => _GallerySheetState();
}

class _GallerySheetState extends State<GallerySheet> {
  late String kind = widget.kind;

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
          const Empty(
            'Some of these apps let you choose only one file at a time. ClipCraft’s own grid always takes several.',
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
          onChanged,
          onEnter: onSearch,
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

const busySign = SizedBox.square(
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

  /// What the songs shown are searched for by, if not by the words: `mood` or `link`.
  String by = 'words';

  /// What is said above the songs that are shown.
  String named = '';

  /// The video on YouTube they are like.
  String? like;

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

  Future<void> _search({bool next = false, String? mood}) async {
    final what = next ? shown : mood ?? words.trim();
    if (where != 'online' || what.isEmpty || busy && what == shown) return;
    final turn = ++_turn;
    setState(() {
      busy = true;
      error = '';
      shown = what;
      if (!next) {
        by = mood != null
            ? 'mood'
            : Online.isLink(what)
            ? 'link'
            : 'words';
        named = switch (by) {
          'mood' => moods.keys.firstWhere((m) => moods[m] == mood),
          'link' => 'From your link',
          _ => 'Songs found',
        };
        like = null;
        online = [];
        page = 0;
        more = false;
      }
    });
    try {
      final List<Song> found;
      var rest = false;
      if (by == 'link') {
        final r = await s.online.link(what);
        found = r.songs;
        if (r.similar && mounted && turn == _turn) like = r.name;
      } else {
        (found, rest) = await (by == 'mood'
            ? s.online.mood(what, page + 1)
            : s.online.songs(what, page + 1));
      }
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

  /// Back to the moods.
  void _clear() => setState(() {
    _turn++;
    words = shown = error = '';
    like = null;
    online = [];
    more = busy = false;
  });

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
    final start = where == 'online' && shown.isEmpty;
    return column([
      Seg(
        {
          'online': 'Free songs',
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
          where == 'online' ? 'Search songs or paste a link' : 'Search songs',
          (v) => setState(() => words = v),
          _search,
        ),
      if (start) ...[
        const Label('Moods'),
        TileGrid(width: 150, most: 6, [
          for (final (i, m) in moods.entries.indexed)
            _Mood(m.key, i, () => _search(mood: m.value)),
        ]),
        const Empty(
          'All of these songs are free to use. Links work from Openverse, Jamendo, Freesound and Wikimedia Commons; for a YouTube link you get free songs like it.',
        ),
      ] else if (where == 'online')
        Row(
          children: [
            IconBtn('back', 'Back to the moods', onTap: _clear),
            const SizedBox(width: 4),
            Expanded(child: Text(tr(named), style: heading)),
          ],
        ),
      if (like != null)
        _Note(
          'Similar to “$like”',
          'YouTube does not allow taking the sound of its videos. These songs are free to use instead.',
        ),
      if (busy)
        const Padding(
          padding: EdgeInsets.symmetric(vertical: 20),
          child: Center(child: busySign),
        ),
      if (error.isNotEmpty) _Note('That did not work', error),
      if (error.startsWith('Too many') && !jamendo)
        const Empty(
          'Without a key only about ten searches a day are possible. Choose “Search more often” below.',
        ),
      if (where == 'phone' && asked && !busy)
        const EmptyState(
          'lock',
          'Your songs are hidden',
          'Allow music for ClipCraft in the phone settings to see the songs here.',
        ),
      if (!busy && error.isEmpty && list.isEmpty)
        if (where == 'kept')
          const EmptyState(
            'heart',
            'No favourites yet',
            'Tap the heart of a song to find it here again.',
          )
        else if (where == 'phone' && phone != null || shown.isNotEmpty)
          const EmptyState(
            'search',
            'Nothing matches.',
            'Try fewer or other words, such as a mood or an instrument.',
          ),
      if (list.isNotEmpty)
        RowGroup([for (final x in list) _row(x)], color: C.raised, indent: 60),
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
              if (!s.online.hasBuilt('jamendo'))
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
    final loved = kept.songs.any((o) => o.where == x.where);
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 7, 4, 7),
      child: Row(
        children: [
          // As large while it comes, so that the list stays in place.
          Container(
            width: 40,
            height: 40,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: C.accent.withValues(alpha: 0.13),
              borderRadius: BorderRadius.circular(12),
            ),
            child: wanted == x.where
                ? SizedBox.square(
                    dimension: 18,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      value: got,
                      color: C.accent,
                    ),
                  )
                : ValueListenableBuilder(
                    valueListenable: s.trial,
                    builder: (_, now, _) {
                      final on = now != null && now == s.fetched[x.where];
                      return IconBtn(
                        on ? 'pause' : 'play',
                        on ? 'Stop $name' : 'Listen to $name',
                        size: 40,
                        color: C.accent,
                        onTap: () => _listen(x),
                      );
                    },
                  ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  name,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 14,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  [
                    if (x.length > Duration.zero) _length(x.length),
                    if (x.by.isNotEmpty) x.by,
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
            loved ? 'Forget $name' : 'Keep $name',
            size: tall,
            color: loved ? C.accent : C.quiet,
            onTap: () => _keep(x),
          ),
          IconBtn('plus', 'Add $name', size: tall, onTap: () => _add(x)),
        ],
      ),
    );
  }
}

/// A card that leads to the songs of a mood.
class _Mood extends StatelessWidget {
  const _Mood(this.name, this.i, this.onTap);
  final String name;
  final int i;
  final VoidCallback onTap;

  static const _colours = [
    Color(0xFFD99A3D), Color(0xFF4F9DA8), Color(0xFF4F78A8), //
    Color(0xFF8E68B4), Color(0xFF6B7285), Color(0xFFB0507E),
    Color(0xFFC05B5B), Color(0xFFC7743A), Color(0xFF52689E),
    Color(0xFF4B8F5A), Color(0xFFA89A3A), Color(0xFFA85CA8),
  ];

  @override
  Widget build(BuildContext context) {
    final c = _colours[i % _colours.length];
    return Semantics(
      button: true,
      label: tr(name),
      excludeSemantics: true,
      onTap: onTap,
      child: Material(
        clipBehavior: ui.Clip.antiAlias,
        borderRadius: BorderRadius.circular(14),
        color: C.raised,
        child: Ink(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                Color.lerp(c, C.ink, 0.25)!,
                Color.lerp(c, C.ink, 0.65)!,
              ],
            ),
          ),
          child: InkWell(
            onTap: onTap,
            child: SizedBox(
              height: 58,
              child: Row(
                children: [
                  const SizedBox(width: 14),
                  Expanded(
                    child: Text(
                      tr(name),
                      overflow: TextOverflow.ellipsis,
                      style: heading.copyWith(fontSize: 14.5),
                    ),
                  ),
                  Ico(
                    'audio',
                    size: 20,
                    color: Colors.white.withValues(alpha: 0.35),
                  ),
                  const SizedBox(width: 12),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Something to know about what is shown.
class _Note extends StatelessWidget {
  const _Note(this.title, this.about);
  final String title, about;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(14),
    decoration: BoxDecoration(
      color: C.raised,
      borderRadius: BorderRadius.circular(14),
      border: Border.all(color: C.line),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          tr(title),
          style: const TextStyle(fontSize: 13.5, fontWeight: FontWeight.w600),
        ),
        const SizedBox(height: 4),
        Text(tr(about), style: small.copyWith(height: 1.45)),
      ],
    ),
  );
}

/// How long nothing is typed before a site is asked.
const typingPause = Duration(milliseconds: 350);

/// Fetches a sticker or GIF and puts it over the film. False if that failed.
Future<bool> addGif(Session s, Gif g, {required bool Function() wanted}) async {
  try {
    final path =
        s.fetched[g.full] ??
        await s.online.fetch(
          g.full,
          name: g.title.isEmpty ? 'Sticker' : g.title,
          kind: 'gif',
          credit: '“${g.title}”, GIPHY',
          wanted: wanted,
        );
    if (path == null || !wanted()) return false;
    s.fetched[g.full] = path;
    s.import([path], over: true);
    return true;
  } on OnlineError catch (e) {
    s.say(e.message);
  } on FileSystemException {
    s.say('It could not be saved. Is the storage full?');
  }
  return false;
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
  Timer? _wait;

  @override
  void dispose() {
    _wait?.cancel();
    super.dispose();
  }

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
    await addGif(s, g, wanted: () => mounted);
    if (mounted) setState(() => coming = null);
  }

  @override
  Widget build(BuildContext context) {
    if (!ready) return const Center(child: busySign);
    if (key == null) {
      return const EmptyState(
        'sticker',
        'GIPHY is not available',
        'Choose “Stickers” above for those that come with the app.',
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
          (v) {
            words = v;
            _wait?.cancel();
            _wait = Timer(typingPause, () => unawaited(_search()));
          },
          () {
            _wait?.cancel();
            unawaited(_search());
          },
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
                    ? const Center(child: busySign)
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
      if (busy) const Center(child: busySign),
      if (more && !busy && what != 'kept')
        Btn('More', icon: 'down', onTap: () => unawaited(_search(next: true))),
      Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          badge('Powered by GIPHY'),
          if (!s.online.hasBuilt('giphy'))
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

  /// Those seen last, as scrolling makes and unmakes these.
  static final _seen = <(Online, Uri), Future<Uint8List>>{};
  static const _most = 120;

  Future<Uint8List> _get() {
    final id = (widget.online, widget.from);
    final it = _seen.remove(id) ?? widget.online.bytes(widget.from);
    _seen[id] = it;
    if (_seen.length > _most) _seen.remove(_seen.keys.first);
    // What failed is asked for again next time.
    it.then<void>((_) {}, onError: (_) => _seen.remove(id));
    return it;
  }

  @override
  void initState() {
    super.initState();
    _get().then(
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

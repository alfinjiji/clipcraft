import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart' hide Clip;

import 'platform.dart';
import 'search.dart' show chooseFromApps;
import 'session.dart' show flicks, short;
import 'ui.dart';

/// As many as are taken at once.
const mostPictures = 100;

/// Lets the person choose videos and photos of the phone in a grid of the app's own, where several
/// can always be chosen. [kind] is `both`, `video` or `image`. Answers with nothing if they went
/// back, and null if they want to look among other files.
Future<List<String>?> pickPictures(
  BuildContext context, {
  String kind = 'both',
  bool single = false,
}) => Navigator.of(context)
    .push<List<String>?>(
      MaterialPageRoute(
        fullscreenDialog: true,
        builder: (_) => PicturePage(phonePictures!, kind: kind, single: single),
      ),
    )
    .then(
      (all) => all == null
          ? const []
          : all.length == 1 && all[0] == _files
          ? null
          : all,
    );

/// Stands for "show me files instead"; no path begins like this.
const _files = '\u0000files';

class PicturePage extends StatefulWidget {
  const PicturePage(
    this.from, {
    super.key,
    this.kind = 'both',
    this.single = false,
  });
  final PhonePictures from;
  final String kind;
  final bool single;
  @override
  State<PicturePage> createState() => _PicturePageState();
}

class _PicturePageState extends State<PicturePage> with WidgetsBindingObserver {
  Access? access;
  List<Picture>? all;
  late String kind = widget.kind;
  String album = '', problem = '';
  bool taking = false, refused = false;

  /// In the order they were chosen, which is the order they are added in.
  final chosen = <Picture>[];
  late final _small = _Small(widget.from);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_look(ask: true));
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// The person may have allowed it in the phone's settings, or taken new photos.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed && access != null && !taking) {
      unawaited(_look());
    }
  }

  Future<void> _look({bool ask = false}) async {
    try {
      final may = await widget.from.access(ask: ask);
      final found = may == Access.none
          ? const <Picture>[]
          : await widget.from.list();
      if (!mounted) return;
      setState(() {
        refused = refused || ask && may == Access.none;
        access = may;
        all = found;
        problem = '';
        final there = {for (final x in found) x.at};
        chosen.removeWhere((x) => !there.contains(x.at));
      });
    } on FileSystemException catch (e) {
      if (!mounted) return;
      setState(() {
        access ??= Access.none;
        all ??= const [];
        problem = e.message;
      });
    }
  }

  Future<void> _tap(Picture x) async {
    if (taking) return;
    if (widget.single) return _take([x]);
    setState(() {
      if (!chosen.remove(x) && chosen.length < mostPictures) chosen.add(x);
    });
  }

  Future<void> _take(List<Picture> what) async {
    if (taking || what.isEmpty) return;
    setState(() {
      taking = true;
      problem = '';
    });
    try {
      final files = await widget.from.take([for (final x in what) x.at]);
      if (!mounted) return;
      // Nothing came: the person stopped the copying, and may choose again.
      if (files.isNotEmpty) return Navigator.pop(context, files);
    } on FileSystemException catch (e) {
      if (mounted) problem = e.message;
    }
    if (mounted) setState(() => taking = false);
  }

  /// Other galleries, cloud apps and files.
  Future<void> _others() async {
    try {
      final files = await chooseFromApps(context, kind: kind);
      if (!mounted) return;
      if (files == null) return Navigator.pop(context, const [_files]);
      if (files.isNotEmpty) Navigator.pop(context, files);
    } on FileSystemException catch (e) {
      if (mounted) setState(() => problem = e.message);
    }
  }

  bool _fits(Picture x) => kind == 'both' || x.isFilm == (kind == 'video');

  @override
  Widget build(BuildContext context) {
    final shown = [
      for (final x in all ?? const <Picture>[])
        if (_fits(x) && (album.isEmpty || x.album == album)) x,
    ];
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            _bar(),
            if (widget.kind == 'both')
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 0, 12, 10),
                child: Seg(
                  const {'both': 'All', 'video': 'Videos', 'image': 'Photos'},
                  kind,
                  (v) => setState(() => kind = v),
                ),
              ),
            if (access == Access.some) _onlySome(),
            if (problem.isNotEmpty)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
                child: Text(
                  tr(problem),
                  style: const TextStyle(fontSize: 13, color: C.danger),
                ),
              ),
            Expanded(
              child: all == null
                  ? const Center(
                      child: CircularProgressIndicator(color: C.accent),
                    )
                  : access == Access.none
                  ? _ask()
                  : shown.isEmpty
                  ? const Center(
                      child: EmptyState(
                        'media',
                        'Nothing here',
                        'There are no videos or photos of this kind on the phone.',
                      ),
                    )
                  : _grid(shown),
            ),
            if (!widget.single && access != Access.none) _chosen(),
          ],
        ),
      ),
    );
  }

  Widget _bar() {
    final albums = <String, int>{};
    for (final x in all ?? const <Picture>[]) {
      if (x.album.isNotEmpty && _fits(x)) {
        albums[x.album] = (albums[x.album] ?? 0) + 1;
      }
    }
    return SizedBox(
      height: 60,
      child: Row(
        children: [
          const SizedBox(width: 6),
          IconBtn('x', 'Close', size: 44, onTap: () => Navigator.pop(context)),
          Expanded(
            child: Center(
              child: PopupMenuButton<String>(
                tooltip: tr('Albums'),
                initialValue: album,
                enabled: albums.isNotEmpty,
                constraints: const BoxConstraints(
                  maxHeight: 420,
                  minWidth: 220,
                ),
                onSelected: (v) => setState(() => album = v),
                itemBuilder: (_) => [
                  PopupMenuItem(value: '', child: Text(tr('Recent'))),
                  for (final e in albums.entries)
                    PopupMenuItem(
                      value: e.key,
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(e.key, overflow: TextOverflow.ellipsis),
                          ),
                          const SizedBox(width: 12),
                          Text('${e.value}', style: small),
                        ],
                      ),
                    ),
                ],
                child: Padding(
                  padding: const EdgeInsets.all(10),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Flexible(
                        child: Text(
                          album.isEmpty ? tr('Recent') : album,
                          overflow: TextOverflow.ellipsis,
                          style: heading.copyWith(fontSize: 17),
                        ),
                      ),
                      if (albums.isNotEmpty) ...[
                        const SizedBox(width: 4),
                        const Ico('down', size: 16, color: C.quiet),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
          TextButton(
            onPressed: taking ? null : _others,
            child: Text(
              tr('Other apps'),
              style: const TextStyle(fontSize: 13, color: C.accent),
            ),
          ),
          const SizedBox(width: 6),
        ],
      ),
    );
  }

  Widget _onlySome() => Container(
    color: C.panel,
    padding: const EdgeInsets.fromLTRB(16, 6, 8, 6),
    child: Row(
      children: [
        Expanded(
          child: Text(
            tr('You let ClipCraft see only some videos and photos.'),
            style: small.copyWith(height: 1.4),
          ),
        ),
        TextButton(
          onPressed: () => _look(ask: true),
          child: Text(
            tr('Change'),
            style: const TextStyle(fontSize: 13, color: C.accent),
          ),
        ),
      ],
    ),
  );

  Widget _ask() => Center(
    child: SingleChildScrollView(
      child: EmptyState(
        'media',
        'Show your videos and photos here',
        refused
            ? 'The phone did not allow it. In its settings for ClipCraft, open Permissions and allow photos and videos.'
            : 'Allow it once, and you can choose as many as you like at the same time. They never leave this device.',
        action: Column(
          spacing: 10,
          children: [
            if (refused)
              Btn(
                'Open the phone settings',
                primary: true,
                onTap: widget.from.openSettings,
              )
            else
              Btn('Allow', primary: true, onTap: () => _look(ask: true)),
            Btn('Choose from another app', onTap: _others),
          ],
        ),
      ),
    ),
  );

  Widget _grid(List<Picture> shown) => LayoutBuilder(
    builder: (context, box) {
      final n = (box.maxWidth / 118).round().clamp(3, 8);
      final side = (box.maxWidth / n * MediaQuery.devicePixelRatioOf(context))
          .round();
      return GridView.builder(
        key: PageStorageKey((kind, album)),
        padding: const EdgeInsets.fromLTRB(2, 0, 2, 12),
        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
          crossAxisCount: n,
          mainAxisSpacing: 2,
          crossAxisSpacing: 2,
        ),
        itemCount: shown.length,
        itemBuilder: (_, i) => _cell(shown[i], side.clamp(120, 400)),
      );
    },
  );

  Widget _cell(Picture x, int side) {
    final place = chosen.indexOf(x), on = place >= 0;
    return Semantics(
      key: ValueKey(x.at),
      button: true,
      selected: on,
      label: '${tr(x.isFilm ? 'Video' : 'Photo')} ${x.name}',
      excludeSemantics: true,
      onTap: () => _tap(x),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => _tap(x),
        child: Stack(
          fit: StackFit.expand,
          children: [
            ColoredBox(color: C.raised, child: _Thumb(_small, x.at, side)),
            if (on)
              DecoratedBox(
                decoration: BoxDecoration(
                  color: C.accent.withValues(alpha: 0.18),
                  border: Border.all(color: C.accent, width: 3),
                ),
              ),
            if (x.isFilm)
              Positioned(left: 6, bottom: 6, child: _length(x.length)),
            if (!widget.single)
              Positioned(
                right: 6,
                top: 6,
                child: Container(
                  constraints: const BoxConstraints(
                    minWidth: 24,
                    minHeight: 24,
                  ),
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: on ? C.accent : const Color(0x66111318),
                    shape: BoxShape.circle,
                    border: on ? null : Border.all(color: C.text, width: 1.5),
                  ),
                  child: on
                      ? Text(
                          '${place + 1}',
                          style: const TextStyle(
                            fontSize: 12,
                            fontWeight: FontWeight.w700,
                            color: C.onAccent,
                          ),
                        )
                      : null,
                ),
              ),
          ],
        ),
      ),
    );
  }

  static Widget _length(int ms) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
    decoration: BoxDecoration(
      color: const Color(0xD9111318),
      borderRadius: BorderRadius.circular(5),
    ),
    child: Text(
      short(ms * (flicks ~/ 1000)),
      style: const TextStyle(fontSize: 11, fontWeight: FontWeight.w600),
    ),
  );

  Widget _chosen() => Container(
    decoration: const BoxDecoration(
      color: C.panel,
      border: Border(top: BorderSide(color: C.line)),
    ),
    padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
    child: Row(
      children: [
        Expanded(
          child: chosen.isEmpty
              ? Text(
                  tr('Tap everything you want, in the order it should play.'),
                  style: small.copyWith(fontSize: 13, height: 1.4),
                )
              : SizedBox(
                  height: 48,
                  child: ListView.separated(
                    scrollDirection: Axis.horizontal,
                    itemCount: chosen.length,
                    separatorBuilder: (_, _) => const SizedBox(width: 6),
                    itemBuilder: (_, i) => Semantics(
                      button: true,
                      label: tr('Take out ${i + 1}'),
                      excludeSemantics: true,
                      child: GestureDetector(
                        onTap: () => _tap(chosen[i]),
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(8),
                          child: SizedBox.square(
                            dimension: 48,
                            child: _Thumb(_small, chosen[i].at, 160),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
        ),
        const SizedBox(width: 12),
        Btn(
          chosen.isEmpty ? 'Add' : 'Add ${chosen.length}',
          primary: true,
          height: 48,
          side: 22,
          onTap: chosen.isEmpty || taking ? null : () => _take([...chosen]),
        ),
      ],
    ),
  );
}

/// Keeps the small pictures that were seen last.
class _Small {
  _Small(this.from);
  final PhonePictures from;
  static const _most = 400;
  final _have = <(String, int), Future<Uint8List?>>{};

  Future<Uint8List?> of(String at, int side) {
    final key = (at, side);
    final it = _have.remove(key) ?? from.small(at, side);
    _have[key] = it;
    if (_have.length > _most) _have.remove(_have.keys.first);
    return it;
  }
}

class _Thumb extends StatefulWidget {
  const _Thumb(this.all, this.at, this.side);
  final _Small all;
  final String at;
  final int side;
  @override
  State<_Thumb> createState() => _ThumbState();
}

class _ThumbState extends State<_Thumb> {
  Uint8List? bytes;
  bool none = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(_Thumb old) {
    super.didUpdateWidget(old);
    if (old.at != widget.at) {
      bytes = null;
      none = false;
      _load();
    }
  }

  void _load() {
    final at = widget.at;
    widget.all
        .of(at, widget.side)
        .then(
          (b) {
            if (mounted && at == widget.at) {
              setState(() {
                bytes = b;
                none = b == null;
              });
            }
          },
          onError: (_) {
            if (mounted) setState(() => none = true);
          },
        );
  }

  @override
  Widget build(BuildContext context) => bytes == null
      ? none
            ? const Center(child: Ico('media', size: 22, color: C.quiet))
            : const SizedBox.expand()
      : Image.memory(
          bytes!,
          fit: BoxFit.cover,
          width: double.infinity,
          height: double.infinity,
          gaplessPlayback: true,
          excludeFromSemantics: true,
          errorBuilder: (_, _, _) => const SizedBox.expand(),
        );
}

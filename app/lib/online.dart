import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';

import 'package:path/path.dart' as p;

import 'platform.dart';

class OnlineError implements Exception {
  const OnlineError(this.message);
  final String message;
  @override
  String toString() => message;
}

/// A piece of music, on the phone or in a free library.
class Song {
  const Song({
    required this.title,
    required this.by,
    required this.length,
    required this.where,
    this.kind = 'mp3',
    this.licence,
    this.credit,
  });
  final String title, by, kind;
  final Duration length;

  /// Where it can be fetched: https, or the phone's own `content`.
  final Uri where;

  /// Null for the phone's own.
  final String? licence, credit;

  Map<String, Object?> get kept => {
    'title': title,
    'by': by,
    'ms': length.inMilliseconds,
    'where': '$where',
    'kind': kind,
    'licence': licence,
    'credit': credit,
  };
}

/// A picture that moves, from GIPHY.
class Gif {
  const Gif(this.title, this.small, this.full);
  final String title;
  final Uri small, full;

  Map<String, Object?> get kept => {
    'title': title,
    'small': '$small',
    'full': '$full',
  };
}

/// Songs, stickers and GIFs the person wants to find again.
typedef Favourites = ({List<Song> songs, List<Gif> gifs});

/// Searches free music (Openverse, or Jamendo with a key) and GIFs (GIPHY), and downloads what is chosen. Together with
/// `update.dart` this is all that connects to anything, and only when the person asks for it.
/// Only the words searched for are sent.
class Online {
  Online({
    this.openverse = 'https://api.openverse.org',
    this.giphy = 'https://api.giphy.com',
    this.jamendo = 'https://api.jamendo.com',
    this.trusts = _trusts,
    Future<String> Function()? home,
  }) : _home = home ?? (() async => (await folders()).$1);

  final String openverse, giphy, jamendo;
  final bool Function(Uri) trusts;

  /// The folder that has `media` in it.
  final Future<String> Function() _home;

  /// A song of an hour, and no more than a phone can spare.
  static const largest = 200 << 20;
  static const _sites = [
    'openverse.org',
    'giphy.com',
    'jamendo.com',
    'freesound.org',
    'wikimedia.org',
  ];

  static bool _trusts(Uri u) =>
      u.scheme == 'https' &&
      u.port == 443 &&
      u.userInfo.isEmpty &&
      _sites.any((s) => u.host == s || u.host.endsWith('.$s'));

  final HttpClient _client = HttpClient()
    ..userAgent = 'ClipCraft'
    ..maxConnectionsPerHost = 6
    ..connectionTimeout = const Duration(seconds: 15);

  Future<T> _try<T>(Future<T> Function() work) async {
    try {
      return await work();
    } on OnlineError {
      rethrow;
    } on HandshakeException {
      throw const OnlineError('No secure connection could be made.');
    } on FileSystemException {
      throw const OnlineError('It could not be saved. Is the storage full?');
    } on IOException {
      throw const OnlineError(
        'Could not connect. Check the internet connection and try again.',
      );
    } on TimeoutException {
      throw const OnlineError(
        'Could not connect. Check the internet connection and try again.',
      );
    } on FormatException {
      throw const OnlineError('The site answered with something unexpected.');
    } on TypeError {
      // It is JSON, but of another shape.
      throw const OnlineError('The site answered with something unexpected.');
    }
  }

  Future<HttpClientResponse> _open(Uri from) async {
    var at = from;
    for (var i = 0; i < 6; i++) {
      if (!trusts(at)) {
        throw const OnlineError('That leads to an unknown site. Stopped.');
      }
      final asked = await _client.getUrl(at);
      asked.followRedirects = false;
      final r = await asked.close().timeout(const Duration(seconds: 30));
      final to = r.headers.value(HttpHeaders.locationHeader);
      if (r.isRedirect && to != null) {
        await r.drain<void>();
        at = at.resolve(to);
        continue;
      }
      if (r.statusCode == HttpStatus.ok) return r;
      unawaited(r.drain<void>().catchError((_) {}));
      throw OnlineError(switch (r.statusCode) {
        401 || 403 => 'The site refused. Is the key right?',
        429 => 'Too many searches for now. Try again later.',
        _ => 'The site has a problem (${r.statusCode}). Try again later.',
      });
    }
    throw const OnlineError('The site answered with something unexpected.');
  }

  Stream<List<int>> _limited(HttpClientResponse r, int most) async* {
    var had = 0;
    await for (final part in r.timeout(const Duration(seconds: 30))) {
      had += part.length;
      if (had > most) throw const OnlineError('That file is too large.');
      yield part;
    }
  }

  /// A small file, kept in memory.
  Future<Uint8List> bytes(Uri from, {int most = 3 << 20}) => _try(() async {
    final all = BytesBuilder(copy: false);
    await _limited(await _open(from), most).forEach(all.add);
    return all.takeBytes();
  });

  Future<Map<String, dynamic>> _json(Uri from) async {
    final read = jsonDecode(
      utf8.decode(await bytes(from, most: 8 << 20), allowMalformed: true),
    );
    if (read is Map<String, dynamic>) return read;
    throw const FormatException();
  }

  /// Free music that may be changed and used in films. [page] begins at 1. Openverse allows
  /// few searches a day without an account, so whoever has a Jamendo key searches there.
  Future<(List<Song>, bool)> songs(String words, int page) => _try(() async {
    if (await key('jamendo') case final String k) {
      return _jamendo(words, page, k);
    }
    final r = await _json(
      Uri.parse('$openverse/v1/audio/').replace(
        queryParameters: {
          'q': words,
          'page': '$page',
          'page_size': '20',
          'category': 'music',
          // Putting music under a film changes it, in the eyes of these licences.
          'license_type': 'modification',
          'source': 'jamendo,wikimedia_audio,freesound',
        },
      ),
    );
    return (songsOf(r), (r['page_count'] as num? ?? 0) > page);
  });

  Future<(List<Song>, bool)> _jamendo(
    String words,
    int page,
    String key,
  ) async {
    const many = 30;
    final r = await _json(
      Uri.parse('$jamendo/v3.0/tracks/').replace(
        queryParameters: {
          'client_id': key,
          'format': 'json',
          'limit': '$many',
          'offset': '${(page - 1) * many}',
          'search': words,
          'type': 'single albumtrack',
          'ccnd': 'false',
          'audiodlformat': 'mp32',
        },
      ),
    );
    switch (r['headers']) {
      case {'code': 0}:
        break;
      case {'code': 5 || 11}:
        throw const OnlineError('The site refused. Is the key right?');
      case {'code': 6}:
        throw const OnlineError('Too many searches for now. Try again later.');
      default:
        throw const FormatException();
    }
    final all = r['results'] as List? ?? const [];
    return (jamendoSongs(all), all.length == many);
  }

  /// Only what the artist lets others download, and what may be changed.
  List<Song> jamendoSongs(List<dynamic> all) => [
    for (final x in all)
      if (x case {
        'name': final String title,
        'audiodownload': final String url,
        'audiodownload_allowed': true,
        'license_ccurl': final String terms,
      })
        if ((
              Uri.tryParse(url),
              RegExp(r'creativecommons\.org/licenses/([a-z-]+)/([\d.]+)')
                  .firstMatch(terms),
            )
            case (final Uri at, final RegExpMatch m)
            when trusts(at) && !m[1]!.contains('nd'))
          Song(
            title: _line(title, 120),
            by: _line(x['artist_name'] ?? '', 80),
            length: Duration(
              seconds: switch (x['duration']) {
                final num v when v.isFinite => v.toInt().clamp(0, 1 << 30),
                _ => 0,
              },
            ),
            where: at,
            licence: licence(m[1]!, m[2]!),
            credit: _line(
              '"$title" by ${x['artist_name'] ?? ''}, ${licence(m[1]!, m[2]!)}, ${x['shareurl'] ?? 'jamendo.com'}',
              450,
            ),
          ),
  ];

  /// What can be used of an answer. Everything in it is untrusted.
  List<Song> songsOf(Map<String, dynamic> answer) => [
    for (final x in answer['results'] as List? ?? const [])
      if (x case {'url': final String url, 'title': final Object title})
        if (Uri.tryParse(url) case final Uri at when trusts(at))
          Song(
            title: _line(title, 120),
            by: _line(x['creator'] ?? '', 80),
            length: Duration(
              milliseconds: switch (x['duration']) {
                final num v when v.isFinite => v.toInt().clamp(0, 1 << 40),
                _ => 0,
              },
            ),
            where: at,
            kind: switch (x['filetype']) {
              final String t when soundTypes.contains(t) => t,
              'mp31' || 'mp32' => 'mp3',
              'oga' => 'ogg',
              _ => 'mp3',
            },
            licence: licence(
              '${x['license'] ?? ''}',
              '${x['license_version'] ?? ''}',
            ),
            credit: _line(x['attribution'] ?? '$title', 450),
          ),
  ];

  static String licence(String name, String version) => switch (name) {
    'cc0' => 'CC0',
    'pdm' => 'Public domain',
    _ => _line('CC ${name.toUpperCase()} $version', 30),
  };

  static String _line(Object text, int most) {
    final s = '$text'
        .replaceAll(RegExp(r'[\p{Cc}\p{Cf}\s]+', unicode: true), ' ')
        .trim();
    return String.fromCharCodes(s.runes.take(most));
  }

  /// [stickers] are cut out; the others are whole pictures. Without [words], what is popular now.
  Future<List<Gif>> gifs(
    String words,
    String key, {
    required bool stickers,
    int from = 0,
  }) => _try(() async {
    final r = await _json(
      Uri.parse(
        '$giphy/v1/${stickers ? 'stickers' : 'gifs'}/${words.isEmpty ? 'trending' : 'search'}',
      ).replace(
        queryParameters: {
          'api_key': key,
          if (words.isNotEmpty) 'q': _line(words, 50),
          'limit': '24',
          'offset': '$from',
          'rating': 'pg-13',
        },
      ),
    );
    return gifsOf(r);
  });

  List<Gif> gifsOf(Map<String, dynamic> answer) {
    Uri? at(Object? images, String name, int most) {
      if (images is! Map) return null;
      final i = images[name];
      if (i is! Map || i['url'] is! String) return null;
      if ((int.tryParse('${i['size']}') ?? most + 1) > most) return null;
      final u = Uri.tryParse(i['url'] as String);
      return u != null && trusts(u) ? u : null;
    }

    return [
      for (final x in answer['data'] as List? ?? const [])
        if (x is Map)
          if ((
                at(x['images'], 'fixed_width_small', 2 << 20) ??
                    at(x['images'], 'fixed_width', 3 << 20),
                at(x['images'], 'original', 12 << 20) ??
                    at(x['images'], 'downsized_medium', 12 << 20) ??
                    at(x['images'], 'fixed_width', 12 << 20),
              )
              case (final Uri small, final Uri full))
            Gif(_line(x['title'] ?? '', 60), small, full),
    ];
  }

  /// A key is only letters and digits.
  static final _key = RegExp(r'^[A-Za-z0-9]{6,64}$');

  /// The key kept for `giphy` or `jamendo`.
  Future<String?> key(String site) async {
    try {
      final k = await File(p.join(await _home(), '$site.key')).readAsString();
      return _key.hasMatch(k) ? k : null;
    } on FileSystemException {
      return null;
    }
  }

  /// Keeps the key on this device, or forgets it. False if it cannot be one.
  Future<bool> setKey(String site, String? to) async {
    final f = File(p.join(await _home(), '$site.key'));
    if (to == null) {
      if (f.existsSync()) await f.delete();
      return true;
    }
    if (!_key.hasMatch(to.trim())) return false;
    await f.writeAsString(to.trim(), flush: true);
    return true;
  }

  static const _mostKept = 500;

  /// What was kept on this device. Nothing is downloaded for it.
  Future<Favourites> favourites() async {
    Object? all;
    try {
      final f = File(p.join(await _home(), 'favourites.json'));
      if (await f.length() < 4 << 20) all = jsonDecode(await f.readAsString());
    } on FileSystemException {
      // None yet.
    } on FormatException {
      // Damaged; the next one kept begins anew.
    }
    if (all is! Map) return (songs: <Song>[], gifs: <Gif>[]);
    Uri? uri(Object? x, {bool own = false}) {
      final u = Uri.tryParse('$x');
      if (u == null) return null;
      return trusts(u) || own && u.scheme == 'content' ? u : null;
    }

    List<Object?> list(Object? x) =>
        x is List ? x.take(_mostKept).toList() : const [];
    return (
      songs: [
        for (final x in list(all['songs']))
          if (x is Map)
            if (uri(x['where'], own: true) case final Uri at)
              Song(
                title: _line('${x['title'] ?? ''}', 120),
                by: _line('${x['by'] ?? ''}', 80),
                length: Duration(
                  milliseconds: x['ms'] is int ? x['ms'] as int : 0,
                ),
                where: at,
                kind: RegExp(r'^[a-z0-9]{2,4}$').hasMatch('${x['kind']}')
                    ? '${x['kind']}'
                    : 'mp3',
                licence: x['licence'] is String ? x['licence'] as String : null,
                credit: x['credit'] is String ? x['credit'] as String : null,
              ),
      ],
      gifs: [
        for (final x in list(all['gifs']))
          if (x is Map)
            if ((uri(x['small']), uri(x['full'])) case (
              final Uri small,
              final Uri full,
            ))
              Gif(_line('${x['title'] ?? ''}', 60), small, full),
      ],
    );
  }

  /// Keeps those; the newest are first.
  Future<void> keepFavourites(Favourites to) async {
    final f = File(p.join(await _home(), 'favourites.json'));
    final part = File('${f.path}.part');
    await part.writeAsString(
      jsonEncode({
        'songs': [for (final x in to.songs.take(_mostKept)) x.kept],
        'gifs': [for (final x in to.gifs.take(_mostKept)) x.kept],
      }),
      flush: true,
    );
    await part.rename(f.path);
  }

  /// Downloads into a folder of its own, from which the engine clears what no project uses.
  /// [told] hears how much is there, 0 to 1. Stops once [wanted] says no.
  Future<String?> fetch(
    Uri from, {
    required String name,
    required String kind,
    String? credit,
    void Function(double)? told,
    bool Function()? wanted,
  }) => _try(() async {
    final random = Random.secure();
    final id = [
      for (var i = 0; i < 16; i++)
        random.nextInt(256).toRadixString(16).padLeft(2, '0'),
    ].join();
    final dir = Directory(p.join(await _home(), 'media', id));
    await dir.create(recursive: true);
    var whole = false;
    try {
      final r = await _open(from);
      final to = File(p.join(dir.path, '${fileName(name)}.$kind'));
      final out = to.openWrite();
      var had = 0;
      try {
        await for (final part in _limited(r, largest)) {
          if (wanted != null && !wanted()) return null;
          out.add(part);
          had += part.length;
          if (had % (1 << 20) < part.length) await out.flush();
          if (r.contentLength > 0) told?.call(had / r.contentLength);
        }
      } finally {
        await out.close();
      }
      if (had == 0) throw const FormatException();
      if (credit != null) {
        await File(p.join(dir.path, 'credit.txt')).writeAsString(credit);
      }
      whole = true;
      return to.path;
    } finally {
      if (!whole) await dir.delete(recursive: true);
    }
  });

  /// A title made fit to name a file on every system.
  static String fileName(String title) {
    final s = _line(
      title.replaceAll(RegExp(r'[\\/:*?"<>|]'), ' '),
      60,
    ).replaceAll(RegExp(r'^[ .]+|[ .]+$'), '');
    return s.isEmpty ? 'Untitled' : s;
  }
}

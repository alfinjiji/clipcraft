import 'dart:async';
import 'dart:convert';
import 'dart:io';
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

/// Kinds of music to look through without a word in mind, and what is searched for.
const moods = {
  'Happy': 'happy',
  'Calm': 'calm',
  'Travel': 'travel',
  'Lo-fi': 'lofi',
  'Cinematic': 'cinematic',
  'Party': 'party',
  'Romantic': 'romantic',
  'Workout': 'energetic',
  'Sad': 'sad',
  'Nature': 'nature',
  'Funny': 'funny',
  'Festive': 'celebration',
};

/// What a pasted link leads to. [similar]: not to that song, but to free ones with such a name.
typedef Found = ({List<Song> songs, bool similar, String name});

/// Keys the app was built with, so that nobody has to get one: `--dart-define=GIPHY_KEY=…`.
const _built = {
  'giphy': String.fromEnvironment('GIPHY_KEY'),
  'jamendo': String.fromEnvironment('JAMENDO_KEY'),
};

/// Searches free music (Openverse, or Jamendo with a key) and GIFs (GIPHY), and downloads what is chosen. Together with
/// `update.dart` this is all that connects to anything, and only when the person asks for it.
/// Only the words searched for are sent, and links to the site they belong to. YouTube is asked for the title of
/// a video and for nothing else: sound is never taken from there.
class Online {
  Online({
    this.openverse = 'https://api.openverse.org',
    this.giphy = 'https://api.giphy.com',
    this.jamendo = 'https://api.jamendo.com',
    this.commons = 'https://commons.wikimedia.org',
    this.youtube = 'https://www.youtube.com',
    this.trusts = _trusts,
    Future<String> Function()? home,
  }) : _home = home ?? (() async => (await folders()).$1);

  final String openverse, giphy, jamendo, commons, youtube;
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

  /// [only] stands for [trusts] where a single address is allowed and nothing may be downloaded.
  Future<HttpClientResponse> _open(Uri from, {bool Function(Uri)? only}) async {
    var at = from;
    for (var i = 0; i < 6; i++) {
      if (!(only ?? trusts)(at)) {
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
        404 => 'There is nothing at that link.',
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
  Future<Uint8List> bytes(Uri from, {int most = 3 << 20}) => _bytes(from, most);

  Future<Uint8List> _bytes(Uri from, int most, [bool Function(Uri)? only]) =>
      _try(() async {
        final all = BytesBuilder(copy: false);
        await _limited(await _open(from, only: only), most).forEach(all.add);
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

  /// Songs of a mood. The first ones are kept for two weeks, as searches are few and moods stay
  /// the same.
  Future<(List<Song>, bool)> mood(String words, int page) async {
    if (page > 1) return songs(words, page);
    final f = File(p.join(await _home(), 'moods.json'));
    final now = DateTime.now().millisecondsSinceEpoch;
    var all = <String, Object?>{};
    try {
      if (await f.length() < 2 << 20) {
        if (jsonDecode(await f.readAsString())
            case final Map<String, Object?> m) {
          all = m;
        }
      }
    } on FileSystemException {
      // None yet.
    } on FormatException {
      // Damaged; it is written anew.
    }
    if (all[words]
        case {
          'at': final int at,
          'more': final bool more,
          'songs': final List<Object?> list,
        }
        when now - at < const Duration(days: 14).inMilliseconds && now >= at) {
      final kept = _songs(list);
      if (kept.isNotEmpty) return (kept, more);
    }
    final (found, more) = await songs(words, 1);
    if (found.isNotEmpty) {
      all[words] = {
        'at': now,
        'more': more,
        'songs': [for (final x in found) x.kept],
      };
      try {
        await f.writeAsString(jsonEncode(all), flush: true);
      } on FileSystemException {
        // It is searched for again next time.
      }
    }
    return (found, more);
  }

  /// Whether what was typed is a link and not words.
  static bool isLink(String text) => _link(text) != null;

  static Uri? _link(String text) {
    final t = text.trim();
    if (t.contains(RegExp(r'\s')) || !t.contains('.') || !t.contains('/')) {
      return null;
    }
    final u = Uri.tryParse(t.contains('://') ? t : 'https://$t');
    return u != null &&
            const {'https', 'http'}.contains(u.scheme) &&
            u.host.contains('.')
        ? u
        : null;
  }

  static final _uuid = RegExp(r'^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$');

  /// The song a link leads to, in the libraries whose songs are free to use. For a video on
  /// YouTube, free songs with a similar name.
  Future<Found> link(String text) async {
    final u = _link(text);
    if (u == null) throw const OnlineError('That is not a link.');
    final host = u.host.toLowerCase(), parts = u.pathSegments;
    bool on(String site) => host == site || host.endsWith('.$site');
    Found one(List<Song> all) {
      if (all.isEmpty) {
        throw const OnlineError(
          'That song was not found, or its licence does not allow it in videos. Try searching for its name.',
        );
      }
      return (songs: [all.first], similar: false, name: all.first.title);
    }

    if (on('youtube.com') || host == 'youtu.be') return _similar(u);
    if (on('openverse.org')) {
      final id = parts.lastWhere(_uuid.hasMatch, orElse: () => '');
      if (!parts.contains('audio') || id.isEmpty) throw _notThat;
      return one(
        await _try(
          () async => songsOf({
            'results': [await _json(Uri.parse('$openverse/v1/audio/$id/'))],
          }),
        ),
      );
    }
    if (on('jamendo.com')) {
      final i = parts.indexOf('track');
      final id = i < 0 || i + 1 >= parts.length ? '' : parts[i + 1];
      if (!RegExp(r'^\d{1,12}$').hasMatch(id)) throw _notThat;
      if (await key('jamendo') case final String k) {
        return one((await _try(() => _jamendo('', 1, k, id: id))).$1);
      }
      final name = parts.skip(i + 2).join(' ').replaceAll(RegExp('[-_+]'), ' ');
      if (name.trim().isEmpty) throw _notThat;
      return one(
        await _landing({'q': _line(name, 80)}, 'jamendo', '/track/$id'),
      );
    }
    if (on('freesound.org')) {
      final who = parts.indexOf('people'), what = parts.indexOf('sounds');
      if (who < 0 || what != who + 2 || parts.length <= what + 1) {
        throw _notThat;
      }
      return one(
        await _landing(
          {'creator': _line(parts[who + 1], 80)},
          'freesound',
          '/sounds/${parts[what + 1]}',
        ),
      );
    }
    if (on('wikimedia.org')) {
      final name = parts.lastWhere(
        (x) => x.startsWith('File:'),
        orElse: () => throw _notThat,
      );
      return one(await _commons(name));
    }
    throw _notThat;
  }

  static const _notThat = OnlineError(
    'Paste the link of one song on Openverse, Jamendo, Freesound or Wikimedia Commons. Other sites do not allow their songs in other apps.',
  );

  /// Looks for the one song whose own page ends like that.
  Future<List<Song>> _landing(
    Map<String, String> query,
    String source,
    String page,
  ) => _try(() async {
    final r = await _json(
      Uri.parse('$openverse/v1/audio/').replace(
        queryParameters: {...query, 'source': source, 'page_size': '20'},
      ),
    );
    final here = RegExp('${RegExp.escape(page)}(/|\$)');
    return songsOf({
      'results': [
        for (final x in r['results'] as List? ?? const [])
          if (x case {'foreign_landing_url': final String at}
              when here.hasMatch(Uri.tryParse(at)?.path ?? ''))
            x,
      ],
    });
  });

  Future<List<Song>> _commons(String name) => _try(() async {
    final r = await _json(
      Uri.parse('$commons/w/api.php').replace(
        queryParameters: {
          'action': 'query',
          'format': 'json',
          'formatversion': '2',
          'prop': 'imageinfo',
          'iiprop': 'url|size|mime|extmetadata',
          'titles': name,
        },
      ),
    );
    final pages = (r['query'] as Map?)?['pages'] as List? ?? const [];
    return [
      for (final x in pages)
        if (x case {
          'title': final String title,
          'imageinfo': [
            {'url': final String url, 'mime': final String mime} &&
                final Map info,
            ...,
          ],
        })
          if ((
                Uri.tryParse(url),
                const {
                  'audio/mpeg': 'mp3',
                  'audio/ogg': 'ogg',
                  'application/ogg': 'ogg',
                  'audio/opus': 'opus',
                  'audio/wav': 'wav',
                  'audio/x-wav': 'wav',
                  'audio/flac': 'flac',
                  'audio/x-flac': 'flac',
                }[mime],
              )
              case (final Uri at, final String kind) when trusts(at))
            () {
              String said(String what) {
                final meta = info['extmetadata'];
                final it = meta is Map ? meta[what] : null;
                return it is Map ? _plain('${it['value'] ?? ''}').trim() : '';
              }

              final song = title
                  .replaceFirst('File:', '')
                  .replaceFirst(RegExp(r'\.\w{2,4}$'), '');
              final by = said('Artist'), terms = said('LicenseShortName');
              return Song(
                title: _line(song, 120),
                by: _line(by, 80),
                length: Duration(
                  milliseconds: switch (info['duration']) {
                    final num v when v.isFinite => (v * 1000).toInt().clamp(
                      0,
                      1 << 40,
                    ),
                    _ => 0,
                  },
                ),
                where: at,
                kind: kind,
                licence: _line(terms.isEmpty ? 'Wikimedia Commons' : terms, 30),
                credit: _line(
                  '"$song"${by.isEmpty ? '' : ' by $by'}, $terms, Wikimedia Commons',
                  450,
                ),
              );
            }(),
    ];
  });

  /// Text without the marks of a web page.
  static String _plain(String html) => html
      .replaceAll(RegExp('<[^>]*>'), ' ')
      .replaceAll('&amp;', '&')
      .replaceAll('&quot;', '"')
      .replaceAll('&#039;', "'")
      .replaceAll('&nbsp;', ' ');

  /// Asks YouTube what a video is called, and nothing else, and looks for free songs like it.
  Future<Found> _similar(Uri u) async {
    final id = u.host.toLowerCase() == 'youtu.be'
        ? u.pathSegments.firstOrNull
        : u.queryParameters['v'] ??
              (const {
                    'shorts',
                    'live',
                    'embed',
                  }.contains(u.pathSegments.firstOrNull)
                  ? u.pathSegments.elementAtOrNull(1)
                  : null);
    if (id == null || !RegExp(r'^[\w-]{11}$').hasMatch(id)) {
      throw const OnlineError('That is not the link of one video.');
    }
    final at = Uri.parse('$youtube/oembed').replace(
      queryParameters: {
        'url': 'https://www.youtube.com/watch?v=$id',
        'format': 'json',
      },
    );
    final name = await _try(() async {
      final r = jsonDecode(
        utf8.decode(
          await _bytes(at, 1 << 16, (to) => to == at),
          allowMalformed: true,
        ),
      );
      return r is Map && r['title'] is String
          ? _line(r['title'] as String, 120)
          : throw const FormatException();
    });
    final words = songWords(name);
    var all = words.isEmpty ? <Song>[] : (await songs(words, 1)).$1;
    if (all.isEmpty) {
      final low = name.toLowerCase();
      final like = moods.entries
          .where(
            (m) => low.contains(m.key.toLowerCase()) || low.contains(m.value),
          )
          .firstOrNull;
      if (like != null) all = (await mood(like.value, 1)).$1;
    }
    return (songs: all, similar: true, name: name);
  }

  /// The few words of a video's title that name the song.
  static String songWords(String title) {
    var t = title.replaceAll(RegExp(r'\([^)]*\)|\[[^\]]*\]|【[^】]*】'), ' ');
    t = t.split(RegExp(r'[|•｜]')).first;
    // Most are "artist - song".
    final halves = t.split(RegExp(r'\s[-–—:]\s'));
    if (halves.length > 1 && halves[1].trim().isNotEmpty) t = halves[1];
    const noise = {
      'official', 'video', 'audio', 'lyric', 'lyrics', 'lyrical', 'full', //
      'song', 'songs', 'hd', '4k', '8k', 'music', 'ft', 'feat', 'new', 'the',
      'with', 'by', 'visualizer', 'mv', 'live',
    };
    return [
      for (final w in t.split(RegExp(r"[^\p{L}\p{M}\p{N}']+", unicode: true)))
        if (w.isNotEmpty && !noise.contains(w.toLowerCase())) w,
    ].take(4).join(' ');
  }

  Future<(List<Song>, bool)> _jamendo(
    String words,
    int page,
    String key, {
    String? id,
  }) async {
    const many = 30;
    final r = await _json(
      Uri.parse('$jamendo/v3.0/tracks/').replace(
        queryParameters: {
          'client_id': key,
          'format': 'json',
          'limit': '$many',
          'offset': '${(page - 1) * many}',
          'id': ?id,
          if (id == null) 'search': words,
          'type': 'single albumtrack',
          if (id == null) 'ccnd': 'false',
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
        if (Uri.tryParse(url) case final Uri at
            // Putting music under a film changes it, which some do not allow.
            when trusts(at) && !'${x['license'] ?? ''}'.contains('nd'))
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

  /// The key for `giphy` or `jamendo`: the person's own, or the one the app came with.
  Future<String?> key(String site) async {
    try {
      final k = await File(p.join(await _home(), '$site.key')).readAsString();
      if (_key.hasMatch(k)) return k;
    } on FileSystemException {
      // None of the person's own.
    }
    final k = _built[site] ?? '';
    return _key.hasMatch(k) ? k : null;
  }

  /// Whether the app came with a key, so that nobody needs to be asked for one.
  bool hasBuilt(String site) => _key.hasMatch(_built[site] ?? '');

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

  /// An address that was kept, if it still may be opened.
  Uri? _uri(Object? x, {bool own = false}) {
    final u = Uri.tryParse('$x');
    if (u == null) return null;
    return trusts(u) || own && u.scheme == 'content' ? u : null;
  }

  /// Songs as [Song.kept] wrote them.
  List<Song> _songs(List<Object?> all) => [
    for (final x in all)
      if (x is Map)
        if (_uri(x['where'], own: true) case final Uri at)
          Song(
            title: _line('${x['title'] ?? ''}', 120),
            by: _line('${x['by'] ?? ''}', 80),
            length: Duration(milliseconds: x['ms'] is int ? x['ms'] as int : 0),
            where: at,
            kind: RegExp(r'^[a-z0-9]{2,4}$').hasMatch('${x['kind']}')
                ? '${x['kind']}'
                : 'mp3',
            licence: x['licence'] is String ? x['licence'] as String : null,
            credit: x['credit'] is String ? x['credit'] as String : null,
          ),
  ];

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
    List<Object?> list(Object? x) =>
        x is List ? x.take(_mostKept).toList() : const [];
    return (
      songs: _songs(list(all['songs'])),
      gifs: [
        for (final x in list(all['gifs']))
          if (x is Map)
            if ((_uri(x['small']), _uri(x['full'])) case (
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
    final dir = Directory(p.join(await _home(), 'media', randomId()));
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

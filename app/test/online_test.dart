import 'dart:convert';
import 'dart:io';

import 'package:clipcraft/online.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;

void main() {
  late HttpServer server;
  late Directory home;
  late Online online;
  late String at;
  final asked = <Uri>[];

  setUp(() async {
    asked.clear();
    home = Directory.systemTemp.createTempSync('clipcraft_online');
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    at = 'http://127.0.0.1:${server.port}';
    online = Online(
      openverse: at,
      giphy: at,
      jamendo: at,
      commons: at,
      youtube: at,
      trusts: (u) => u.host == '127.0.0.1',
      home: () async => home.path,
    );
    server.listen((r) async {
      asked.add(r.uri);
      final to = r.response;
      switch (r.uri.path) {
        case '/v1/audio/':
          to.write(
            jsonEncode({
              'page_count': 3,
              'results': [
                {
                  'title': 'A\u202E\nsong/..',
                  'creator': null,
                  'url': '$at/song',
                  'duration': 61000,
                  'filetype': 'exe',
                  'license': 'by-sa',
                  'license_version': '3.0',
                  'attribution': 'By me',
                },
                {'title': 'Elsewhere', 'url': 'https://evil.example/x'},
                {'title': 'No address'},
                'nonsense',
              ],
            }),
          );
        case '/v1/audio/01234567-89ab-cdef-0123-456789abcdef/':
          to.write(
            jsonEncode({
              'title': 'By link',
              'url': '$at/song',
              'license': 'by',
              'license_version': '4.0',
              'attribution': 'By me',
            }),
          );
        case '/oembed':
          to.write(jsonEncode({'title': 'Band - Blue Rain (Official Video)'}));
        case '/w/api.php':
          to.write(
            jsonEncode({
              'query': {
                'pages': [
                  {
                    'title': 'File:Old tune.ogg',
                    'imageinfo': [
                      {
                        'url': '$at/song',
                        'mime': 'application/ogg',
                        'duration': 12.5,
                        'extmetadata': {
                          'Artist': {'value': '<a href="x">Ann &amp; Bo</a>'},
                          'LicenseShortName': {'value': 'CC BY 3.0'},
                        },
                      },
                    ],
                  },
                ],
              },
            }),
          );
        case '/v3.0/tracks/':
          Map<String, Object?> song(String name, String terms, bool may) => {
            'name': name,
            'duration': 272,
            'artist_name': 'fankel',
            'license_ccurl': 'http://creativecommons.org/licenses/$terms/3.0/',
            'audiodownload': '$at/file',
            'audiodownload_allowed': may,
            'shareurl': 'https://www.jamendo.com/track/1',
          };
          final good = r.uri.queryParameters['client_id'] == 'abcd1234';
          to.write(
            jsonEncode({
              'headers': {'code': good ? 0 : 5},
              'results': [
                song('Good', 'by-nc', true),
                song('Not to be changed', 'by-nc-nd', true),
                song('Not to be downloaded', 'by', false),
              ],
            }),
          );
        case '/v1/stickers/search':
          to.write(
            jsonEncode({
              'data': [
                {
                  'title': 'Cat',
                  'images': {
                    'fixed_width_small': {'url': '$at/s', 'size': '100'},
                    'original': {'url': '$at/big', 'size': '99999999'},
                    'downsized_medium': {'url': '$at/m', 'size': '1000'},
                  },
                },
                {'title': 'Nothing in it', 'images': <String, dynamic>{}},
                7,
              ],
            }),
          );
        case '/song':
          to.redirect(Uri.parse('$at/file'));
          return;
        case '/away':
          to.redirect(Uri.parse('https://evil.example/x'));
          return;
        case '/file':
          to.add(List.filled(100000, 7));
        case '/busy':
          to.statusCode = 429;
        case '/bad':
          to.write('<html>');
      }
      await to.close();
    });
  });
  tearDown(() async {
    await server.close(force: true);
    home.deleteSync(recursive: true);
  });

  Matcher says(String part) => throwsA(
    isA<OnlineError>().having((e) => e.message, 'message', contains(part)),
  );
  Uri to(String path) => Uri.parse('$at$path');

  test('songs are found, and only usable answers count', () async {
    final (found, more) = await online.songs('calm & rain', 2);
    final q = asked.single.queryParameters;
    expect(
      (q['q'], q['page'], q['license_type']),
      ('calm & rain', '2', 'modification'),
    );
    expect(more, isTrue);
    final x = found.single;
    expect((x.title, x.by, x.kind), ('A song/..', '', 'mp3'));
    expect((x.licence, x.credit), ('CC BY-SA 3.0', 'By me'));
    expect(x.length, const Duration(seconds: 61));
    final path = await online.fetch(
      x.where,
      name: x.title,
      kind: x.kind,
      credit: x.credit,
    );
    expect(p.basename(path!), 'A song.mp3');
    expect(File(path).lengthSync(), 100000);
    expect(p.dirname(p.dirname(path)), p.join(home.path, 'media'));
    expect(
      File(p.join(p.dirname(path), 'credit.txt')).readAsStringSync(),
      'By me',
    );
  });

  test('whoever has a key searches Jamendo', () async {
    await online.setKey('jamendo', 'abcd1234');
    final (found, more) = await online.songs('happy', 2);
    final q = asked.single.queryParameters;
    expect((q['search'], q['offset'], q['ccnd']), ('happy', '30', 'false'));
    expect((found.single.title, more), ('Good', false));
    expect(found.single.licence, 'CC BY-NC 3.0');
    expect(
      found.single.credit,
      '"Good" by fankel, CC BY-NC 3.0, https://www.jamendo.com/track/1',
    );
    await online.setKey('jamendo', 'ffff0000');
    await expectLater(online.songs('happy', 1), says('Is the key right'));
  });

  test('stickers are found, no larger than allowed', () async {
    final x = (await online.gifs('cat', 'k', stickers: true)).single;
    expect((x.title, '${x.small}', '${x.full}'), ('Cat', '$at/s', '$at/m'));
    expect(asked.single.queryParameters['api_key'], 'k');
  });

  test('an answer of another shape is a failure like others', () async {
    final odd = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(odd.close);
    odd.listen(
      (r) => r.response
        ..write('{"page_count": "3", "results": {}, "data": 5}')
        ..close(),
    );
    final at = 'http://127.0.0.1:${odd.port}';
    final o = Online(
      openverse: at,
      giphy: at,
      trusts: (_) => true,
      home: () async => home.path,
    );
    await expectLater(o.songs('x', 1), throwsA(isA<OnlineError>()));
    await expectLater(
      o.gifs('x', 'abcdef', stickers: true),
      throwsA(isA<OnlineError>()),
    );
  });

  test('failures say what is wrong and leave nothing behind', () async {
    Future<String?> get(String path, {bool Function()? wanted}) =>
        online.fetch(to(path), name: 'x', kind: 'mp3', wanted: wanted);
    await expectLater(get('/away'), says('unknown site'));
    await expectLater(get('/busy'), says('Too many'));
    await expectLater(get('/nothing-in-it'), says('unexpected'));
    expect(await get('/file', wanted: () => false), isNull);
    expect(Directory(p.join(home.path, 'media')).listSync(), isEmpty);
    await expectLater(
      online.bytes(to('/file'), most: 99999),
      says('too large'),
    );
    online = Online(openverse: '$at/bad?', trusts: (_) => true);
    await server.close(force: true);
    await expectLater(online.bytes(to('/file')), says('Could not connect'));
  });

  test('only the libraries are trusted, and only safely', () {
    final real = Online();
    for (final (u, ok) in [
      ('https://api.openverse.org/v1', true),
      ('https://media1.giphy.com/a.gif', true),
      ('https://prod-1.storage.jamendo.com/?t=1', true),
      ('http://api.openverse.org/', false),
      ('https://evilgiphy.com/', false),
      ('https://giphy.com.evil.example/', false),
      ('https://giphy.com:8443/', false),
      ('https://me@giphy.com/', false),
    ]) {
      expect(real.trusts(Uri.parse(u)), ok, reason: u);
    }
  });

  test('the key is kept, checked and forgotten', () async {
    expect(await online.key('giphy'), isNull);
    expect(await online.setKey('giphy', 'a&b=c'), isFalse);
    expect(await online.setKey('giphy', ' abcdefgh12345678 '), isTrue);
    expect(await online.key('giphy'), 'abcdefgh12345678');
    await online.setKey('giphy', null);
    expect(await online.key('giphy'), isNull);
  });

  test(
    'favourites are kept, and a changed file cannot lead elsewhere',
    () async {
      final real = Online(home: () async => home.path);
      Song song(String at) => Song(
        title: 'Calm',
        by: 'Someone',
        length: const Duration(seconds: 65),
        where: Uri.parse(at),
        credit: 'x',
      );
      final small = Uri.parse('https://media.giphy.com/s');
      expect((await real.favourites()).songs, isEmpty);
      await real.keepFavourites((
        songs: [
          song('https://prod-1.storage.jamendo.com/a'),
          song('content://media/external/audio/media/3'),
          song('https://evil.example/a'),
          song('file:///etc/passwd'),
        ],
        gifs: [Gif('a', small, small), Gif('b', small, Uri.parse('http://x/'))],
      ));
      final back = await real.favourites();
      expect(
        [for (final x in back.songs) x.where.scheme],
        ['https', 'content'],
      );
      expect(back.songs.first.length.inSeconds, 65);
      expect(back.gifs.single.title, 'a');
      final file = File('${home.path}/favourites.json');
      for (final bad in ['', '[]', '{"songs":[1,{}],"gifs":{}}', '{']) {
        file.writeAsStringSync(bad);
        expect((await real.favourites()).songs, isEmpty);
      }
    },
  );

  test('links lead to free songs, and never to the sound of others', () async {
    final one = await online.link(
      'https://openverse.org/audio/01234567-89ab-cdef-0123-456789abcdef?q=x',
    );
    expect((one.similar, one.songs.single.title), (false, 'By link'));
    final old = await online.link(
      'commons.wikimedia.org/wiki/File:Old_tune.ogg',
    );
    expect(
      (old.songs.single.title, old.songs.single.by, old.songs.single.kind),
      ('Old tune', 'Ann & Bo', 'ogg'),
    );
    expect(old.songs.single.credit, contains('CC BY 3.0'));

    asked.clear();
    final like = await online.link('https://youtu.be/abcdefghijk?si=1');
    expect(like.similar, isTrue);
    expect(like.songs, isNotEmpty);
    expect(asked.map((u) => u.path), ['/oembed', '/v1/audio/']);
    expect(asked.last.queryParameters['q'], 'Blue Rain');
    // The site is no place to download from.
    expect(Online().trusts(Uri.parse('https://www.youtube.com/x')), isFalse);

    for (final bad in [
      'https://evil.example/song.mp3',
      'https://youtube.com/playlist?list=x',
      'https://openverse.org/about',
      'https://notyoutube.com/watch?v=abcdefghijk',
    ]) {
      await expectLater(online.link(bad), throwsA(isA<OnlineError>()));
    }
    expect(Online.isLink('calm piano'), isFalse);
    expect(Online.isLink('AC/DC'), isFalse);
  });

  test('a mood is searched for once in a while', () async {
    final first = await online.mood('happy', 1);
    final n = asked.length;
    final again = await online.mood('happy', 1);
    expect(asked, hasLength(n));
    expect(again.$1.map((x) => x.title), first.$1.map((x) => x.title));
    expect(again.$2, first.$2);
    File(p.join(home.path, 'moods.json')).writeAsStringSync('{"happy": 3');
    expect((await online.mood('happy', 1)).$1, isNotEmpty);
    expect(asked.length, greaterThan(n));
  });

  test('titles become harmless names', () {
    expect(Online.fileName('../../etc/passwd'), 'etc passwd');
    expect(Online.fileName('...'), 'Untitled');
    expect(Online.fileName('ക' * 200).runes.length, 60);
  });
}

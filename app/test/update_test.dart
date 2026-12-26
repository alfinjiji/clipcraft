import 'dart:convert';
import 'dart:io';

import 'package:clipcraft/update.dart';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:path/path.dart' as p;

void main() {
  late HttpServer server;
  late Directory folder;
  final file = List.generate(300000, (i) => i * 7 % 251);
  late Map<String, Object?> page;
  var sent = <int>[];
  var moved = '';

  setUp(() async {
    folder = await Directory.systemTemp.createTemp('update');
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    final base = 'http://127.0.0.1:${server.port}';
    sent = file;
    moved = '$base/there';
    page = {
      'tag_name': 'v1.10.0',
      'body': '## What changed\n- Better (#3)\n\n## Install\n- **Mac:** no',
      'assets': [
        {
          'name': 'clipcraft_1.10.0_amd64.deb',
          'size': file.length,
          'digest': 'sha256:${sha256.convert(file)}',
          'browser_download_url': '$base/file',
        },
      ],
    };
    server.listen((r) async {
      expect(r.headers.value('user-agent'), 'ClipCraft');
      switch (r.uri.path) {
        case '/latest':
          r.response.write(jsonEncode(page));
        case '/file':
          r.response
            ..statusCode = 302
            ..headers.set('location', moved);
        case '/there':
          r.response.add(sent);
      }
      await r.response.close();
    });
  });
  tearDown(() async {
    await server.close(force: true);
    await folder.delete(recursive: true);
  });

  Updater updater() => Updater(
    api: 'http://127.0.0.1:${server.port}/latest',
    trusts: (u) => u.host == '127.0.0.1',
    suffix: '_amd64.deb',
  );
  Matcher refuses(String what) => throwsA(
    isA<UpdateError>().having((e) => e.message, 'why', contains(what)),
  );

  test('versions are compared as numbers', () {
    expect(Updater.isNewer('1.10.0', '1.9.9'), isTrue);
    expect(Updater.isNewer('1.9.9', '1.10.0'), isFalse);
    expect(Updater.isNewer('1.2.0', '1.2.0'), isFalse);
    expect(Updater.isNewer('1.2.0', 'development'), isTrue);
    expect(Updater.isNewer('1.2.0/../x', '1.0.0'), isFalse);
  });

  test('a new version is found, downloaded and checked', () async {
    expect(await updater().look(mine: '1.10.0'), isNull);
    final r = (await updater().look(mine: '1.2.0'))!;
    expect(r.notes, '•  Better (#3)');
    final parts = <double>[];
    final got = await updater().download(
      r,
      Directory('${folder.path}/u'),
      parts.add,
    );
    expect(await got.readAsBytes(), file);
    expect(p.basename(got.path), 'clipcraft_1.10.0_amd64.deb');
    expect(parts.last, 1);
  });

  test('anything that is not as published is refused and deleted', () async {
    final r = (await updater().look(mine: '1.2.0'))!;
    final to = Directory('${folder.path}/u');
    for (final bad in [
      [...file]..[5] ^= 1,
      file.sublist(1),
      [...file, 0],
    ]) {
      sent = bad;
      await expectLater(updater().download(r, to, (_) {}), refuses('deleted'));
      expect(to.listSync(), isEmpty);
    }
    moved = 'http://example.com/there';
    await expectLater(
      updater().download(r, to, (_) {}),
      refuses('another site'),
    );
    moved = 'file:///etc/passwd';
    await expectLater(
      updater().download(r, to, (_) {}),
      refuses('another site'),
    );
  });

  test('strange release pages are refused', () async {
    page['tag_name'] = 'v9.9.9/../../x';
    await expectLater(updater().look(mine: '1.0.0'), refuses('unexpected'));
    page['tag_name'] = 'v9.9.9';
    await expectLater(updater().look(mine: '1.0.0'), refuses('not yet'));
    page['tag_name'] = 'v1.10.0';
    ((page['assets']! as List)[0] as Map)['digest'] = 'none';
    await expectLater(updater().look(mine: '1.0.0'), refuses('not yet'));
  });

  test('only the release page over a secure connection is trusted', () async {
    for (final u in [
      'http://api.github.com/x',
      'https://github.com.example.com/x',
      'https://evilgithubusercontent.com/x',
      'https://github.com:444/x',
    ]) {
      await expectLater(Updater(api: u).look(), refuses('another site'));
    }
  });
}

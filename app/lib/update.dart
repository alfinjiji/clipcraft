import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' show AppExitType;

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart' show ServicesBinding;
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import 'panels.dart' show column;
import 'platform.dart';
import 'session.dart';
import 'ui.dart';

/// Given by the release build.
const version = String.fromEnvironment('VERSION', defaultValue: 'development');

final canUpdate =
    Platform.isLinux ||
    Platform.isWindows ||
    Platform.isMacOS ||
    Platform.isAndroid;

/// A newer version, and the file that installs it here.
typedef Release = ({
  String version,
  String notes,
  Uri file,
  String name,
  int size,
  String sha256,
});

class UpdateError implements Exception {
  const UpdateError(this.message);
  final String message;
  @override
  String toString() => message;
}

/// Looks for new versions on the project's release page, and only when asked to. Nothing about the user is sent.
class Updater {
  Updater({this.api = _api, this.trusts = _trusts, String? suffix})
    : suffix =
          suffix ??
          switch (Platform.operatingSystem) {
            'windows' => '_windows_setup.exe',
            'android' => '.apk',
            'macos' => '_macos_arm64.dmg',
            _ => '_amd64.deb',
          };

  static const _api =
      'https://api.github.com/repos/alfinjiji/clipcraft/releases/latest';
  static const _largest = 2 << 30;

  final String api, suffix;
  final bool Function(Uri) trusts;
  HttpClient? _client;

  static bool _trusts(Uri u) =>
      u.scheme == 'https' &&
      u.port == 443 &&
      u.userInfo.isEmpty &&
      (u.host == 'api.github.com' ||
          u.host == 'github.com' ||
          u.host.endsWith('.githubusercontent.com'));

  /// Three numbers, or null for anything else.
  static List<int>? numbers(String v) {
    final m = RegExp(r'^v?(\d{1,6})\.(\d{1,6})\.(\d{1,6})$').firstMatch(v);
    return m == null ? null : [for (var i = 1; i < 4; i++) int.parse(m[i]!)];
  }

  static bool isNewer(String a, String b) {
    final x = numbers(a), y = numbers(b);
    if (x == null) return false;
    if (y == null) return true;
    for (var i = 0; i < 3; i++) {
      if (x[i] != y[i]) return x[i] > y[i];
    }
    return false;
  }

  Future<T> _connected<T>(Future<T> Function(HttpClient) work) async {
    final client = _client = HttpClient()
      ..userAgent = 'ClipCraft'
      ..connectionTimeout = const Duration(seconds: 15);
    try {
      return await work(client);
    } on UpdateError {
      rethrow;
    } on Exception catch (e) {
      if (_client == null) throw const UpdateError('Stopped');
      throw UpdateError(switch (e) {
        SocketException() || TimeoutException() || HttpException() =>
          'Could not connect. Check the internet connection and try again.',
        HandshakeException() || TlsException() =>
          'No secure connection could be made, so nothing was downloaded.',
        FileSystemException(:final osError) =>
          'The new version could not be saved: ${osError?.message ?? e}',
        _ => 'The release page answered with something unexpected.',
      });
    } finally {
      client.close(force: true);
      _client = null;
    }
  }

  void stop() {
    final c = _client;
    _client = null;
    c?.close(force: true);
  }

  Future<HttpClientResponse> _get(HttpClient client, Uri from) async {
    var at = from;
    for (var i = 0; i < 5; i++) {
      if (!trusts(at)) {
        throw const UpdateError('The download led to another site. Stopped.');
      }
      final r = await client.getUrl(at)
        ..followRedirects = false;
      final got = await r.close().timeout(const Duration(seconds: 30));
      if (!got.isRedirect) {
        if (got.statusCode == 403 || got.statusCode == 429) {
          throw const UpdateError(
            'The release page is busy. Try again in an hour.',
          );
        }
        if (got.statusCode != 200) {
          throw const UpdateError('The release page could not be read.');
        }
        return got;
      }
      at = at.resolve(got.headers.value('location') ?? '');
      await got.drain<void>();
    }
    throw const UpdateError('The release page could not be read.');
  }

  /// The newest version if it is newer than [mine], else null.
  Future<Release?> look({String mine = version}) => _connected((c) async {
    final r = await _get(c, Uri.parse(api));
    final bytes = BytesBuilder(copy: false);
    await for (final b in r.timeout(const Duration(seconds: 30))) {
      bytes.add(b);
      if (bytes.length > 1 << 20) throw const FormatException();
    }
    final Object? all = jsonDecode(utf8.decode(bytes.takeBytes()));
    if (all is! Map) throw const FormatException();
    final v = '${all['tag_name']}'.replaceFirst('v', '');
    if (numbers(v) == null) throw const FormatException();
    if (!isNewer(v, mine)) return null;
    final name = 'clipcraft_$v$suffix', files = all['assets'];
    for (final f in files is List ? files : const []) {
      if (f is! Map || f['name'] != name) continue;
      final hash = RegExp(r'^sha256:([0-9a-f]{64})$')
          .firstMatch('${f['digest']}')
          ?.group(1);
      final size = f['size'];
      final uri = Uri.tryParse('${f['browser_download_url']}');
      if (hash == null || size is! int || uri == null) break;
      if (size <= 0 || size > _largest) break;
      return (
        version: v,
        notes: _changes('${all['body'] ?? ''}'),
        file: uri,
        name: name,
        size: size,
        sha256: hash,
      );
    }
    throw UpdateError('Version $v is out, but not yet for this device.');
  });

  /// What changed, without the rest of the release notes.
  static String _changes(String body) {
    final lines = [
      for (final l in const LineSplitter().convert(body))
        if (l.startsWith('- ') && !l.contains('**')) '•  ${l.substring(2)}',
    ].take(12).join('\n');
    return lines.length > 1500 ? '${lines.substring(0, 1500)}…' : lines;
  }

  /// Downloads into [folder] and checks that every byte is as published.
  Future<File> download(
    Release r,
    Directory folder,
    void Function(double) progress,
  ) => _connected((c) async {
    // Only this folder's own earlier downloads are in it.
    if (await folder.exists()) await folder.delete(recursive: true);
    await folder.create(recursive: true);
    final part = File(p.join(folder.path, '${r.name}.part'));
    final out = await part.open(mode: FileMode.write);
    final hash = _Hash();
    final sum = sha256.startChunkedConversion(hash);
    var done = 0;
    try {
      final got = await _get(c, r.file);
      await for (final b in got.timeout(const Duration(seconds: 60))) {
        done += b.length;
        if (done > r.size) break;
        sum.add(b);
        await out.writeFrom(b);
        progress(done / r.size);
      }
      sum.close();
      await out.close();
      if (done != r.size || hash.value.toString() != r.sha256) {
        throw const UpdateError(
          'The download is damaged or was changed on the way. It was deleted.',
        );
      }
      return await part.rename(p.join(folder.path, r.name));
    } on Object {
      try {
        await out.close();
      } on FileSystemException {
        // Closed already.
      }
      if (await part.exists()) await part.delete();
      rethrow;
    }
  });
}

class _Hash implements Sink<Digest> {
  late Digest value;
  @override
  void add(Digest data) => value = data;
  @override
  void close() {}
}

/// Starts installing. True if it is finished and the app should start again, false if the
/// system's own installer takes over from here.
Future<bool> install(File file) async {
  if (Platform.isWindows) {
    await Process.start(file.path, [
      '/SILENT', '/CLOSEAPPLICATIONS', '/UPDATE=1', //
    ], mode: ProcessStartMode.detached);
    return false;
  }
  if (Platform.isMacOS) {
    await Process.run('open', [file.path]);
    return false;
  }
  final ProcessResult done;
  try {
    // The system asks for the password itself; the app never sees it.
    done = await Process.run('pkexec', [
      '/usr/bin/apt-get', 'install', '-y', file.path, //
    ]);
  } on ProcessException {
    throw UpdateError(
      'Install it with this command:\nsudo apt install "${file.path}"',
    );
  }
  if (done.exitCode == 126) throw const UpdateError('Nothing was installed.');
  if (done.exitCode != 0) {
    throw UpdateError(
      'The system could not install it. Try this command:\nsudo apt install "${file.path}"',
    );
  }
  return true;
}

enum _Step {
  looking,
  newest,
  found,
  downloading,
  installing,
  handed,
  installed,

  /// A phone does not let this app install anything yet.
  forbidden,

  /// A phone cannot put it in the place of this one, which has another signature.
  foreign,
}

/// Looks for a new version, and downloads and installs it if the user wants to.
class UpdateDialog extends StatefulWidget {
  const UpdateDialog(this.s, {super.key, this.updater});
  final Session s;
  final Updater? updater;
  @override
  State<UpdateDialog> createState() => _UpdateDialogState();
}

class _UpdateDialogState extends State<UpdateDialog> {
  late final Updater _updater = widget.updater ?? Updater();
  _Step _step = _Step.looking;
  Release? _new;
  String? _problem;
  double _part = 0;

  @override
  void initState() {
    super.initState();
    onNotInstalled = (why) {
      if (!mounted) return;
      setState(() {
        _step = _Step.found;
        _problem = 'It was not installed. ${why ?? ''}'.trim();
      });
    };
    _look();
  }

  @override
  void dispose() {
    _updater.stop();
    onNotInstalled = (_) {};
    super.dispose();
  }

  Future<void> _try(Future<void> Function() work) async {
    setState(() => _problem = null);
    try {
      await work();
    } on Exception catch (e) {
      if (mounted) setState(() => _problem = '$e');
    }
  }

  void _go(_Step step) {
    if (mounted) setState(() => _step = step);
  }

  Future<void> _look() => _try(() async {
    _go(_Step.looking);
    _new = await _updater.look();
    _go(_new == null ? _Step.newest : _Step.found);
  });

  Future<void> _get() => _try(() async {
    // Asked first: some phones start the app anew when that is allowed.
    if (Platform.isAndroid && !await mayInstall()) return _go(_Step.forbidden);
    _part = 0;
    _go(_Step.downloading);
    final folder = Directory(p.join((await folders()).$2, 'update'));
    final file = await _updater.download(_new!, folder, (v) {
      if (mounted && (v - _part > 0.005 || v == 1)) setState(() => _part = v);
    });
    if (!mounted) return;
    if (Platform.isAndroid) return _hand(file);
    _go(_Step.installing);
    final done = await install(file);
    _go(done ? _Step.installed : _Step.handed);
    // The Windows installer replaces files that are in use now, and starts the app again.
    if (Platform.isWindows) await _leave();
  });

  /// Gives the file to the phone's own installer.
  Future<void> _hand(File file) async {
    _go(_Step.installing);
    final foreign = await installApp(file.path) == 'other_key';
    _go(foreign ? _Step.foreign : _Step.handed);
  }

  Future<void> _leave() async {
    widget.s.engine.quit();
    await ServicesBinding.instance.exitApplication(AppExitType.required);
  }

  Future<void> _again() async {
    await Process.start(
      '/usr/bin/clipcraft',
      const [],
      mode: ProcessStartMode.detached,
    );
    await _leave();
  }

  @override
  Widget build(BuildContext context) {
    final busy =
        _problem == null &&
        const [
          _Step.looking,
          _Step.downloading,
          _Step.installing,
        ].contains(_step);
    final exporting = widget.s.exportPhase.value == ExportPhase.running;
    return AlertDialog(
      title: Text(tr('Updates'), style: heading),
      actionsOverflowButtonSpacing: 8,
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: column([
            Text(
              tr(
                _problem ??
                    switch (_step) {
                      _Step.looking => 'Looking for a new version…',
                      _Step.newest => 'You have the newest version, $version.',
                      _Step.found =>
                        'Version ${_new!.version} is out. You have $version.',
                      _Step.downloading =>
                        'Downloading ${_new!.version}: ${(_part * 100).floor()}% of ${(_new!.size / 1e6).round()} MB',
                      _Step.installing =>
                        Platform.isLinux
                            ? 'Installing. The system asks for your password.'
                            : 'Starting the installer…',
                      _Step.handed =>
                        Platform.isMacOS
                            ? 'Close ClipCraft and drag the new one from the window that opened onto Applications.'
                            : Platform.isAndroid
                            ? 'The phone asks whether to install it. ClipCraft closes for that; your projects stay.'
                            : 'The installer has started.',
                      _Step.forbidden => 'The phone does not let ClipCraft install new versions yet. Allow it in the settings, then come back and try again.',
                      _Step.foreign =>
                        'The phone cannot put version ${_new!.version} in the place of this one, because they were signed with different keys. It is in your downloads. Save all projects first (on the start page), then remove ClipCraft, open clipcraft_${_new!.version}.apk from the downloads, and bring the projects back.',
                      _Step.installed =>
                        'Version ${_new!.version} is installed. Start ClipCraft again to use it.',
                    },
              ),
              style: const TextStyle(fontSize: 14, height: 1.5),
            ),
            if (busy)
              LinearProgressIndicator(
                value: _step == _Step.downloading ? _part : null,
              ),
            if (_step == _Step.found && _problem == null) ...[
              if (_new!.notes.isNotEmpty)
                Text(
                  _new!.notes,
                  style: const TextStyle(fontSize: 13, height: 1.5),
                ),
              const Empty(
                'Projects stay as they are. ClipCraft connects to github.com only for this, and sends nothing about you.',
              ),
              if (exporting)
                const Empty('An export is running. Update when it is done.'),
            ],
          ]),
        ),
      ),
      actions: [
        if (_problem != null)
          Btn('Try again', onTap: _new == null ? _look : _get),
        if (_step == _Step.found && _problem == null)
          Btn(
            'Download and install',
            primary: true,
            onTap: exporting ? null : _get,
          ),
        if (_step == _Step.forbidden && _problem == null) ...[
          const Btn('Open the settings', onTap: allowInstalling),
          Btn('Try again', primary: true, onTap: _get),
        ],
        if (_step == _Step.installed)
          Btn('Start again', primary: true, onTap: _again),
        if (_step != _Step.installing || _problem != null)
          Btn(busy ? 'Stop' : 'Close', onTap: () => Navigator.pop(context)),
      ],
    );
  }
}

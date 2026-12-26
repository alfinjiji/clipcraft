import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

class EngineError implements Exception {
  EngineError(this.message);
  final String message;
  @override
  String toString() => message;
}

/// Sends commands to the editing core. Injectable so widget tests can fake it.
abstract class Engine {
  dynamic call(String cmd, [Map<String, dynamic> args = const {}]);

  /// Ends work that still runs, before the app closes.
  void quit() {}
}

typedef _Call = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _Init = Pointer<Utf8> Function(Pointer<Utf8>, Pointer<Utf8>);

class NativeEngine implements Engine {
  /// Where the engine is; the Linux runner links it itself.
  static String? get _bundled => switch (Platform.operatingSystem) {
    'android' => 'libclipcraft_engine.so',
    'windows' => 'clipcraft_engine.dll',
    'macos' =>
      '${File(Platform.resolvedExecutable).parent.parent.path}/Frameworks/libclipcraft_engine.dylib',
    _ => null,
  };

  /// [library] is only given by tests.
  NativeEngine(String data, String cache, {String? library}) {
    final file = library ?? _bundled;
    final lib = file == null
        ? DynamicLibrary.process()
        : DynamicLibrary.open(file);
    _call = lib.lookupFunction<_Call, _Call>('cc_call');
    _free = lib
        .lookupFunction<
          Void Function(Pointer<Utf8>),
          void Function(Pointer<Utf8>)
        >('cc_free');
    _quit = lib.lookupFunction<Void Function(), void Function()>('cc_quit');
    final error = using(
      (a) => lib.lookupFunction<_Init, _Init>('cc_init')(
        data.toNativeUtf8(allocator: a),
        cache.toNativeUtf8(allocator: a),
      ),
    );
    if (error != nullptr) throw EngineError(_take(error));
  }

  late final _Call _call;
  late final void Function() _quit;
  late final void Function(Pointer<Utf8>) _free;

  String _take(Pointer<Utf8> p) {
    final s = p.toDartString();
    _free(p);
    return s;
  }

  @override
  void quit() => _quit();

  @override
  dynamic call(String cmd, [Map<String, dynamic> args = const {}]) {
    final text = jsonEncode({'cmd': cmd, ...args});
    final reply = jsonDecode(
      using((a) => _take(_call(text.toNativeUtf8(allocator: a)))),
    ) as Map;
    if (reply['error'] case final String e) throw EngineError(e);
    return reply['ok'];
  }
}

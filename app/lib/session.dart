import 'dart:async';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;
import 'dart:ui' show Offset;

import 'package:collection/collection.dart' show lowerBound;
import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as path;

import 'captions.dart';
import 'engine.dart';
import 'online.dart';
import 'platform.dart';
import 'words.dart';

const int flicks = 705600000;
double secondsOf(int t) => t / flicks;
int timeOf(double s) => (s * flicks).round();

/// How a value moves on from a keyframe.
String easeOf(Map<String, dynamic> key) => switch (key['ease']) {
  final String name => name,
  null => 'smooth',
  _ => 'own',
};

/// The handles of a curve drawn by hand, x and y each.
List<double> handlesOf(Map<String, dynamic>? key) => switch (key?['ease']) {
  {'own': final List v} => [for (final n in v) (n as num).toDouble()],
  _ => const [0.4, 0, 0.2, 1],
};

/// The same curve as in the engine: how far a value is at the part [f] of the way.
double alongCurve(List<double> h, double f) {
  double on(double a, double b, double t) {
    final u = 1 - t;
    return 3 * u * u * t * a + 3 * u * t * t * b + t * t * t;
  }

  var lo = 0.0, hi = 1.0;
  for (var i = 0; i < 18; i++) {
    final mid = (lo + hi) / 2;
    on(h[0], h[2], mid) < f ? lo = mid : hi = mid;
  }
  return on(h[1], h[3], (lo + hi) / 2);
}

/// Views over the engine's JSON. They hold no state of their own.
extension type Asset(Map<String, dynamic> j) {
  String get id => j['id'];
  String get name => j['name'];
  String get path => j['path'];
  String get kind => j['kind'];
  int get duration => j['duration'];
  bool get hasAudio => j['has_audio'];

  /// Begins again whenever it ends, as GIFs do.
  bool get repeats => j['repeats'] == true;
  String get credit => j['credit'] ?? '';
  double get aspect => (j['height'] as int) == 0
      ? 1
      : (j['width'] as int) / (j['height'] as int);
}

extension type Track(Map<String, dynamic> j) {
  String get id => j['id'];
  String get kind => j['kind'];
  bool get muted => j['muted'];

  /// While any track has this, only those that have it are heard.
  bool get solo => j['solo'] == true;
  bool get hidden => j['hidden'];
  bool get locked => j['locked'];

  /// Made of captions, not of titles.
  bool get captions => j['captions'] == true;
  List<Clip> get clips => (j['clips'] as List).cast<Clip>();
}

extension type Clip(Map<String, dynamic> j) {
  String get id => j['id'];
  int get start => j['start'];
  int get duration => j['duration'];
  int get end => start + duration;
  Map<String, dynamic> get props => j['props'];
  Map<String, dynamic>? get transition => j['transition'];
  Map<String, dynamic> get content => j['content'];
  Map<String, dynamic>? get media =>
      content['type'] == 'media' ? content : null;
  Map<String, dynamic>? get text => content['type'] == 'text' ? content : null;

  /// The words of a text, without the stars around those in another colour.
  String get words {
    final t = text!['text'] as String;
    return ((text!['accent'] as List?)?.last ?? 0) > 0
        ? t.replaceAllMapped(RegExp(r'\*([^*]*)\*'), (m) => m[1]!)
        : t;
  }

  Map<String, dynamic>? get shape =>
      content['type'] == 'shape' ? content : null;

  /// Whether this changes the film beneath it instead of showing something itself.
  bool get isLayer => content['type'] == 'layer';

  /// Whether this is made of other clips.
  bool get isFilm => content['type'] == 'film';

  /// Shared by clips that are selected and moved together.
  String? get group => j['group'];
  double get speed => (media?['speed'] as num?)?.toDouble() ?? 1;

  /// Speed ramp: position in the clip 0..1 and speed. Empty when constant.
  List<(double, double)> get curve => [
    for (final p in (media?['curve'] as List?) ?? const [])
      ((p[0] as num).toDouble(), (p[1] as num).toDouble()),
  ];
  bool get animated => (j['keys'] as Map).values.any((k) => k.isNotEmpty);

  /// How the clip moves on from its last keyframe before timeline time [t].
  String easeAt(int t) => easeOf(keyBefore(t) ?? const {});

  Map<String, dynamic>? keyBefore(int t) {
    Map<String, dynamic>? last;
    for (final list in (j['keys'] as Map).values) {
      for (final k in (list as List).cast<Map<String, dynamic>>()) {
        if (start + (k['t'] as int) <= t &&
            (last == null || (k['t'] as int) > (last['t'] as int))) {
          last = k;
        }
      }
    }
    return last;
  }

  /// The cameras this moment was filmed with, if there are several.
  List<String> get cameras => [
    for (final a in j['angles'] as List? ?? const []) a['asset'] as String,
  ];

  List<int> get beats => (j['beats'] as List? ?? const []).cast();
  List<Map<String, dynamic>> keys(String prop) =>
      ((j['keys'] as Map)[prop] as List? ?? const []).cast();

  double prop(String name) => (props[name] as num).toDouble();

  /// Value at timeline time [t], following the engine's eased keyframes.
  double propAt(String name, int t) {
    final k = keys(name);
    if (k.isEmpty) return prop(name);
    final rel = t - start;
    double v(int i) => (k[i]['v'] as num).toDouble();
    int at(int i) => k[i]['t'];
    if (rel <= at(0)) return v(0);
    for (var i = 1; i < k.length; i++) {
      if (rel < at(i)) {
        final f = (rel - at(i - 1)) / (at(i) - at(i - 1));
        final e = switch (easeOf(k[i - 1])) {
          'steady' => f,
          'speeding' => f * f,
          'slowing' => f * (2 - f),
          'hold' => 0.0,
          'own' => alongCurve(handlesOf(k[i - 1]), f),
          _ => f * f * (3 - 2 * f),
        };
        return v(i - 1) + (v(i) - v(i - 1)) * e;
      }
    }
    return v(k.length - 1);
  }

  int sourceTime(int t) {
    final m = media;
    if (m == null || m['frozen'] == true) return m?['source_in'] ?? 0;
    final played = _offset(t - start);
    final offset = m['reversed'] == true ? _offset(duration) - played : played;
    return (m['source_in'] as int) + offset.round();
  }

  /// How much of its file the clip plays.
  int get used => _offset(duration).round();

  double _offset(int rel) {
    final c = media!['curve'] as List? ?? const [];
    return c.isEmpty
        ? rel * speed
        : duration * curveArea(curve, rel / duration);
  }

  /// When the source moment [src] plays. The inverse of [sourceTime].
  int timeOfSource(int src) {
    var lo = start, hi = end;
    final falls = media!['reversed'] == true;
    while (hi - lo > flicks ~/ 2000) {
      final mid = (lo + hi) ~/ 2;
      if ((sourceTime(mid) < src) != falls) {
        lo = mid;
      } else {
        hi = mid;
      }
    }
    return (lo + hi) ~/ 2;
  }

  /// Beats from [from] to [to] on the timeline, as timeline times.
  Iterable<int> beatsBetween(int from, int to) sync* {
    if (beats.isEmpty) return;
    var a = sourceTime(from.clamp(start, end));
    var b = sourceTime(to.clamp(start, end));
    if (a > b) (a, b) = (b, a);
    for (var i = lowerBound(beats, a); i < beats.length && beats[i] < b; i++) {
      yield timeOfSource(beats[i]);
    }
  }
}

/// Area under a speed ramp from 0 to [x]; its ends extend unchanged outside 0..1.
/// Mirrors `curve_area` in the engine.
double curveArea(List<(double, double)> c, double x) {
  if (x <= 0) return x * c.first.$2;
  var sum = 0.0;
  for (var i = 1; i < c.length && x > c[i - 1].$1; i++) {
    final (x0, y0) = c[i - 1];
    final (x1, y1) = c[i];
    final to = math.min(x, x1);
    sum += (to - x0) * (y0 + y0 + (y1 - y0) * (to - x0) / (x1 - x0)) / 2;
  }
  return sum + math.max(0, x - 1) * c.last.$2;
}

/// The makers that the libraries ask to name, for what is in the film.
List<String> creditsOf(Session s) => {
  for (final t in s.tracks)
    for (final c in t.clips)
      if (s.assetOf(c)?.credit case final String x when x.isNotEmpty) x,
}.toList();

class Strip {
  Strip(this.image, this.tiles);
  final ui.Image image;
  final int tiles;
}

class Status {
  const Status({this.short = 0, this.errors = const []});
  final int short;
  final List<String> errors;
}

/// How captions look until they are restyled.
const captionStyle = {
  'size': 0.06,
  'background': [0.07, 0.07, 0.09, 0.8],
};

enum ExportPhase { idle, running, done, failed }

/// The one open project, as the interface sees it. The engine owns the truth; every
/// edit returns the new state.
class Session extends ChangeNotifier {
  Session(this.engine) {
    options = (engine.call('options') as Map).cast();
    final chosen = engine.call('settings') as Map;
    previewQuality = ValueNotifier(chosen['quality']);
    lightCopies = ValueNotifier(chosen['proxies']);
    hard = ValueNotifier(chosen['hard']);
    keys = ValueNotifier((chosen['keys'] as Map).cast());
    language.value = chosen['language'];
    onStrain(({heat, memory = false}) {
      run('strain', {'heat': heat, 'memory': memory}, true);
    });
    _readLooks();
    _timer = Timer.periodic(const Duration(milliseconds: 120), (_) => poll());
    screenRecorder(options['screen'] == true).then((by) {
      screenBy = by;
      notifyListeners();
    }, onError: (_) {});
  }

  final Engine engine;
  late Map<String, dynamic> options;
  late final Timer _timer;

  Map<String, dynamic>? project;
  int duration = 0, frame = flicks ~/ 30;
  bool canUndo = false, canRedo = false;
  String? _selected;
  bool saved = true;
  int _group = 0;

  final playhead = ValueNotifier<int>(0);
  final playing = ValueNotifier<bool>(false);
  final bounds = ValueNotifier<List<Map<String, dynamic>>>(const []);
  final status = ValueNotifier<Status>(const Status());

  /// Settings, kept by the engine.
  late final ValueNotifier<int> previewQuality;
  late final ValueNotifier<bool> lightCopies;

  /// Keys chosen for actions, see `keys.dart`.
  late final ValueNotifier<Map<String, String>> keys;

  /// Whether the graphics chip may decode videos, and whether it could, if that is known.
  late final ValueNotifier<bool> hard;
  bool? get hardWorks => (run('settings') as Map?)?['hard_works'];
  final exportPhase = ValueNotifier(ExportPhase.idle);
  final exportProgress = ValueNotifier<double>(0);
  String exportNote = '';

  /// Films still to be made after this one, when several are made at once.
  final _queue = <({String id, String name, Map<String, dynamic> settings})>[];
  final _made = <String>[], _missed = <String>[];
  int _several = 0;

  /// Which of several films is being made, such as "2 of 3: Trip".
  String get exporting =>
      _several == 0 ? '' : '${_several - _queue.length} of $_several: $_now';
  String _now = '';

  /// The charts of the colours on screen, while they are shown.
  final scopes = ValueNotifier<Map<String, dynamic>?>(null);

  /// Everything is darker, so that light brighter than white can be seen.
  final dim = ValueNotifier(false);
  void setDim(bool on) {
    if (run('dim', {'on': on}, true) != null) dim.value = on;
  }

  bool _measuring = false;
  int _measured = -1;
  void measure(bool on) {
    _measuring = on;
    _measured = -1;
    if (!on) scopes.value = null;
  }

  /// Seconds of the screen recorded so far.
  final screen = ValueNotifier<double?>(null);
  ScreenBy? screenBy;
  int _screenAt = 0;
  Timer? _phone;

  /// Seconds recorded and loudness 0..1 while the microphone is on.
  final recording = ValueNotifier<(double, double)?>(null);

  /// How loud the left and right are now; above 1 is more than can be played.
  final loud = ValueNotifier<(double, double)>((0, 0));

  /// Whether anything was too loud since playback began or this was looked at.
  final tooLoud = ValueNotifier(false);

  /// Whether better sound is still being worked out for the preview.
  final preparing = ValueNotifier<bool>(false);
  final findingBeats = ValueNotifier<bool>(false);

  /// The sound being tried out: a file's id or the name of an effect.
  final trial = ValueNotifier<String?>(null);

  /// How far looking through the pictures is, 0..1, while it runs.
  final studying = ValueNotifier<double?>(null);
  final findingSubject = ValueNotifier<bool>(false);

  /// Whether something is being looked for in a clip: movement, pauses, new shots.
  final findingKeys = ValueNotifier<bool>(false);

  /// How far writing or reading a project file is, 0..1, while it runs.
  final packing = ValueNotifier<double?>(null);

  /// While all projects are saved into a folder or brought back: which one, of how many, and
  /// its name.
  final moving = ValueNotifier<(int, int, String)?>(null);

  /// Who waits for the project file that is being written or read.
  Completer<Map<String, dynamic>>? _waiting;

  /// Whether something runs that a new project would get in the way of.
  bool get isBusy =>
      exportPhase.value == ExportPhase.running ||
      making.value ||
      moving.value != null ||
      packing.value != null ||
      recording.value != null ||
      screen.value != null;

  /// Lines that show what phones and apps cover.
  final guides = ValueNotifier<bool>(false);

  /// The clip whose mask is being drawn on the picture, and its corners so far: from
  /// the middle of the clip, with its edges at 1.
  final drawing = ValueNotifier<String?>(null);
  final outline = ValueNotifier<List<Offset>>(const []);
  String _drawGroup = '';

  /// The clip that something is being taken out of, the lines painted over it so far (their
  /// width in heights of the canvas, their points from its middle), and the brush.
  final painting = ValueNotifier<String?>(null);
  final painted = ValueNotifier<List<(double, List<Offset>)>>(const []);
  final brush = ValueNotifier<double>(0.1);

  /// The clip whose corners are being put in place.
  final pinning = ValueNotifier<String?>(null);

  /// The clip whose picture is about to be tapped, for the colour to remove.
  final choosing = ValueNotifier<String?>(null);

  /// Whether better colours are being worked out.
  final colouring = ValueNotifier<bool>(false);

  /// Whether a first cut is being made.
  final drafting = ValueNotifier<bool>(false);

  /// Ends whatever is being done by hand on the picture.
  void _handsOff(String? id) {
    if (drawing.value != null && drawing.value != id) finishDrawing();
    if (painting.value != id) stopPainting();
    if (pinning.value != id) pinning.value = null;
    if (choosing.value != id) choosing.value = null;
  }

  Map<String, dynamic> _before = const {}, _keysBefore = const {};

  /// What was said in a clip, word by word, once it has been heard.
  void Function(Clip, List<Cue>) heardWords = (_, _) {};

  /// How far writing captions is, 0..1, while it runs.
  final transcribing = ValueNotifier<double?>(null);
  final speaking = ValueNotifier<bool>(false);

  /// Whether a template is being filled.
  final making = ValueNotifier<bool>(false);

  /// Whether music is being composed.
  final composing = ValueNotifier<bool>(false);

  /// Clips as they were when they were copied. They may go into another project.
  final copied = ValueNotifier<List<Clip>>(const []);

  /// Colour looks from files, for all projects.
  final looks = ValueNotifier<List<({String id, String name})>>(const []);

  /// On a phone: whether a tap adds a clip to the selection.
  final picking = ValueNotifier<bool>(false);

  final thumbs = <String, Strip>{};
  final peaks = <String, Uint8List>{};
  int peakRate = 50;
  final missing = <String>{};

  /// Short messages for the user.
  final _messages = StreamController<String>.broadcast();
  Stream<String> get messages => _messages.stream;
  void say(String m) => _messages.add(m);

  bool get isOpen => project != null;
  String get name => project!['name'];
  int get width => project!['width'];
  int get height => project!['height'];
  double get fps => project!['fps_num'] / project!['fps_den'];
  Map<String, Asset> get assets => (project!['assets'] as Map).cast();
  List<Track> get tracks => (project!['tracks'] as List).cast<Track>();
  Iterable<Clip> get clips => tracks.expand((t) => t.clips);
  bool get isEmpty => duration == 0;

  String? get selected => _selected;
  set selected(String? id) {
    if (id == _selected && _others.isEmpty) return;
    _handsOff(id);
    _selected = id;
    _others.clear();
    _addMates();
    if (id == null) picking.value = false;
    notifyListeners();
  }

  /// Selects this one alone, even if it is joined with others.
  void selectOnly(String id) {
    _selected = id;
    _others.clear();
    notifyListeners();
  }

  /// Whatever is joined with a selected clip is selected too.
  void _addMates() {
    if (_selected == null || project == null) return;
    final groups = {for (final c in selection) ?c.group};
    if (groups.isEmpty) return;
    _others.addAll([
      for (final c in clips)
        if (groups.contains(c.group) && c.id != _selected) c.id,
    ]);
  }

  bool get joined => selection.any((c) => c.group != null);
  void join() => edit('group', {
    'clips': [for (final c in selection) c.id],
  });
  void part() => edit('ungroup', {
    'clips': [for (final c in selection) c.id],
  });

  /// Makes one clip of all that are selected, and the other way round.
  void combine() {
    final ids = [for (final c in selection) c.id];
    if (edit('wrap', {'clips': ids})) picking.value = false;
  }

  /// Shows the selected clips at the same time.
  void arrange(String layout) {
    final ids = [for (final c in selection) c.id];
    if (!edit('arrange', {'clips': ids, 'layout': layout})) return;
    final c = clip;
    if (c != null) seek(c.start);
  }

  void takeApart(Clip c) => edit('unwrap', {'clip': c.id});

  /// The combined clip whose own clips are being edited, as it was in the film.
  Clip? get inside => _inside;
  Clip? _inside;

  /// Goes inside a combined clip: its clips are the timeline until [goBack].
  void goInside(Clip c) {
    finishDrawing();
    final at = playhead.value - c.start + (c.content['from'] as int);
    final r = run('go_inside', {'clip': c.id});
    if (r == null) return;
    selected = null;
    _inside = c;
    _apply(r);
    seek(at);
  }

  void goBack() {
    final was = _inside;
    if (was == null) return;
    finishDrawing();
    final at = playhead.value;
    final r = run('go_back');
    if (r == null) return;
    selected = null;
    _inside = null;
    _apply(r);
    final now = find(was.id);
    seek(
      now == null
          ? was.start
          : (now.start - (now.content['from'] as int) + at).clamp(
              now.start,
              now.end - frame,
            ),
    );
  }

  /// Clips selected besides [selected].
  final _others = <String>{};
  bool isSelected(String id) => id == _selected || _others.contains(id);
  bool get several => _others.isNotEmpty;

  /// Everything selected, in the order it plays.
  List<Clip> get selection => [
    for (final t in project == null ? const <Track>[] : tracks)
      for (final c in t.clips)
        if (isSelected(c.id)) c,
  ]..sort((a, b) => a.start.compareTo(b.start));

  /// Adds a clip to the selection or takes it out.
  void toggle(String id) {
    final mates = {
      for (final c in clips)
        if (c.group != null && c.group == find(id)?.group) c.id,
    };
    if (mates.length > 1) {
      final on = isSelected(id);
      _others.removeAll(mates);
      if (mates.contains(_selected)) _selected = null;
      if (!on) _others.addAll(mates);
      if (_selected == null) {
        _selected = _others.firstOrNull;
        _others.remove(_selected);
      }
      if (_selected == null) picking.value = false;
      return notifyListeners();
    }
    if (_selected == null) {
      _selected = id;
    } else if (id == _selected) {
      _selected = _others.firstOrNull;
      _others.remove(_selected);
    } else if (!_others.remove(id)) {
      _others.add(id);
    }
    // With nothing selected the next tap begins anew.
    if (_selected == null) picking.value = false;
    notifyListeners();
  }

  void selectAll() {
    final all = [
      for (final t in tracks)
        if (!t.locked)
          for (final c in t.clips) c.id,
    ];
    if (all.isEmpty) return;
    if (!all.contains(_selected)) _selected = all.first;
    _others
      ..clear()
      ..addAll(all)
      ..remove(_selected);
    notifyListeners();
  }

  Clip? get clip => find(_selected);
  Clip? find(String? id) {
    if (id == null || project == null) return null;
    for (final c in clips) {
      if (c.id == id) return c;
    }
    return null;
  }

  Track trackOf(Clip c) =>
      tracks.firstWhere((t) => t.clips.any((x) => x.id == c.id));
  Asset? assetOf(Clip c) => assets[c.media?['asset']];

  /// What looks are applied to: the selected picture, else the main clip on screen.
  Clip? get target {
    final c = clip;
    if (c != null && trackOf(c).kind != 'audio') return c;
    if (project == null) return null;
    final t = playhead.value;
    for (final c in tracks.first.clips) {
      if (t >= c.start && t < c.end) return c;
    }
    return tracks.first.clips.lastOrNull;
  }

  // ---- Looks from files ----

  void _readLooks() => looks.value = [
    for (final l in (run('looks') as List?) ?? const [])
      (id: l['id'], name: l['name']),
  ];

  /// Keeps a `.cube` file as a look and gives it to [c].
  void addLook(String name, String text, Clip? c) {
    final id = run('add_look', {'name': name, 'text': text});
    if (id == null) return;
    _readLooks();
    if (c != null) setPropRaw(c, 'lut', id as String);
  }

  void deleteLook(String id) {
    if (run('delete_look', {'id': id}, true) == null) return;
    _readLooks();
    final once = group();
    for (final c in project == null ? const <Clip>[] : [...clips]) {
      if (c.props['lut'] == id) setPropRaw(c, 'lut', '', once);
    }
  }

  // ---- Markers ----

  List<int> get markers => (project?['markers'] as List? ?? const []).cast();
  void toggleMarker() => edit('marker', {'at': playhead.value});

  /// Goes to the next marker, or the one before.
  void toMarker({required bool back}) {
    final now = playhead.value;
    final to = back
        ? markers.where((t) => t < now).lastOrNull
        : markers.where((t) => t > now).firstOrNull;
    if (to != null) seek(to);
  }

  // ---- Commands ----

  /// Runs a command, turning engine refusals into a message.
  /// With [answer], commands that return nothing answer true.
  dynamic run(
    String cmd, [
    Map<String, dynamic> args = const {},
    bool answer = false,
  ]) {
    try {
      final r = engine.call(cmd, args);
      return answer ? r ?? true : r;
    } on EngineError catch (e) {
      say(sentence(e.message));
      return null;
    }
  }

  bool _apply(dynamic s) {
    if (s == null) return false;
    final were = several;
    final next = (s['project'] as Map).cast<String, dynamic>();
    if (project != null) _fill(next, project!);
    project = next;
    _rev = s['rev'];
    duration = s['duration'];
    frame = s['frame'];
    canUndo = s['undo'];
    canRedo = s['redo'];
    if (s['select'] case final String id) {
      if (!isSelected(id)) {
        _others.clear();
      } else if (id != _selected) {
        _others.remove(id);
        _others.add(_selected!);
      }
      _selected = id;
    }
    _others.removeWhere((id) => find(id) == null);
    if (find(_selected) == null) {
      _selected = _others.firstOrNull;
      _others.remove(_selected);
    }
    // Selecting several is over once an edit leaves one of them, or none.
    if (_selected == null || (were && !several)) picking.value = false;
    if (drawing.value != null && find(drawing.value) == null) {
      drawing.value = null;
    }
    if (find(painting.value) == null) stopPainting();
    if (find(pinning.value) == null) pinning.value = null;
    if (find(choosing.value) == null) choosing.value = null;
    notifyListeners();
    return true;
  }

  /// Which state this is, if the engine can answer the next edit with only what it changes.
  int? _rev;

  /// Puts in what the engine left out because it is as it was [before].
  static void _fill(Map<String, dynamic> next, Map<String, dynamic> before) {
    next['assets'] ??= before['assets'];
    late final known = {
      for (final t in before['tracks'] as List)
        for (final c in t['clips'] as List) c['id']: c,
    };
    for (final t in next['tracks'] as List) {
      final clips = t['clips'] as List;
      for (var i = 0; i < clips.length; i++) {
        if (clips[i] is String) clips[i] = known[clips[i]];
      }
    }
  }

  /// Starts a drag: edits that share the returned group become one undo step.
  String group() => 'g${_group++}';

  bool edit(String op, Map<String, dynamic> args, [String group = '']) =>
      _change(
        run('edit', {
          'edit': {'op': op, ...args},
          'group': group,
          'have': _rev,
        }),
      );

  /// Like [_apply], for what the engine saves a moment later. Null if it refused.
  bool _change(dynamic s) {
    if (s != null) saved = false;
    return _apply(s);
  }

  void undo() => canUndo ? _change(run('undo', {'have': _rev})) : null;
  void redo() => canRedo ? _change(run('redo', {'have': _rev})) : null;

  /// Changes one property, writing a keyframe when that property is animated.
  void setProp(Clip c, String name, Object value, [String group = '']) {
    if (value is num && c.keys(name).isNotEmpty) {
      final at = playhead.value.clamp(c.start, c.end);
      edit('key', {
        'clip': c.id,
        'prop': name,
        'at': at,
        'value': value,
      }, group);
    } else {
      edit('props', {
        'clip': c.id,
        'patch': {name: value},
      }, group);
    }
  }

  /// Changes several numbers in one go, writing keyframes for those that are animated.
  void setProps(Clip c, Map<String, double> values, [String group = '']) {
    final plain = {
      for (final e in values.entries)
        if (c.keys(e.key).isEmpty) e.key: e.value,
    };
    if (plain.isNotEmpty) {
      edit('props', {'clip': c.id, 'patch': plain}, group);
    }
    for (final e in values.entries) {
      if (!plain.containsKey(e.key)) setProp(c, e.key, e.value, group);
    }
  }

  /// Changes a property that never has keyframes, such as a time.
  void setPropRaw(Clip c, String name, Object value, [String group = '']) =>
      edit('props', {
        'clip': c.id,
        'patch': {name: value},
      }, group);

  /// The keyframe under the playhead, or null.
  Map<String, dynamic>? keyHere(Clip c, String name) {
    for (final k in c.keys(name)) {
      if (((k['t'] as int) + c.start - playhead.value).abs() < frame ~/ 2 + 1) {
        return k;
      }
    }
    return null;
  }

  void toggleKey(Clip c, String name) {
    final at = playhead.value;
    if (keyHere(c, name) != null) {
      edit('remove_key', {'clip': c.id, 'prop': name, 'at': at});
    } else {
      edit('key', {
        'clip': c.id,
        'prop': name,
        'at': at,
        'value': c.propAt(name, at),
      });
    }
  }

  void splitHere() {
    final t = playhead.value;
    final c = clip ?? target;
    if (c != null) edit('split', {'clip': c.id, 'at': t});
  }

  void deleteSelected() {
    if (_selected != null) {
      edit('delete', {
        'clips': [for (final c in selection) c.id],
      });
    }
  }

  void copy() {
    final list = selection;
    if (list.isEmpty) return;
    copied.value = list;
    _copiedFromMain = {
      for (final c in list)
        if (trackOf(c).kind == 'main') c.id,
    };
    say(list.length == 1 ? 'Copied' : 'Copied ${list.length} clips');
  }

  Set<String> _copiedFromMain = {};

  /// Puts copies at the playhead, as far from each other as they were.
  void paste() {
    final list = copied.value;
    if (list.isEmpty) return;
    final g = group(), first = list.first.start, now = playhead.value;
    // One clip from the main track goes over it if something there is being worked on.
    final over =
        list.length == 1 && clip != null && trackOf(clip!).kind != 'main';
    var at = _insertAt();
    final made = <String>[];
    for (final c in list) {
      final main = _copiedFromMain.contains(c.id) && !over;
      final done = edit('paste', {
        'from': c,
        'at': main ? at : now + c.start - first,
        'main': main,
      }, g);
      if (!done) break;
      made.add(_selected!);
      if (main) at = clip!.end;
    }
    _others.addAll(made.where((id) => id != _selected));
    notifyListeners();
  }

  void pasteLook() {
    if (copied.value.isEmpty) return;
    final g = group();
    for (final c in selection) {
      edit('paste_look', {'clip': c.id, 'from': copied.value.first}, g);
    }
  }

  // ---- Projects ----

  List<Map<String, dynamic>> projects() =>
      ((run('projects') as List?) ?? const []).cast();

  bool create(String name, int w, int h) {
    return _opened(
      run('create', {'name': name, 'width': w, 'height': h, 'fps': 30}),
    );
  }

  bool open(String id) => _opened(run('open', {'id': id}));

  bool _opened(dynamic s) {
    for (final t in thumbs.values) {
      t.image.dispose();
    }
    thumbs.clear();
    peaks.clear();
    missing.clear();
    reading.value = 0;
    recording.value = null;
    findingBeats.value = false;
    findingSubject.value = false;
    findingKeys.value = false;
    colouring.value = false;
    composing.value = false;
    _replace = null;
    trial.value = null;
    studying.value = null;
    transcribing.value = null;
    _selected = null;
    _others.clear();
    picking.value = false;
    playhead.value = 0;
    saved = true;
    return _apply(s);
  }

  void close() {
    finishDrawing();
    stopRecording();
    run('close');
    project = null;
    _inside = null;
    _selected = null;
    _others.clear();
    bounds.value = const [];
    notifyListeners();
  }

  void relinked(String asset) {
    missing.remove(asset);
    thumbs.remove(asset)?.image.dispose();
    peaks.remove(asset);
    _apply(run('state'));
  }

  /// How many files are still being read to be added.
  final reading = ValueNotifier<int>(0);

  /// Counts what the person chose and has come onto the timeline.
  final added = ValueNotifier<int>(0);

  /// Where the next of several files goes, and the undo step they share.
  int? _addNext;
  String _addGroup = '';
  bool _shownFirst = false;

  /// Whether only the sound of a video is wanted.
  bool _soundOnly = false;
  bool _addWhenReady = false;
  bool _keepSelection = false;
  int? _addAt;

  /// Music and stickers from the internet, and what of them is already here.
  Online online = Online();
  final fetched = <Uri, String>{};

  /// Whether it goes over the film at the playhead, as stickers do.
  bool _over = false;
  String? _replace;

  /// Imports a file and puts it in the place of a clip's own.
  void replace(Clip c, String path) {
    import([path]);
    _replace = c.id;
  }

  /// With [addToTimeline] they go to its end one after the other, with [here] to the playhead.
  /// With [at], sound goes there. With [soundOnly], only the sound of videos is added.
  /// With [keepSelection], what is added does not take the selection from the clip being worked
  /// on.
  void import(
    List<String> paths, {
    bool addToTimeline = false,
    int? at,
    bool keepSelection = false,
    bool over = false,
    bool here = false,
    bool soundOnly = false,
  }) {
    if (paths.isEmpty) return;
    _over = over;
    _soundOnly = soundOnly;
    _keepSelection = keepSelection;
    _addWhenReady = addToTimeline || here || soundOnly || at != null || over;
    _addNext = here ? _insertAt() : null;
    _shownFirst = false;
    _addGroup = group();
    if (_addWhenReady) reading.value = paths.length;
    _addAt = at;
    _replace = null;
    run('import', {'paths': paths});
  }

  final _cutting = <String, Completer<void>>{};

  /// Makes a small PNG of a picture's file, or of only the person in it, at [to].
  Future<void> cutOut(String from, String to, {required bool person}) {
    final wait = _cutting[to] = Completer<void>();
    try {
      engine.call('cut_out', {'path': from, 'to': to, 'person': person});
    } on EngineError catch (e) {
      _cutting.remove(to);
      wait.completeError(e);
    }
    return wait.future;
  }

  void addMedia(Asset a, {bool overlay = false}) {
    // On the main track new clips follow the one under the playhead.
    final at = a.kind == 'audio' || overlay ? playhead.value : _insertAt();
    if (edit('add_media', {'asset': a.id, 'at': at, 'overlay': overlay})) {
      added.value++;
    }
  }

  /// How often a file is on the timeline.
  int uses(Asset a) =>
      clips.where((c) => c.media != null && c.media!['asset'] == a.id).length;

  int _insertAt() {
    final t = playhead.value;
    for (final c in tracks.first.clips) {
      if (t < c.end) return t < c.start + c.duration ~/ 2 ? c.start : c.end;
    }
    return duration;
  }

  // ---- Playback ----

  void seek(int t) {
    t = t.clamp(0, duration) ~/ frame * frame;
    playhead.value = t;
    engine.call('seek', {'t': t});
  }

  void togglePlay() {
    if (!playing.value) tooLoud.value = false;
    run(playing.value ? 'pause' : 'play');
    poll();
  }

  /// Starts a voice-over at the playhead, or another take of [again]. [silent] mutes the film
  /// meanwhile.
  Future<bool> record({required bool silent, Clip? again}) async {
    try {
      if (!await allowMicrophone()) {
        say('Allow the microphone for ClipCraft in the phone settings first');
        return false;
      }
    } on FileSystemException catch (e) {
      say(e.message);
      return false;
    }
    if (project == null || recording.value != null) return false;
    try {
      engine.call('record', {'silent': silent, 'again': again?.id});
    } on EngineError catch (e) {
      say(sentence(e.message));
      return false;
    }
    recording.value = (0, 0);
    return true;
  }

  void stopRecording({bool discard = false}) {
    if (recording.value == null) return;
    recording.value = null;
    saved = discard && saved;
    _apply(run('stop_recording', {'discard': discard}));
    poll();
  }

  /// Starts recording the screen. What was filmed goes to the playhead.
  Future<bool> recordScreen({required bool sound}) async {
    if (project == null || screen.value != null || screenBy == null) {
      return false;
    }
    if (playing.value) run('pause');
    _screenAt = playhead.value;
    try {
      if (sound && !await allowMicrophone()) {
        say('Allow the microphone for ClipCraft in the phone settings first');
        return false;
      }
      if (screenBy != ScreenBy.engine && !await startScreen(sound: sound)) {
        return false;
      }
      if (screenBy == ScreenBy.phone) {
        final began = DateTime.now();
        _phone = Timer.periodic(const Duration(seconds: 1), (_) async {
          if (screen.value == null) return;
          screen.value = DateTime.now().difference(began).inMilliseconds / 1000;
          // It was ended from the notification.
          if (!await screenRuns()) stopScreenRecording();
        });
      } else {
        engine.call('record_screen', {
          'pushed': screenBy == ScreenBy.desktop,
          'sound': sound,
        });
      }
    } on FileSystemException catch (e) {
      say(e.message);
      return false;
    } on EngineError catch (e) {
      say(sentence(e.message));
      if (screenBy == ScreenBy.desktop) unawaited(stopScreen(keep: false));
      return false;
    }
    screen.value = 0;
    return true;
  }

  Future<void> stopScreenRecording({bool discard = false}) async {
    if (screen.value == null) return;
    screen.value = null;
    _phone?.cancel();
    if (screenBy != ScreenBy.phone) run('stop_screen', {'discard': discard});
    if (screenBy == ScreenBy.engine) return;
    try {
      final path = await stopScreen(keep: !discard);
      if (screenBy == ScreenBy.phone && !discard) {
        path == null
            ? say('Nothing was recorded')
            : import([path], at: _screenAt);
      }
    } on FileSystemException catch (e) {
      say(e.message);
    }
  }

  void findBeats(Clip c) {
    if (run('find_beats', {'clip': c.id}, true) != null) {
      findingBeats.value = true;
    }
  }

  /// Reframes [c] so that the person in it stays in view.
  void follow(Clip c) {
    if (run('find_subject', {'clip': c.id}, true) != null) {
      findingSubject.value = true;
    }
  }

  /// Makes [c] move with what is beneath it at the playhead.
  void followObject(Clip c, {bool resize = false, bool turn = false}) {
    final args = {
      'clip': c.id,
      'at': playhead.value,
      'resize': resize,
      'turn': turn,
    };
    if (run('follow_object', args, true) != null) findingKeys.value = true;
  }

  /// Lowers [c] wherever other sound plays.
  void makeWay(Clip c) {
    if (run('make_way', {'clip': c.id}, true) != null) findingKeys.value = true;
  }

  /// Shows the whole picture so that a mask can be drawn on it.
  void startDrawing(Clip c) {
    if (playing.value) togglePlay();
    final t = playhead.value;
    if (t < c.start || t >= c.end) seek(c.start);
    _drawGroup = group();
    outline.value = c.props['mask'] == 'drawn' ? _cornersOf(c) : const [];
    // Corners are set where they are seen, so whatever moved the mask starts anew.
    const reset = {
      'mask_x': 0,
      'mask_y': 0,
      'mask_rotation': 0,
      'mask_size': 0.5,
    };
    const place = {'x': 0, 'y': 0, 'scale': 1, 'rotation': 0};
    final all = {...reset, if (c.isLayer) ...place};
    _before = {
      for (final k in ['mask', 'opacity', ...all.keys]) k: c.props[k],
    };
    _keysBefore = {
      for (final k in ['opacity', ...all.keys]) k: c.keys(k),
    };
    clearKeys(c, _keysBefore.keys.toList(), _drawGroup);
    edit('props', {
      'clip': c.id,
      // What a layer does to the film would hide what to draw around.
      'patch': {'mask': 'none', ...all, if (c.isLayer) 'opacity': 0},
    }, _drawGroup);
    drawing.value = c.id;
  }

  /// The corners of a drawn mask where they are seen now, in the clip's own frame.
  List<Offset> _cornersOf(Clip c) {
    double at(String k) => c.propAt(k, playhead.value);
    final own = c.isLayer;
    final size = at('mask_size') * 2 * (own ? at('scale') : 1);
    final a =
        (at('mask_rotation') + (own ? at('rotation') : 0)) * math.pi / 180;
    final mid = Offset(
      at('mask_x') + (own ? 2 * at('x') : 0),
      at('mask_y') + (own ? 2 * at('y') : 0),
    );
    final b = bounds.value.where((b) => b['id'] == c.id).lastOrNull;
    // Turning happens in square pixels.
    final shape = own || b == null
        ? width / height
        : (b['w'] as num) * width / ((b['h'] as num) * height);
    return [
      for (final p in c.props['mask_points'] as List)
        () {
          final x = (p[0] as num) * size * shape, y = (p[1] as num) * size;
          return mid +
              Offset(
                (x * math.cos(a) - y * math.sin(a)) / shape,
                x * math.sin(a) + y * math.cos(a),
              );
        }(),
    ];
  }

  /// Cuts along the corners; with fewer than three, or if [keep] is false, nothing changes.
  void finishDrawing({bool keep = true}) {
    final id = drawing.value;
    if (id == null) return;
    drawing.value = null;
    if (find(id) == null) return;
    final done = keep && outline.value.length > 2;
    if (!done) {
      edit('props', {'clip': id, 'patch': _before}, _drawGroup);
      edit('set_keys', {'clip': id, 'keys': _keysBefore}, _drawGroup);
      return;
    }
    // A layer is placed by the middle of its shape, which is also what follows things.
    var mid = Offset.zero;
    if (find(id)!.isLayer) {
      final x = [for (final p in outline.value) p.dx]..sort();
      final y = [for (final p in outline.value) p.dy]..sort();
      mid = Offset(x.first + x.last, y.first + y.last) / 2;
    }
    edit('props', {
      'clip': id,
      'patch': {
        'mask': 'drawn',
        'opacity': _before['opacity'],
        'mask_points': [
          for (final p in outline.value)
            [
              (p.dx - mid.dx).clamp(-2.0, 2.0),
              (p.dy - mid.dy).clamp(-2.0, 2.0),
            ],
        ],
        if (mid != Offset.zero) ...{'x': mid.dx / 2, 'y': mid.dy / 2},
      },
    }, _drawGroup);
    edit('set_keys', {
      'clip': id,
      'keys': {'opacity': _keysBefore['opacity']},
    }, _drawGroup);
  }

  void startPainting(Clip c) {
    _handsOff(null);
    if (playing.value) togglePlay();
    final t = playhead.value;
    if (t < c.start || t >= c.end) seek(c.start);
    painted.value = const [];
    painting.value = c.id;
  }

  void stopPainting() {
    painting.value = null;
    painted.value = const [];
  }

  /// Takes what is painted over out of the picture. With [moves] it is followed.
  void takeOut({required bool moves}) {
    final id = painting.value;
    if (id == null || painted.value.isEmpty) return;
    final done = _apply(
      run('take_out', {
        'clip': id,
        'at': playhead.value,
        'strokes': [
          for (final (size, points) in painted.value)
            {
              'size': size,
              'points': [
                for (final p in points) [p.dx, p.dy],
              ],
            },
        ],
        'moves': moves,
        'more': true,
      }),
    );
    if (done) stopPainting();
  }

  static const flatCorners = [
    Offset(-1, -1),
    Offset(1, -1),
    Offset(1, 1),
    Offset(-1, 1),
  ];

  /// Where the corners of [c] are pinned, or where they are by themselves.
  static List<Offset> cornersOf(Clip c) {
    final pin = c.props['pin'] as List;
    if (pin.length != 4) return flatCorners;
    return [
      for (final p in pin)
        Offset((p[0] as num).toDouble(), (p[1] as num).toDouble()),
    ];
  }

  void startPinning(Clip c) {
    _handsOff(null);
    if (playing.value) togglePlay();
    final t = playhead.value;
    if (t < c.start || t >= c.end) seek(c.start);
    // Leaning as well would put the corners somewhere else than where they are dragged.
    if (['tilt_x', 'tilt_y'].any((k) => c.propAt(k, t) != 0)) {
      final g = group();
      clearKeys(c, ['tilt_x', 'tilt_y'], g);
      edit('props', {
        'clip': c.id,
        'patch': {'tilt_x': 0, 'tilt_y': 0},
      }, g);
    }
    pinning.value = c.id;
  }

  /// Better colours for [c], or those of [like].
  void colours(Clip c, [Clip? like]) {
    final args = {'clip': c.id, 'like': like?.id};
    if (run('colours', args, true) != null) colouring.value = true;
  }

  void startPicking(Clip c) {
    selected = c.id;
    _handsOff(null);
    if (playing.value) togglePlay();
    final t = playhead.value;
    if (t < c.start || t >= c.end) seek(c.start);
    choosing.value = c.id;
  }

  /// Removes the colour that is seen at [place], from the middle of the canvas.
  void pickColour(Offset place) {
    final args = {
      'clip': choosing.value,
      'at': playhead.value,
      'place': [place.dx, place.dy],
    };
    choosing.value = null;
    if (run('pick_colour', args, true) != null) colouring.value = true;
  }

  /// The clip directly before [c], which shares a cut with it.
  Clip? before(Clip c) => tracks
      .where((t) => !t.locked && t.clips.any((x) => x.id == c.id))
      .expand((t) => t.clips)
      .where((x) => x.end == c.start)
      .firstOrNull;

  /// Makes a project of the best moments of [paths].
  void draft(
    String name,
    (int, int) size,
    List<String> paths, {
    String? tune,
    String? music,
    required int seconds,
  }) {
    final args = {
      'name': name,
      'width': size.$1,
      'height': size.$2,
      'fps': 30,
      'paths': paths,
      'tune': tune,
      'music': music,
      'length': seconds * flicks,
    };
    if (run('draft', args, true) != null) {
      packing.value = 0;
      making.value = drafting.value = true;
    }
  }

  /// Adds something that changes the film beneath it.
  bool addLayer(Map<String, dynamic> props) =>
      edit('add_layer', {'at': playhead.value, 'props': props});

  /// Ends the clips of the main track on every [every]th beat of a sound.
  void cutToBeat(Clip c, int every) {
    final before = tracks.first.clips.length, was = duration;
    final beats = c.beatsBetween(c.start, c.end).toList();
    if (edit('to_beat', {'beats': beats, 'every': every}) && before > 0) {
      say(
        was == duration
            ? 'The clips already end on the beat, or are too short for it'
            : 'The clips on the main track now end on the beat',
      );
    }
  }

  // ---- Projects as one file ----

  /// Writes the project and its files into one, where the user wants it.
  Future<void> pack() async {
    try {
      final to = await packTarget(name);
      if (to == null) return;
      if (run('pack', {'path': to}, true) != null) packing.value = 0;
    } on FileSystemException catch (e) {
      say(e.message);
    }
  }

  /// Reads or writes a project file and waits for it. Answers with what went wrong, `''` if
  /// it was stopped, or null.
  Future<String?> _packed(String cmd, Map<String, dynamic> args) async {
    final done = _waiting = Completer();
    try {
      engine.call(cmd, args);
      packing.value = 0;
      final e = await done.future;
      if (e['cancelled'] == true) return '';
      return e['error'] as String?;
    } on EngineError catch (e) {
      return e.message;
    } finally {
      _waiting = null;
    }
  }

  /// Saves projects into a new folder inside [folder], one file for each. One that fails does
  /// not stop the others. Answers with how many were saved, and what was not.
  Future<(int, List<String>)> saveAll(
    List<Map<String, dynamic>> all,
    String folder,
    DateTime now,
  ) => _each(
    [for (final p in all) (p['id'] as String, p['name'] as String)],
    () async {
      String two(int v) => '$v'.padLeft(2, '0');
      final day = '${now.year}-${two(now.month)}-${two(now.day)}';
      // The newest is the last in alphabetical order.
      final time = '${two(now.hour)}.${two(now.minute)}.${two(now.second)}';
      return newFolder(folder, 'ClipCraft $day $time');
    },
    (id, name, into, taken) async {
      var own = plainName(name);
      for (var i = 2; !taken.add(own.toLowerCase()); i++) {
        own = '${plainName(name)} $i';
      }
      final to = path.join(
        Platform.isAndroid ? await videosFolder() : into,
        '$own.clipcraft',
      );
      final problem = await _packed('pack', {'path': to, 'project': id});
      if (problem != null) return problem;
      try {
        await putInto(into, to);
      } finally {
        if (Platform.isAndroid) await File(to).delete();
      }
      return null;
    },
  );

  /// Brings back projects from files in such a folder.
  Future<(int, List<String>)> bringBack(List<(String, String)> files) =>
      _each(files, () async => '', (at, name, _, _) async {
        final from = await takeSaved(at);
        return from == null ? '' : _packed('unpack', {'path': from});
      });

  Future<(int, List<String>)> _each(
    List<(String, String)> all,
    Future<String> Function() begin,
    Future<String?> Function(String, String, String, Set<String>) work,
  ) async {
    final taken = <String>{}, missed = <String>[];
    var done = 0;
    if (all.isEmpty) return (0, missed);
    moving.value = (1, all.length, all.first.$2);
    try {
      final into = await begin();
      for (final (i, (id, name)) in all.indexed) {
        moving.value = (i + 1, all.length, name);
        String? problem;
        try {
          problem = await work(id, name, into, taken);
        } on FileSystemException catch (e) {
          problem = e.message;
        }
        if (problem == '') {
          missed.add('Stopped at $name');
          break;
        }
        problem == null
            ? done++
            : missed.add('$name: ${tr(sentence(problem))}');
      }
    } on FileSystemException catch (e) {
      missed.add(tr(e.message));
    } finally {
      moving.value = null;
    }
    return (done, missed);
  }

  Future<void> unpack([String? file]) async {
    try {
      final from = file ?? await pickAny();
      if (from == null) return;
      if (run('unpack', {'path': from}, true) != null) {
        packing.value = 0;
        making.value = true;
      }
    } on FileSystemException catch (e) {
      say(e.message);
    }
  }

  void _find(String cmd, Clip c, [Map<String, dynamic> args = const {}]) {
    if (run(cmd, {'clip': c.id, ...args}, true) != null) {
      findingKeys.value = true;
    }
  }

  /// Makes the selected videos the cameras of one clip.
  void joinCameras() {
    final ids = [for (final c in selection) c.id];
    if (run('line_up', {'clips': ids}, true) != null) findingKeys.value = true;
  }

  /// The clip with several cameras that plays at [t]; the selected one's track comes first.
  Clip? filmedAt(int t) {
    final own = clip == null ? null : trackOf(clip!).id;
    Clip? found;
    for (final track in project == null ? const <Track>[] : tracks) {
      for (final c in track.clips) {
        if (c.cameras.isEmpty || t < c.start || t >= c.end) continue;
        if (track.id == own) return c;
        found ??= c;
      }
    }
    return found;
  }

  /// Shows another camera from the playhead on.
  void showCamera(int i) {
    final c = filmedAt(playhead.value);
    if (c == null || i >= c.cameras.length) return;
    edit('angle', {'clip': c.id, 'at': playhead.value, 'angle': i});
  }

  /// Cuts out where nobody speaks for at least [least] seconds.
  void cutPauses(Clip c, double least) =>
      _find('find_pauses', c, {'least': timeOf(least)});
  void splitScenes(Clip c) => _find('find_scenes', c);

  /// Sets the volume so that clips are equally loud.
  void matchLevel(Clip c, {bool all = false}) =>
      _find('match_level', c, {'all': all});

  void _found(Map<String, dynamic> e) {
    final id = e['clip'];
    if (find(id) == null) return;
    if (e['error'] case final String m) return say(sentence(m));
    if (e['spans'] case final List spans) {
      if (spans.isEmpty) return say('No pauses were found in this clip');
      var gone = 0;
      for (final x in spans) {
        gone += (x[1] - x[0]) as int;
      }
      if (edit('cut_out', {'clip': id, 'spans': spans})) {
        say(
          'Pauses cut out: ${spans.length}, ${secondsOf(gone).toStringAsFixed(1)} s in all',
        );
      }
    }
    if (e['times'] case final List times) {
      if (times.isEmpty) return say('This clip is one single shot');
      if (edit('split_many', {'clip': id, 'times': times})) {
        say('Split at every new shot. Shots: ${times.length + 1}');
      }
    }
    if (e['volumes'] case final Map volumes) {
      if (volumes.isEmpty) return say('Nothing to hear was found');
      final g = group();
      volumes.forEach((id, v) {
        edit('props', {
          'clip': id,
          'patch': {'volume': v},
        }, g);
      });
      say('Volume evened out. Clips: ${volumes.length}');
    }
  }

  /// Removes all keyframes of these properties.
  void clearKeys(Clip c, List<String> props, [String group = '']) =>
      edit('set_keys', {
        'clip': c.id,
        'keys': {for (final p in props) p: <Object>[]},
      }, group);

  /// Starts or stops playing one sound by itself.
  void tryOut({String? asset, String? sound, String? music, String? file}) {
    final id = asset ?? sound ?? music ?? file;
    if (trial.value == id) {
      run('stop_trial');
    } else if (run('try_out', {
          'asset': asset,
          'sound': sound,
          'music': music,
          'file': file,
        }, true) !=
        null) {
      trial.value = id;
    }
  }

  void addSound(String sound) {
    run('stop_trial');
    _change(run('add_sound', {'sound': sound, 'at': playhead.value}));
  }

  /// Composes music from the playhead to the end of the film.
  void addMusic(String music) {
    run('stop_trial');
    final rest = duration - playhead.value;
    final length = rest > 5 * flicks ? rest : 30 * flicks;
    final args = {'music': music, 'length': length, 'at': playhead.value};
    if (run('add_music', args, true) != null) composing.value = true;
  }

  /// Whether the file of a spoken language is being checked and stored.
  final adding = ValueNotifier<bool>(false);

  /// Hears which language was just added.
  void Function(String) spokenLanguage = (_) {};
  void addLanguage(String path) {
    if (run('add_language', {'path': path}, true) != null) adding.value = true;
  }

  void removeLanguage(String language) {
    if (run('remove_language', {'language': language}, true) == null) return;
    options = run('options');
    notifyListeners();
  }

  /// Writes captions for the selected clip, or for the whole film.
  /// With [words], every word by itself, for [heardWords].
  void transcribe(Clip? c, String? language, {bool words = false}) {
    final args = {'clip': c?.id, 'language': language, 'words': words};
    if (run('transcribe', args, true) != null) transcribing.value = 0;
  }

  bool _below = false;

  /// Translates the texts of a track, instead of the original or [below] it.
  void translate(Track t, String to, {required bool below}) {
    _below = below;
    final args = {
      'clips': [
        for (final c in t.clips)
          if (c.text != null) c.id,
      ],
      'to': to,
    };
    if (run('translate', args, true) != null) transcribing.value = 0;
  }

  /// Has a text clip read aloud and puts the voice under it.
  Future<void> readAloud(Clip c, String? language) async {
    final id = project?['id'], at = c.start;
    speaking.value = true;
    try {
      final path = await speak(c.words, language);
      if (project?['id'] == id) import([path], at: at, keepSelection: true);
    } on FileSystemException catch (e) {
      say(e.message);
    } finally {
      speaking.value = false;
    }
  }

  void setQuality(int short) {
    if (run('settings', {'quality': short}) != null) {
      previewQuality.value = short;
    }
  }

  void setLightCopies(bool on) {
    if (run('settings', {'proxies': on}) != null) lightCopies.value = on;
  }

  void setKeys(Map<String, String> k) {
    if (run('settings', {'keys': k}) != null) keys.value = k;
  }

  void setLanguage(String to) {
    if (run('settings', {'language': to}) != null) language.value = to;
  }

  void setHard(bool on) {
    if (run('settings', {'hard': on}) != null) hard.value = on;
  }

  void useTemplate(String id, String name, List<String> paths) {
    final args = {'id': id, 'name': name, 'paths': paths};
    if (run('use_template', args, true) != null) making.value = true;
  }

  void step(int frames) {
    if (playing.value) run('pause');
    seek((playhead.value ~/ frame + frames) * frame);
  }

  /// Reads the engine's clock and events. Called every display frame while playing.
  void poll() {
    if (project == null &&
        exportPhase.value != ExportPhase.running &&
        !making.value &&
        packing.value == null) {
      return;
    }
    final s = engine.call('poll') as Map;
    if (project != null) {
      playing.value = s['playing'];
      playhead.value = (s['t'] as int).clamp(0, duration);
      final b = (s['bounds'] as List).cast<Map<String, dynamic>>();
      if (!_sameBounds(b, bounds.value)) bounds.value = b;
      preparing.value = s['preparing'] == true;
      trial.value = s['trial'];
      studying.value = (s['studying'] as num?)?.toDouble();
      transcribing.value = (s['transcribing'] as num?)?.toDouble();
      if (playing.value) {
        final now = [for (final v in s['loud'] as List) (v as num).toDouble()];
        loud.value = (now[0], now[1]);
        if (math.max(now[0], now[1]) > 1) tooLoud.value = true;
      } else if (loud.value != (0.0, 0.0)) {
        loud.value = (0, 0);
      }
      if (s['screen'] case [final num at, final bool ended]
          when screen.value != null) {
        screen.value = at.toDouble();
        if (ended) stopScreenRecording();
      }
      if (recording.value != null) {
        if (s['recording'] case [
          final num at,
          final num level,
          final bool lost,
        ]) {
          recording.value = (at.toDouble(), level.toDouble());
          if (lost) {
            say('The microphone was disconnected');
            stopRecording();
          }
        }
      }
      if (_measuring && s['shown'] != _measured && _skipped++ % 6 == 0) {
        _measured = s['shown'];
        scopes.value = (engine.call('scopes') as Map?)?.cast();
      }
      final errors = (s['errors'] as List).cast<String>();
      if (status.value.short != s['short'] ||
          !listEquals(status.value.errors, errors)) {
        status.value = Status(short: s['short'], errors: errors);
      }
    }
    packing.value = (s['packing'] as num?)?.toDouble();
    if (s['export'] case [final int done, final int total]) {
      exportProgress.value = total == 0 ? 0 : done / total;
    }
    for (final e in s['events'] as List) {
      _event((e as Map).cast());
    }
  }

  static bool _sameBounds(List<Map> a, List<Map> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (!mapEquals(
        a[i].map((k, v) => MapEntry(k, v is List ? '$v' : v)),
        b[i].map((k, v) => MapEntry(k, v is List ? '$v' : v)),
      )) {
        return false;
      }
    }
    return true;
  }

  /// While playing this is asked every frame; a few times a second is enough for charts.
  int _skipped = 0;

  void _event(Map<String, dynamic> e) {
    final asset = e['asset'] as String?;
    switch (e['type']) {
      case 'saved':
        saved = true;
        notifyListeners();
      case 'save_failed':
        say('Could not save. ${e['error']}');
      case 'imported':
        if (project == null) return;
        _apply(run('state'));
        final a = assets[asset];
        if (_replace case final String id when a != null) {
          _replace = null;
          if (find(id) != null) edit('replace', {'clip': id, 'asset': a.id});
          return;
        }
        if (_addWhenReady && a != null) {
          final was = _selected;
          if (reading.value > 0) reading.value--;
          final heard = a.kind == 'audio' || _soundOnly;
          final here = _addNext;
          final done = edit('add_media', {
            'asset': a.id,
            'at': _over || heard && here != null
                ? playhead.value
                : heard
                ? _addAt ?? 0
                : here ?? duration,
            'overlay': _over,
            'sound': _soundOnly,
          }, _addGroup);
          if (!done) return;
          if (here != null && !_over && !heard) {
            // The film shows what was added first, not what was there before.
            if (!_shownFirst) seek(clip!.start);
            _shownFirst = true;
            _addNext = clip!.end;
          }
          added.value++;
          if (_over && clip != null) {
            edit('props', {
              'clip': clip!.id,
              'patch': {'scale': 0.5},
            }, _addGroup);
          }
          if (_keepSelection && was != null && find(was) != null) {
            selected = was;
          }
        }
      case 'import_failed':
        _replace = null;
        if (reading.value > 0) reading.value--;
        say('Could not open ${e['name']}: ${e['error']}');
      case 'cutout':
        final wait = _cutting.remove(e['path']);
        e['error'] == null
            ? wait?.complete()
            : wait?.completeError(EngineError(e['error'] as String));
      case 'missing':
        missing.add(asset!);
        notifyListeners();
      case 'thumbs':
        _loadStrip(asset!, e['path'], e['tiles']);
      case 'peaks':
        final id = asset!;
        peakRate = e['rate'];
        File(e['path']).readAsBytes().then((b) {
          if (project == null) return;
          peaks[id] = b;
          notifyListeners();
        }, onError: (_) {});
      case 'beats':
        findingBeats.value = false;
        if (find(e['clip']) == null) return;
        if ((e['beats'] as List).isEmpty) {
          return say('No steady beat was found in this sound');
        }
        edit('beats', {'clip': e['clip'], 'beats': e['beats']});
      case 'subject':
        findingSubject.value = false;
        if (find(e['clip']) == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        if ((e['points'] as List).isEmpty) {
          return say('No person was found in this clip');
        }
        edit('follow', {'clip': e['clip'], 'points': e['points']});
      case 'colours':
        colouring.value = false;
        final c = find(e['clip']);
        if (c == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        if (e['props'] case final Map props) {
          final g = group();
          final moved = [
            for (final k in props.keys)
              if (c.keys(k as String).isNotEmpty) k,
          ];
          if (moved.isNotEmpty) clearKeys(c, moved, g);
          edit('props', {'clip': c.id, 'patch': props}, g);
        }
      case 'keys':
        findingKeys.value = false;
        if (find(e['clip']) == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        if (e['keys'] case final Map keys) {
          edit('set_keys', {'clip': e['clip'], 'keys': keys});
        }
      case 'aligned':
        findingKeys.value = false;
        if (e['error'] case final String m) return say(sentence(m));
        if (e['clip'] == null || find(e['clip']) == null) return;
        if (edit('cameras', {
          'clip': e['clip'],
          'angles': e['angles'],
          'remove': e['remove'],
        })) {
          say('The cameras play together. Choose one in “Cameras”');
        }
      case 'found':
        findingKeys.value = false;
        _found(e);
      case 'ready':
        composing.value = false;
        if (project == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        _apply(run('state'));
        if (assets.containsKey(asset)) {
          edit('add_media', {'asset': asset, 'at': e['at']});
        }
      case 'speech':
        transcribing.value = null;
        if (project == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        if ((e['lines'] as List).isEmpty) return say('No speech was heard');
        final lines = e['lines'] as List;
        if (edit('add_captions', {'items': lines, 'style': captionStyle})) {
          say('Captions written: ${lines.length}');
        }
      case 'screen':
        if (e['error'] case final String m) return say(sentence(m));
        if (e['path'] case final String path) import([path], at: _screenAt);
      case 'translated':
        transcribing.value = null;
        if (project == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        final g = group();
        for (final l in e['lines'] as List) {
          final c = find(l['clip']), text = l['text'] as String;
          if (c == null || text.isEmpty) continue;
          edit('style', {
            'clip': c.id,
            'patch': {'text': _below ? '${c.text!['text']}\n$text' : text},
          }, g);
        }
      case 'words':
        transcribing.value = null;
        final c = find(e['clip']);
        if (c == null) return;
        if (e['error'] case final String m) return say(sentence(m));
        final words = [
          for (final w in e['lines'] as List)
            Cue(w['start'], w['end'], w['text']),
        ];
        if (words.isEmpty) return say('No speech was heard');
        heardWords(c, words);
      case 'packed' || 'made' when _waiting != null:
        _waiting!.complete(e);
      case 'packed':
        if (e['cancelled'] == true) return;
        if (e['error'] case final String m) return say(sentence(m));
        unawaited(_deliver(e['path']));
      case 'language':
        adding.value = false;
        if (e['error'] case final String m) return say(sentence(m));
        options = run('options');
        for (final f in options['files'] as List) {
          final all = f['languages'] as List;
          if (f['name'] == e['added'] && all.length == 1) {
            spokenLanguage(all[0]);
          }
        }
        notifyListeners();
      case 'made':
        making.value = drafting.value = false;
        if (e['cancelled'] == true) return;
        if (e['error'] case final String m) return say(sentence(m));
        if (project == null) open(e['project']);
      case 'notice':
        say(sentence(e['error']));
      case 'exported':
        unawaited(_publish(e['path']));
      case 'export_failed':
        if (_several > 0) {
          if (e['cancelled'] == true) {
            _queue.clear();
            _missed.add('Stopped at $_now');
          } else {
            _missed.add('$_now: ${e['error']}');
          }
          _next();
          return;
        }
        exportNote = e['error'];
        exportPhase.value = e['cancelled'] == true
            ? ExportPhase.idle
            : ExportPhase.failed;
    }
  }

  Future<void> _loadStrip(String id, String path, int tiles) async {
    try {
      final codec = await ui.instantiateImageCodec(
        await File(path).readAsBytes(),
      );
      final image = (await codec.getNextFrame()).image;
      codec.dispose();
      if (project == null || !assets.containsKey(id)) return image.dispose();
      thumbs[id] = Strip(image, tiles);
      notifyListeners();
    } catch (_) {
      // A missing picture only costs the thumbnail; the clip still works.
    }
  }

  // ---- Export ----

  void export(Map<String, dynamic> settings) {
    exportProgress.value = 0;
    try {
      engine.call('export', {'settings': settings});
      exportPhase.value = ExportPhase.running;
    } on EngineError catch (e) {
      exportNote = e.message;
      exportPhase.value = ExportPhase.failed;
    }
  }

  /// Makes films of several projects, one after the other. One that fails does not stop
  /// the others.
  void exportSeveral(
    List<({String id, String name, Map<String, dynamic> settings})> films,
  ) {
    if (films.isEmpty) return;
    _queue
      ..clear()
      ..addAll(films);
    _made.clear();
    _missed.clear();
    _several = films.length;
    _next();
  }

  void _next() {
    while (_queue.isNotEmpty) {
      final f = _queue.removeAt(0);
      _now = f.name;
      exportProgress.value = 0;
      try {
        engine.call('export', {'project': f.id, 'settings': f.settings});
        exportPhase.value = ExportPhase.running;
        return;
      } on EngineError catch (e) {
        _missed.add('${f.name}: ${e.message}');
      }
    }
    _several = 0;
    exportNote = [
      if (_made.isNotEmpty) _made.join('\n'),
      if (_missed.isNotEmpty) 'Not made:\n${_missed.join('\n')}',
    ].join('\n\n');
    exportPhase.value = _made.isEmpty ? ExportPhase.failed : ExportPhase.done;
  }

  Future<void> _deliver(String path) async {
    try {
      if (await deliver(path)) say('The project was saved as one file');
    } on FileSystemException catch (e) {
      say(e.message);
    }
  }

  Future<void> _publish(String path) async {
    try {
      final note = await publish(path);
      if (_several > 0) {
        _made.add(note);
        return _next();
      }
      exportNote = note;
      exportPhase.value = ExportPhase.done;
    } on FileSystemException catch (e) {
      if (_several > 0) {
        _missed.add('$_now: the gallery refused the file. ${e.message}');
        return _next();
      }
      exportNote = 'The gallery refused the file. ${e.message}';
      exportPhase.value = ExportPhase.failed;
    }
  }

  void cancelExport() => run('cancel_export');

  @override
  void dispose() {
    _timer.cancel();
    _messages.close();
    super.dispose();
  }
}

/// m:ss.ff, where ff counts frames.
String clock(int t, int frame) {
  final frames = (t + frame ~/ 2) ~/ frame;
  final perSecond = (flicks / frame).round();
  final s = frames ~/ perSecond;
  return '${short(s * flicks)}.${(frames % perSecond).toString().padLeft(2, '0')}';
}

/// m:ss, or h:mm:ss for long projects.
String short(int t) {
  final s = t ~/ flicks;
  String two(int v) => v.toString().padLeft(2, '0');
  final h = s ~/ 3600;
  return h > 0
      ? '$h:${two(s ~/ 60 % 60)}:${two(s % 60)}'
      : '${s ~/ 60}:${two(s % 60)}';
}

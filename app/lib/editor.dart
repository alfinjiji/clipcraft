import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Clip;

import 'export.dart';
import 'guide.dart';
import 'keys.dart';
import 'panels.dart';
import 'preview.dart';
import 'platform.dart';
import 'session.dart';
import 'timeline.dart';
import 'ui.dart';

const _tools = {
  'media': 'Media',
  'audio': 'Audio',
  'text': 'Text',
  'caption': 'Captions',
  'sticker': 'Stickers',
  'trans': 'Transitions',
  'effect': 'Effects',
  'filter': 'Filters',
};

Widget _panel(Session s, String tool) => switch (tool) {
  'media' => MediaPanel(s, key: const ValueKey('media')),
  'audio' => MediaPanel(s, key: const ValueKey('audio'), soundOnly: true),
  'text' => TextPanel(s),
  'caption' => CaptionsPanel(s),
  'sticker' => StickerPanel(s),
  'trans' => TransitionPanel(s),
  'effect' => LookPanel(s, 'effect'),
  'filter' => FilterPanel(s),
  _ => ProjectPanel(s),
};

class EditorPage extends StatefulWidget {
  const EditorPage(this.s, {super.key});
  final Session s;
  @override
  State<EditorPage> createState() => _EditorPageState();
}

class _EditorPageState extends State<EditorPage>
    with SingleTickerProviderStateMixin {
  Session get s => widget.s;
  final view = TimelineView();
  late final Ticker _ticker = createTicker((_) => s.poll());
  final _focus = FocusNode(debugLabel: 'editor');
  int? _texture;
  String tool = 'media';

  /// Last inspector tab used for each kind of clip.
  final _tabs = <String, String>{};

  /// Open sheet on a phone: a tool, 'project', 'more' or a clip section.
  String? sheet;
  bool _full = false;

  /// Whether the system's bars make room: for the film alone, or on a phone on its side.
  bool _bare = false;

  void _makeRoom(bool on) {
    if (on == _bare) return;
    _bare = on;
    hideBars(on);
  }

  void _showFull(bool on) {
    setState(() => _full = on);
    turnScreen(on && s.width > s.height);
  }

  @override
  void initState() {
    super.initState();
    s.playing.addListener(_tick);
    s.added.addListener(_showAdded);
    s.addListener(_learned);
    s.heardWords = (c, words) {
      if (mounted) showWords(context, s, c, words);
    };
    attachTexture().then((id) {
      if (mounted) setState(() => _texture = id);
    });
  }

  /// What was added must be seen in the timeline, which the sheet of a phone covers. While it was
  /// hidden, people added the same thing again and again.
  void _showAdded() {
    if (sheet == 'media' && mounted) setState(() => sheet = null);
  }

  /// Whoever has selected a clip needs no hint about it.
  void _learned() {
    if (s.isOpen && s.clip != null && !s.isEmpty) guide.done('tap');
  }

  Future<void> _chooseMedia() async {
    final files = await chooseMedia(context, s);
    if (s.isOpen) s.import(files, here: true);
  }

  void _tick() {
    if (s.playing.value && !_ticker.isActive) _ticker.start();
    if (!s.playing.value && _ticker.isActive) _ticker.stop();
  }

  @override
  void dispose() {
    s.playing.removeListener(_tick);
    s.added.removeListener(_showAdded);
    s.removeListener(_learned);
    _ticker.dispose();
    _focus.dispose();
    if (_full) turnScreen(false);
    _makeRoom(false);
    view.dispose();
    super.dispose();
  }

  KeyEventResult _key(FocusNode _, KeyEvent e) {
    if (e is KeyUpEvent || isTyping) return KeyEventResult.ignored;
    final chord = chordOf(e);
    if (chord == null) return KeyEventResult.ignored;
    final VoidCallback? act = switch (actionFor(s.keys.value, chord)) {
      'play' => e is KeyDownEvent ? s.togglePlay : () {},
      'split' => s.splitHere,
      'delete' => s.deleteSelected,
      'undo' => s.undo,
      'redo' => s.redo,
      'copy' => s.copy,
      'paste' => s.paste,
      'paste_look' => s.pasteLook,
      'duplicate' => _duplicate,
      'select_all' => s.selectAll,
      'join' => s.several ? s.join : null,
      'part' => s.part,
      'marker' => s.toggleMarker,
      'marker_back' => () => s.toMarker(back: true),
      'marker_next' => () => s.toMarker(back: false),
      'back' => () => s.step(-1),
      'next' => () => s.step(1),
      'back_ten' => () => s.step(-10),
      'next_ten' => () => s.step(10),
      'start' => () => s.seek(0),
      'end' => () => s.seek(s.duration),
      'export' => _export,
      _ when chord == 'Escape' => () {
        s.selected = null;
        if (_full) _showFull(false);
      },
      _ when s.filmedAt(s.playhead.value) != null => switch (int.tryParse(
        chord,
      )) {
        final int n when n > 0 => () => s.showCamera(n - 1),
        _ => null,
      },
      _ => null,
    };
    if (act == null) return KeyEventResult.ignored;
    act();
    return KeyEventResult.handled;
  }

  void _duplicate() {
    if (s.selected case final id?) s.edit('duplicate', {'clip': id});
  }

  void _export() {
    if (s.isEmpty) return s.say('Add a clip before exporting');
    s.goBack();
    s.finishDrawing();
    showExport(context, s, _phone);
  }

  bool _phone = false;

  void _transition(Clip c) {
    s.selected = c.id;
    setState(() {
      tool = 'trans';
      sheet = 'trans';
    });
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (done, _) {
      if (done) return;
      // One step at a time, so that nobody leaves the film by accident.
      if (_full) return _showFull(false);
      if (sheet != null) return setState(() => sheet = null);
      if (s.picking.value || s.selected != null) {
        s.selected = null;
        return;
      }
      s.inside != null ? s.goBack() : s.close();
    },
    child: Focus(
      focusNode: _focus,
      autofocus: true,
      onKeyEvent: _key,
      child: Listener(
        // A click outside a text field ends typing, so shortcuts work again.
        onPointerDown: (_) {
          if (!isTyping) _focus.requestFocus();
        },
        child: Scaffold(
          body: SafeArea(
            child: LayoutBuilder(
              builder: (context, box) {
                _phone = box.maxWidth < 840;
                _makeRoom(_full || !_phone && box.maxHeight < 480);
                if (_full) return _stage(full: true);
                return _phone ? _phoneBody(box) : _desktopBody(box);
              },
            ),
          ),
        ),
      ),
    ),
  );

  // ---- Shared parts ----

  Widget _bar() => ListenableBuilder(
    listenable: s,
    builder: (context, _) => SizedBox(
      height: _phone ? 60 : 48,
      child: Row(
        children: [
          const SizedBox(width: 8),
          IconBtn(
            _phone ? 'x' : 'back',
            'Back to projects',
            size: _phone ? 44 : 36,
            onTap: s.close,
          ),
          const SizedBox(width: 4),
          Expanded(
            child: Row(
              children: [
                Flexible(
                  child: InkWell(
                    borderRadius: BorderRadius.circular(8),
                    onTap: _rename,
                    child: Padding(
                      padding: const EdgeInsets.all(8),
                      child: Text(
                        s.name,
                        overflow: TextOverflow.ellipsis,
                        style: heading.copyWith(fontSize: 15),
                      ),
                    ),
                  ),
                ),
                if (!_phone)
                  Text(tr(s.saved ? 'Saved' : 'Saving'), style: small),
              ],
            ),
          ),
          TextButton(
            onPressed: () =>
                _phone ? setState(() => sheet = 'project') : s.selected = null,
            child: Row(
              children: [
                Text(
                  tr(
                    _phone
                        ? ratioOf(s.width, s.height) ?? 'Shape'
                        : '${ratioOf(s.width, s.height) ?? '${s.width}×${s.height}'}, ${s.fps.round()} fps',
                  ),
                  style: small.copyWith(fontWeight: FontWeight.w600),
                ),
                if (_phone) const Ico('down', size: 16, color: C.quiet),
              ],
            ),
          ),
          const SizedBox(width: 8),
          Btn(
            'Export',
            primary: true,
            height: _phone ? 44 : 34,
            onTap: _export,
          ),
          const SizedBox(width: 12),
        ],
      ),
    ),
  );

  Future<void> _rename() async {
    final name = await askName(
      context,
      'Rename project',
      action: 'Rename',
      label: 'Project name',
      name: s.name,
    );
    if (name != null) s.edit('rename', {'name': name});
  }

  /// The time, with the loudness under it.
  Widget _time({bool stacked = false}) => Stack(
    fit: StackFit.expand,
    children: [
      Align(
        alignment: Alignment.centerLeft,
        child: _clock(stacked: stacked),
      ),
      // Two lines leave no room for it.
      if (!stacked) Align(alignment: Alignment.bottomLeft, child: _meter()),
    ],
  );

  /// The time, in one line or with the whole length under it.
  Widget _clock({bool stacked = false}) => ListenableBuilder(
    listenable: Listenable.merge([s, s.playhead]),
    builder: (context, _) => FittedBox(
      fit: BoxFit.scaleDown,
      alignment: Alignment.centerLeft,
      child: Text.rich(
        TextSpan(
          children: [
            TextSpan(
              text: clock(s.playhead.value, s.frame),
              style: digits.copyWith(
                color: C.text,
                fontWeight: FontWeight.w600,
              ),
            ),
            TextSpan(
              text: '${stacked ? '\n' : ' / '}${clock(s.duration, s.frame)}',
              style: digits,
            ),
          ],
        ),
      ),
    ),
  );

  /// How loud the film is while it plays, and whether it was more than can be played.
  Widget _meter() => ListenableBuilder(
    listenable: Listenable.merge([s.tooLoud, s.playing]),
    builder: (_, _) => Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (s.playing.value)
          Semantics(
            label: tr('Loudness'),
            child: CustomPaint(
              size: const Size(72, 8),
              painter: LoudPainter(s.loud),
            ),
          ),
        if (s.tooLoud.value)
          Padding(
            padding: EdgeInsets.only(left: s.playing.value ? 6 : 0),
            child: Tooltip(
              message: tr(
                'Some of it is louder than can be played, and is squeezed. Lower the volume of a clip.',
              ),
              triggerMode: TooltipTriggerMode.tap,
              child: Text(
                tr('Too loud'),
                style: small.copyWith(
                  color: C.danger,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ),
      ],
    ),
  );

  Widget _play({double size = 40}) => ValueListenableBuilder(
    valueListenable: s.playing,
    builder: (context, on, _) => Container(
      decoration: const BoxDecoration(color: C.text, shape: BoxShape.circle),
      child: IconBtn(
        on ? 'pause' : 'play',
        on ? 'Pause' : 'Play',
        size: size,
        color: C.onAccent,
        onTap: s.togglePlay,
      ),
    ),
  );

  Widget _stage({bool full = false}) => Container(
    clipBehavior: ui.Clip.antiAlias,
    decoration: BoxDecoration(
      color: C.stage,
      borderRadius: BorderRadius.circular(full ? 0 : 12),
    ),
    child: Column(
      children: [
        Expanded(
          child: Stack(
            children: [
              Padding(
                padding: const EdgeInsets.all(12),
                child: Preview(s, _texture),
              ),
              PreviewNote(s),
            ],
          ),
        ),
        SizedBox(
          height: 52,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: LayoutBuilder(
              builder: (context, box) {
                final guides = _guides(36);
                final whole = IconBtn(
                  'full',
                  full ? 'Leave full screen' : 'Full screen',
                  onTap: () => _showFull(!_full),
                );
                if (box.maxWidth < 330) {
                  return Row(
                    children: [
                      Expanded(child: _time(stacked: true)),
                      _play(),
                      guides,
                      whole,
                    ],
                  );
                }
                return Row(
                  children: [
                    Expanded(child: _time()),
                    IconBtn('prev', 'To the start', onTap: () => s.seek(0)),
                    _play(),
                    IconBtn(
                      'next',
                      'To the end',
                      onTap: () => s.seek(s.duration),
                    ),
                    Expanded(
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: [
                          Flexible(
                            child: ValueListenableBuilder(
                              valueListenable: s.status,
                              builder: (context, v, _) => Tooltip(
                                message: tr(
                                  'Preview resolution. Exports use full quality.',
                                ),
                                child: Text(
                                  v.short == 0 ? '' : '${v.short}p',
                                  maxLines: 1,
                                  overflow: TextOverflow.clip,
                                  softWrap: false,
                                  style: small,
                                ),
                              ),
                            ),
                          ),
                          guides,
                          whole,
                        ],
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ],
    ),
  );

  /// Shown while the clips in a combined clip are edited.
  Widget _inside() => ListenableBuilder(
    listenable: s,
    builder: (context, _) => s.inside == null
        ? const SizedBox.shrink()
        : Container(
            color: C.raised,
            padding: const EdgeInsets.fromLTRB(16, 6, 8, 6),
            child: Row(
              children: [
                const Ico('many', size: 18, color: C.accent),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    tr('Inside a combined clip'),
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 13),
                  ),
                ),
                Btn('Back to the film', icon: 'check', onTap: s.goBack),
              ],
            ),
          ),
  );

  // ---- Desktop ----

  Widget _desktopBody(BoxConstraints box) => Column(
    children: [
      _bar(),
      Expanded(
        flex: box.maxHeight < 480 ? 54 : 62,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _rail(),
            _dock(
              width: box.maxWidth < 1200 ? 240 : 300,
              child: ListenableBuilder(
                listenable: Listenable.merge([
                  s,
                  if (tool == 'trans') s.playhead,
                ]),
                builder: (context, _) =>
                    _scroll(_tools[tool]!, _panel(s, tool)),
              ),
            ),
            const SizedBox(width: 8),
            Expanded(child: _stage()),
            const SizedBox(width: 8),
            _dock(
              width: box.maxWidth < 1200 ? 250 : 288,
              child: ListenableBuilder(
                listenable: s,
                builder: (context, _) => _inspector(),
              ),
            ),
            const SizedBox(width: 8),
          ],
        ),
      ),
      _toolbar(),
      _inside(),
      Expanded(
        flex: box.maxHeight < 480 ? 46 : 38,
        child: Timeline(s, view, phone: false, onTransition: _transition),
      ),
    ],
  );

  Widget _dock({required double width, required Widget child}) => Container(
    width: width,
    clipBehavior: ui.Clip.antiAlias,
    decoration: BoxDecoration(
      color: C.panel,
      borderRadius: BorderRadius.circular(12),
    ),
    child: child,
  );

  Widget _scroll(String name, Widget child, {Widget? under}) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(16, 16, 16, 10),
        child: Text(
          tr(name),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: heading,
        ),
      ),
      ?under,
      Expanded(
        child: SingleChildScrollView(
          key: PageStorageKey(name),
          padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
          child: child,
        ),
      ),
    ],
  );

  Widget _rail() => SizedBox(
    width: 84,
    child: SingleChildScrollView(
      child: Column(
        children: [
          for (final e in _tools.entries)
            _railItem(
              e.key,
              e.value,
              e.key == tool,
              () => setState(() => tool = e.key),
            ),
        ],
      ),
    ),
  );

  Widget _railItem(
    String icon,
    String label,
    bool on,
    VoidCallback tap, {

    /// Null where there is room to scroll: as wide as the label, which is never made smaller.
    double? width = 76,
  }) => Semantics(
    selected: on,
    button: true,
    child: Material(
      color: on ? C.raised : Colors.transparent,
      borderRadius: BorderRadius.circular(10),
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: tap,
        child: Container(
          width: width,
          height: 54,
          constraints: width == null
              ? const BoxConstraints(minWidth: 68)
              : null,
          padding: EdgeInsets.symmetric(horizontal: width == null ? 7 : 2),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Ico(icon, color: on ? C.accent : C.text),
              const SizedBox(height: 6),
              Flexible(
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(
                    tr(label),
                    maxLines: 1,
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w500,
                      color: on ? C.accent : C.quiet,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    ),
  );

  String _nameOf(Clip c) => c.text != null
      ? 'Text'
      : c.shape != null
      ? title(c.shape!['shape'])
      : c.isLayer
      ? 'Layer'
      : c.isFilm
      ? 'Combined clip'
      : s.assetOf(c)?.name ?? 'Clip';

  Widget _inspector() {
    final c = s.clip;
    if (c == null) return _scroll('Project', ProjectPanel(s));
    if (s.several) {
      return _scroll('${s.selection.length} clips', ManyPanel(s));
    }
    final tabs = sectionsFor(s, c);
    final kind = '${c.content['type']}${s.trackOf(c).kind}';
    final last = _tabs[kind];
    final now = tabs.containsKey(last) ? last! : tabs.keys.first;
    return _scroll(
      _nameOf(c),
      Section(s, c, now, key: ValueKey('${c.id}$now')),
      under: tabs.length < 2
          ? null
          : Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 10),
              child: Wrap(
                spacing: 4,
                runSpacing: 4,
                children: [
                  for (final e in tabs.entries)
                    _chip(
                      e.value,
                      e.key == now,
                      () => setState(() => _tabs[kind] = e.key),
                    ),
                ],
              ),
            ),
    );
  }

  Widget _chip(String label, bool on, VoidCallback tap) => Semantics(
    selected: on,
    button: true,
    child: Material(
      color: on ? C.raised : Colors.transparent,
      borderRadius: BorderRadius.circular(8),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: tap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 7),
          child: Text(
            tr(label),
            style: TextStyle(
              fontSize: 12,
              fontWeight: FontWeight.w600,
              color: on ? C.text : C.quiet,
            ),
          ),
        ),
      ),
    ),
  );

  Widget _guides(double size) => ValueListenableBuilder(
    valueListenable: s.guides,
    builder: (_, on, _) => IconBtn(
      'grid',
      on ? 'Hide the guides' : 'Show guides',
      size: size,
      color: on ? C.accent : C.text,
      onTap: () => s.guides.value = !on,
    ),
  );

  Widget _toolbar() => ListenableBuilder(
    listenable: Listenable.merge([s, view, s.copied]),
    builder: (context, _) {
      final c = s.clip;
      final main = c != null && s.trackOf(c).kind == 'main';
      final moving = c != null && hasSpeed(s, c);
      return SizedBox(
        height: 44,
        child: Row(
          children: [
            const SizedBox(width: 8),
            IconBtn(
              'undo',
              hint('Undo', s.keys.value, 'undo'),
              onTap: s.canUndo ? s.undo : null,
            ),
            IconBtn(
              'redo',
              hint('Redo', s.keys.value, 'redo'),
              onTap: s.canRedo ? s.redo : null,
            ),
            Container(
              width: 1,
              height: 18,
              color: C.line,
              margin: const EdgeInsets.symmetric(horizontal: 6),
            ),
            IconBtn(
              'split',
              hint('Split at the playhead', s.keys.value, 'split'),
              onTap: s.isEmpty ? null : s.splitHere,
            ),
            IconBtn(
              'trash',
              hint('Delete', s.keys.value, 'delete'),
              onTap: c == null ? null : s.deleteSelected,
            ),
            IconBtn(
              'copy',
              hint('Duplicate', s.keys.value, 'duplicate'),
              onTap: c == null ? null : _duplicate,
            ),
            PopupMenuButton<VoidCallback>(
              tooltip: tr('Copy and paste'),
              icon: const Ico('paste', size: 18),
              onSelected: (act) => act(),
              itemBuilder: (_) => [
                for (final (label, act) in [
                  (
                    hint('Copy', s.keys.value, 'copy'),
                    c == null ? null : s.copy,
                  ),
                  (
                    hint('Paste', s.keys.value, 'paste'),
                    s.copied.value.isEmpty ? null : s.paste,
                  ),
                  (
                    hint('Paste the look', s.keys.value, 'paste_look'),
                    c == null || s.copied.value.isEmpty ? null : s.pasteLook,
                  ),
                ])
                  PopupMenuItem(
                    value: act,
                    enabled: act != null,
                    height: 40,
                    child: Text(tr(label)),
                  ),
              ],
            ),
            IconBtn(
              'freeze',
              'Freeze this frame',
              onTap: main && moving ? () => _freeze(c) : null,
            ),
            IconBtn(
              'reverse',
              'Reverse',
              onTap: moving ? () => s.edit('reverse', {'clip': c.id}) : null,
            ),
            IconBtn(
              'flag',
              hint('Set or remove a marker', s.keys.value, 'marker'),
              onTap: s.isEmpty ? null : s.toggleMarker,
            ),
            const Spacer(),
            IconBtn(
              'magnet',
              view.snap ? 'Snapping is on' : 'Snapping is off',
              color: view.snap ? C.accent : C.quiet,
              onTap: () => view.update(() => view.snap = !view.snap),
            ),
            const Ico('search', size: 16, color: C.quiet),
            SizedBox(
              width: 150,
              child: Slider(
                value: _zoomValue,
                semanticFormatterCallback: (v) => 'Zoom ${percent(v)}',
                onChanged: (v) =>
                    view.zoom(2 * math.pow(400, v) / view.perSecond, 200),
              ),
            ),
            const SizedBox(width: 8),
          ],
        ),
      );
    },
  );

  // The slider is logarithmic: 2 to 800 pixels a second.
  double get _zoomValue =>
      (math.log(view.perSecond / 2) / math.log(400)).clamp(0.0, 1.0);

  void _freeze(Clip c) =>
      s.edit('freeze', {'clip': c.id, 'at': s.playhead.value});

  // ---- Phone ----

  Widget _phoneBody(BoxConstraints box) {
    final open = sheet != null;
    return Column(
      children: [
        _bar(),
        Expanded(
          child: ColoredBox(
            color: C.stage,
            child: Stack(
              fit: StackFit.expand,
              children: [
                Preview(s, _texture),
                PreviewNote(s),
                Positioned(
                  right: 4,
                  bottom: 4,
                  child: IconBtn(
                    'full',
                    'Full screen',
                    size: 44,
                    onTap: () => _showFull(true),
                  ),
                ),
              ],
            ),
          ),
        ),
        ListenableBuilder(
          listenable: s,
          builder: (context, _) => SizedBox(
            height: 52,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: Row(
                children: [
                  Expanded(child: _time()),
                  ValueListenableBuilder(
                    valueListenable: s.playing,
                    builder: (context, on, _) => IconBtn(
                      on ? 'pause' : 'play',
                      on ? 'Pause' : 'Play',
                      size: 48,
                      iconSize: 22,
                      onTap: s.togglePlay,
                    ),
                  ),
                  Expanded(
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.end,
                      children: [
                        _guides(40),
                        IconBtn(
                          'undo',
                          'Undo',
                          size: 44,
                          onTap: s.canUndo ? s.undo : null,
                        ),
                        IconBtn(
                          'redo',
                          'Redo',
                          size: 44,
                          onTap: s.canRedo ? s.redo : null,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        _inside(),
        if (open)
          SizedBox(height: box.maxHeight * 0.44, child: _sheet())
        else ...[
          SizedBox(
            height: box.maxHeight * 0.3,
            child: Stack(
              children: [
                Timeline(s, view, phone: true, onTransition: _transition),
                Positioned.fill(
                  child: _Begin(s, _chooseMedia, () => showGuide(context)),
                ),
                Positioned(
                  right: 12,
                  bottom: 12,
                  child: Container(
                    decoration: BoxDecoration(
                      color: C.text,
                      borderRadius: BorderRadius.circular(14),
                    ),
                    child: IconBtn(
                      'plus',
                      'Add media',
                      size: 44,
                      color: C.onAccent,
                      onTap: () => setState(() => sheet = 'media'),
                    ),
                  ),
                ),
              ],
            ),
          ),
          TipCard(s),
          _phoneTools(),
        ],
      ],
    );
  }

  Widget _phoneTools() => ListenableBuilder(
    listenable: Listenable.merge([s, s.copied, s.picking]),
    builder: (context, _) {
      final c = s.clip;
      Widget item(String icon, String label, VoidCallback tap) =>
          _railItem(icon, label, false, tap, width: null);
      VoidCallback go(String name) =>
          () => setState(() => sheet = name);
      final items = c == null
          ? [
              for (final e in _tools.entries)
                if (e.key != 'media') item(e.key, e.value, go(e.key)),
              item('crop', 'Canvas', go('project')),
              if (!s.isEmpty) item('tracks', 'Tracks', go('tracks')),
              if (s.copied.value.isNotEmpty) item('paste', 'Paste', s.paste),
              if (!s.isEmpty) item('flag', 'Marker', s.toggleMarker),
            ]
          : s.picking.value || s.several
          ? [
              item('back', 'Done', () => s.selected = null),
              item('copy', 'Copy', s.copy),
              if (s.copied.value.isNotEmpty)
                item('brush', 'Paste look', s.pasteLook),
              if (s.joined)
                item('x', 'Part', s.part)
              else if (s.several)
                item('link', 'Join', s.join),
              if (SplitScreens.fit(s))
                item('grid', 'Split screen', go('screens')),
              if (s.several && !s.selection.every((c) => isSound(s, c)))
                item('layer', 'Combine', s.combine),
              if (s.several &&
                  s.selection.every((c) => c.media != null && hasSound(s, c)))
                item('media', 'Cameras', s.joinCameras),
              item('trash', 'Delete', s.deleteSelected),
            ]
          : [
              item('back', 'Done', () => s.selected = null),
              item('split', 'Split', s.splitHere),
              item('many', 'Select more', () {
                s.picking.value = true;
                s.say('Tap other clips to select them too');
              }),
              for (final e in sectionsFor(s, c).entries)
                item(_sectionIcon(e.key, c), e.value, go(e.key)),
              if (!isSound(s, c)) ...[
                item('filter', 'Filters', go('filter')),
                item('effect', 'Effects', go('effect')),
              ],
              if (hasSpeed(s, c)) ...[
                if (s.trackOf(c).kind == 'main')
                  item('freeze', 'Freeze', () => _freeze(c)),
                item(
                  'reverse',
                  'Reverse',
                  () => s.edit('reverse', {'clip': c.id}),
                ),
              ],
              if (c.isFilm) ...[
                item('layer', 'Go inside', () => s.goInside(c)),
                item('split', 'Take apart', () => s.takeApart(c)),
              ],
              item('twin', 'Duplicate', _duplicate),
              item('copy', 'Copy', s.copy),
              if (s.copied.value.isNotEmpty) ...[
                item('paste', 'Paste', s.paste),
                item('brush', 'Paste look', s.pasteLook),
              ],
              item('trash', 'Delete', s.deleteSelected),
            ];
      return Container(
        width: double.infinity,
        height: 68,
        color: C.panel,
        child: SingleChildScrollView(
          key: ValueKey(c == null),
          scrollDirection: Axis.horizontal,
          padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 7),
          child: Row(children: items),
        ),
      );
    },
  );

  static String _sectionIcon(String name, Clip c) => switch (name) {
    'style' => c.text != null ? 'text' : 'colour',
    'sound' => 'vol',
    'speed' => 'speed',
    'cameras' => 'media',
    'motion' => 'anim',
    'crop' => 'crop',
    'mask' => 'mask',
    'chroma' => 'bg',
    'remove' => 'brush',
    _ => 'adjust',
  };

  Widget _sheet() => ListenableBuilder(
    listenable: s,
    builder: (context, _) {
      final name = sheet!;
      final c = s.clip;
      final sections = c == null ? const <String, String>{} : sectionsFor(s, c);
      // The clip it was for may be gone, as after going inside or taking apart.
      if (!_tools.containsKey(name) &&
          !(name == 'screens' && SplitScreens.fit(s)) &&
          !const {'project', 'tracks', 'more'}.contains(name) &&
          !sections.containsKey(name)) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && sheet == name) setState(() => sheet = null);
        });
        return const SizedBox();
      }
      final label =
          _tools[name] ??
          sections[name] ??
          switch (name) {
            'screens' => 'Split screen',
            'tracks' => 'Tracks',
            _ => 'Canvas',
          };
      return Container(
        decoration: const BoxDecoration(
          color: C.panel,
          borderRadius: BorderRadius.vertical(top: Radius.circular(20)),
        ),
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 10, 12, 0),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      tr(label),
                      style: heading.copyWith(fontSize: 17),
                    ),
                  ),
                  IconBtn(
                    'check',
                    'Done',
                    size: 44,
                    iconSize: 22,
                    color: C.accent,
                    onTap: () => setState(() => sheet = null),
                  ),
                ],
              ),
            ),
            Expanded(
              child: SingleChildScrollView(
                key: ValueKey(name),
                padding: const EdgeInsets.fromLTRB(20, 8, 20, 20),
                child: sections.containsKey(name)
                    ? Section(s, c!, name)
                    : name == 'screens'
                    ? SplitScreens(s)
                    : name == 'tracks'
                    ? TracksPanel(s)
                    : _panel(s, _tools.containsKey(name) ? name : 'project'),
              ),
            ),
          ],
        ),
      );
    },
  );
}

/// Covers the timeline while nothing is in it: what to do first, or that it is being done.
class _Begin extends StatelessWidget {
  const _Begin(this.s, this.choose, this.help);
  final Session s;
  final VoidCallback choose, help;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([s, s.reading]),
    builder: (_, _) {
      if (!s.isEmpty) return const SizedBox();
      final busy = s.reading.value > 0;
      return ColoredBox(
        color: C.ink,
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 8),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              spacing: 8,
              children: busy
                  ? [
                      const SizedBox.square(
                        dimension: 24,
                        child: CircularProgressIndicator(
                          strokeWidth: 2.5,
                          color: C.accent,
                        ),
                      ),
                      Text(tr('Adding your files…'), style: heading),
                    ]
                  : [
                      Text(
                        tr('Your video starts here'),
                        textAlign: TextAlign.center,
                        style: heading.copyWith(fontSize: 17),
                      ),
                      Text(
                        tr('Choose as many videos and photos as you like.'),
                        textAlign: TextAlign.center,
                        style: small.copyWith(fontSize: 13),
                      ),
                      const SizedBox(height: 2),
                      Btn(
                        'Add videos and photos',
                        icon: 'plus',
                        primary: true,
                        height: 48,
                        side: 24,
                        onTap: choose,
                      ),
                      TextButton(
                        onPressed: help,
                        child: Text(
                          tr('How to make a video'),
                          style: small.copyWith(color: C.accent),
                        ),
                      ),
                    ],
            ),
          ),
        ),
      );
    },
  );
}

/// What to know about the picture: nothing added yet, or why it cannot be drawn.
class PreviewNote extends StatelessWidget {
  const PreviewNote(this.s, {super.key});
  final Session s;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([s, s.status]),
    builder: (context, _) {
      final e = s.status.value.errors.firstOrNull;
      if (s.isEmpty) {
        return IgnorePointer(
          child: Center(
            child: Text(tr('Your picture appears here'), style: small),
          ),
        );
      }
      if (e == null) return const SizedBox();
      return Align(
        alignment: Alignment.topCenter,
        child: Container(
          margin: const EdgeInsets.all(20),
          padding: const EdgeInsets.all(10),
          decoration: BoxDecoration(
            color: C.raised,
            borderRadius: BorderRadius.circular(8),
          ),
          child: Text(
            tr(sentence(e)),
            style: const TextStyle(fontSize: 12, color: C.danger),
          ),
        ),
      );
    },
  );
}

/// Two bars, from silence to as loud as can be; the last part is red.
class LoudPainter extends CustomPainter {
  LoudPainter(this.loud) : super(repaint: loud);
  final ValueNotifier<(double, double)> loud;
  double _left = 0, _right = 0;

  @override
  void paint(Canvas canvas, Size size) {
    // Falls slowly, so that short peaks can be seen.
    _left = math.max(
      _at(loud.value.$1),
      loud.value == (0.0, 0.0) ? 0 : _left - .12,
    );
    _right = math.max(
      _at(loud.value.$2),
      loud.value == (0.0, 0.0) ? 0 : _right - .12,
    );
    final h = (size.height - 2) / 2;
    for (final (y, v) in [(0.0, _left), (h + 2, _right)]) {
      final bar = RRect.fromRectAndRadius(
        Rect.fromLTWH(0, y, size.width, h),
        const Radius.circular(1.5),
      );
      canvas.drawRRect(bar, Paint()..color = C.raised);
      canvas.save();
      canvas.clipRRect(bar);
      for (final (from, to, color) in [
        (0.0, .8, C.accent),
        (.8, 1.0, C.danger),
      ]) {
        final end = math.min(v, to);
        if (end > from) {
          canvas.drawRect(
            Rect.fromLTRB(from * size.width, y, end * size.width, y + h),
            Paint()..color = color,
          );
        }
      }
      canvas.restore();
    }
  }

  /// Hearing is even in decibels: 48 below full is the left end, full is at 0.8.
  static double _at(double v) => v <= 0
      ? 0
      : ((20 * math.log(v) / math.ln10 + 48) / 48 * .8).clamp(0.0, 1.0);

  @override
  bool shouldRepaint(LoudPainter old) => old.loud != loud;
}

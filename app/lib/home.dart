import 'dart:io';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'export.dart';
import 'guide.dart';
import 'keep.dart';
import 'keys.dart';
import 'panels.dart';
import 'platform.dart' show touch;
import 'session.dart';
import 'ui.dart';
import 'update.dart';
import 'words.dart';

class Home extends StatefulWidget {
  const Home(this.s, {super.key});
  final Session s;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  late List<Map<String, dynamic>> projects = widget.s.projects();
  String ratio = '16:9', query = '';

  @override
  void initState() {
    super.initState();
    // Once, for whoever has just installed it.
    if (guide.isNew) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && projects.isEmpty) {
          showGuide(context);
        } else {
          guide.welcomed();
        }
      });
    }
  }

  String _nextName() {
    final taken = {for (final p in projects) p['name']};
    for (var i = projects.length + 1; ; i++) {
      if (!taken.contains('Video $i')) return 'Video $i';
    }
  }

  Future<void> _create({bool pick = true}) async {
    final files = pick
        ? await chooseMedia(context, widget.s)
        : const <String>[];
    if (pick && files.isEmpty) return;
    final (w, h) = ratios[ratio]!;
    if (widget.s.create(_nextName(), w, h)) {
      widget.s.import(files, addToTimeline: true);
    }
  }

  Future<void> _draft() async {
    final files = await chooseMedia(context, widget.s, picturesOnly: true);
    if (files.isEmpty || !mounted) return;
    final how = await showDialog<_How>(
      context: context,
      builder: (_) => DraftDialog(widget.s, files.length),
    );
    if (how == null) return;
    widget.s.draft(
      _nextName(),
      ratios[ratio]!,
      files,
      tune: how.tune,
      music: how.music,
      seconds: how.seconds,
    );
  }

  /// How many deleted projects can be restored.
  late int gone = _gone();
  int _gone() => ((widget.s.run('deleted') as List?) ?? const []).length;

  late List<Map<String, dynamic>> templates = _templates();
  List<Map<String, dynamic>> _templates() =>
      ((widget.s.run('templates') as List?) ?? const []).cast();

  void _refresh() {
    if (!mounted) return;
    setState(() {
      projects = widget.s.projects();
      templates = _templates();
      gone = _gone();
    });
  }

  Future<void> _fromTemplate(Map<String, dynamic> t) async {
    final n = t['places'] as int;
    final yes = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(tr(t['name']), style: heading),
        content: Text(
          tr(
            'Choose up to $n ${n == 1 ? 'video or photo' : 'videos or photos'}. With fewer, they repeat. Everything can be changed afterwards.',
          ),
          style: const TextStyle(fontSize: 13, height: 1.5),
        ),
        actions: [
          Btn('Cancel', onTap: () => Navigator.pop(context, false)),
          Btn(
            'Choose files',
            primary: true,
            icon: 'folder',
            onTap: () => Navigator.pop(context, true),
          ),
        ],
      ),
    );
    if (yes != true || !mounted) return;
    final files = await chooseMedia(context, widget.s, picturesOnly: true);
    if (files.isEmpty) return;
    widget.s.useTemplate(t['id'], t['name'], files);
  }

  Future<bool> _sure(String title, String text, String action) async =>
      await showDialog<bool>(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(tr(title), style: heading),
          content: Text(
            tr(text),
            style: const TextStyle(fontSize: 13, height: 1.5),
          ),
          actions: [
            Btn('Cancel', onTap: () => Navigator.pop(context, false)),
            Btn(
              action,
              primary: true,
              onTap: () => Navigator.pop(context, true),
            ),
          ],
        ),
      ) ==
      true;

  void _copy(Map<String, dynamic> p) {
    // Names have a limit.
    final name = '${p['name']}'.characters.take(100);
    widget.s.run('copy_project', {'id': p['id'], 'name': '$name (copy)'});
    _refresh();
  }

  Future<void> _delete(Map<String, dynamic> p) async {
    final yes = await _sure(
      'Delete “${p['name']}”?',
      'It stays in Recently deleted for 30 days. Your videos, photos and exported files stay where they are.',
      'Delete project',
    );
    if (!yes) return;
    widget.s.run('delete_project', {'id': p['id']});
    _refresh();
  }

  Future<void> _deleteTemplate(Map<String, dynamic> t) async {
    final yes = await _sure(
      'Delete the template “${t['name']}”?',
      'Videos already made with it are not affected.',
      'Delete template',
    );
    if (!yes) return;
    widget.s.run('delete_template', {'id': t['id']});
    _refresh();
  }

  Future<void> _dialog(Widget child) async {
    await showSheet<void>(context, child);
    _refresh();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      child: LayoutBuilder(
        builder: (context, box) {
          final phone = box.maxWidth < 700;
          final filled = [
            for (final p in projects)
              if (p['duration'] > 0) p,
          ];
          final look = query.trim().toLowerCase();
          final shown = [
            for (final p in projects)
              if ((p['name'] as String).toLowerCase().contains(look)) p,
          ];
          return SingleChildScrollView(
            padding: EdgeInsets.all(phone ? 20 : 32),
            child: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1160),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        const CustomPaint(
                          size: Size(24, 18),
                          painter: LogoPainter(),
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            tr('ClipCraft'),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: heading.copyWith(fontSize: 18),
                          ),
                        ),
                        IconBtn(
                          'help',
                          'How to make a video',
                          size: 44,
                          iconSize: 20,
                          onTap: () => showGuide(context),
                        ),
                        IconBtn(
                          'gear',
                          'Settings',
                          size: 44,
                          iconSize: 20,
                          onTap: () => _dialog(Settings(widget.s)),
                        ),
                      ],
                    ),
                    const SizedBox(height: 28),
                    _start(phone),
                    const SizedBox(height: 36),
                    // Whoever has projects came back for them; the others look for a way to begin.
                    if (projects.isNotEmpty) ...[
                      _projects(phone, shown, filled),
                      const SizedBox(height: 32),
                      _templateRow(phone),
                    ] else ...[
                      _templateRow(phone),
                      const SizedBox(height: 20),
                      _projects(phone, shown, filled),
                    ],
                  ],
                ),
              ),
            ),
          );
        },
      ),
    ),
  );

  Widget _templateRow(bool phone) => ValueListenableBuilder(
    valueListenable: widget.s.making,
    builder: (_, busy, _) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          tr(
            busy && (widget.s.packing.value == null || widget.s.drafting.value)
                ? 'Making your video…'
                : 'Templates',
          ),
          style: heading.copyWith(fontSize: 20),
        ),
        const SizedBox(height: 16),
        SizedBox(
          // Room for a name in two lines, however large.
          height:
              (phone ? 170 : 200) +
              6 +
              MediaQuery.textScalerOf(context).scale(12) * 3.4,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            // On a phone they come in from its edge.
            clipBehavior: phone ? ui.Clip.none : ui.Clip.hardEdge,
            itemCount: templates.length,
            separatorBuilder: (_, _) => const SizedBox(width: 12),
            itemBuilder: (_, i) => _template(templates[i], phone ? 170 : 200),
          ),
        ),
      ],
    ),
  );

  Widget _projects(
    bool phone,
    List<Map<String, dynamic>> shown,
    List<Map<String, dynamic>> filled,
  ) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Row(
        children: [
          Expanded(
            child: Text(tr('Projects'), style: heading.copyWith(fontSize: 20)),
          ),
          if (projects.length > 6 || query.isNotEmpty)
            SizedBox(
              width: phone ? 160 : 240,
              child: Field(
                query,
                (_) {},
                label: 'Search projects',
                hint: 'Search projects',
                onChanged: (v) => setState(() => query = v),
              ),
            ),
        ],
      ),
      const SizedBox(height: 16),
      if (projects.isEmpty)
        const RowGroup([
          EmptyState(
            'media',
            'No projects yet',
            'Everything you make is saved here by itself, and only on this device.',
          ),
        ])
      else if (shown.isEmpty)
        const Empty('Nothing matches.')
      else
        TileGrid(width: phone ? 170 : 270, [
          for (final p in shown) _project(p),
        ]),
      const SizedBox(height: 16),
      RowGroup([
        if (filled.length > 1)
          ListRow(
            icon: 'many',
            title: 'Export several',
            about: 'Make videos of more than one project at once',
            onTap: () => showExport(context, widget.s, phone, several: filled),
          ),
        ListRow(
          icon: 'safe',
          title: 'Back up and restore',
          about: 'Keep a copy of your projects, or bring them back',
          onTap: () => widget.s.isBusy
              ? widget.s.say('Wait until the other work is finished')
              : _dialog(KeepDialog(widget.s)),
        ),
        ListRow(
          icon: 'trash',
          title: 'Recently deleted',
          about: gone == 0
              ? 'Deleted projects stay here for 30 days'
              : gone == 1
              ? '1 project can be restored'
              : '$gone projects can be restored',
          color: C.quiet,
          onTap: () => _dialog(Deleted(widget.s)),
        ),
      ]),
    ],
  );

  Widget _start(bool phone) => Container(
    padding: EdgeInsets.all(phone ? 16 : 24),
    decoration: BoxDecoration(
      color: C.panel,
      borderRadius: BorderRadius.circular(16),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          tr('Start a new video'),
          style: heading.copyWith(fontSize: phone ? 20 : 26),
        ),
        const SizedBox(height: 16),
        Row(
          children: [
            for (final (i, e) in ratios.entries.indexed) ...[
              if (i > 0) const SizedBox(width: 10),
              Expanded(child: _ratio(e.key, e.value)),
            ],
          ],
        ),
        const SizedBox(height: 16),
        _choices(phone, [
          _least(
            180,
            phone,
            Btn(
              'Choose files',
              icon: 'folder',
              primary: true,
              height: 44,
              onTap: _create,
            ),
          ),
          _least(
            140,
            phone,
            Btn('Start empty', height: 44, onTap: () => _create(pick: false)),
          ),
          ListenableBuilder(
            listenable: Listenable.merge([widget.s.packing, widget.s.drafting]),
            builder: (_, _) {
              final busy = widget.s.packing.value;
              final own = widget.s.drafting.value;
              return _least(
                220,
                phone,
                Btn(
                  own
                      ? 'Cutting… ${percent(busy ?? 0)}. Stop'
                      : 'Make a first cut for me',
                  icon: own ? 'x' : 'effect',
                  height: 44,
                  onTap: own
                      ? () => widget.s.run('stop_packing')
                      : busy != null
                      ? null
                      : _draft,
                ),
              );
            },
          ),
          ListenableBuilder(
            listenable: Listenable.merge([widget.s.packing, widget.s.drafting]),
            builder: (_, _) =>
                _least(220, phone, switch (widget.s.packing.value) {
                  final double done when !widget.s.drafting.value => Btn(
                    'Opening… ${percent(done)}. Stop',
                    icon: 'x',
                    height: 44,
                    onTap: () => widget.s.run('stop_packing'),
                  ),
                  final busy => Btn(
                    'Open a project file',
                    icon: 'open',
                    height: 44,
                    onTap: busy == null ? widget.s.unpack : null,
                  ),
                }),
          ),
        ]),
      ],
    ),
  );

  /// One below the other over the whole width of a phone, elsewhere side by side.
  static Widget _choices(bool phone, List<Widget> all) => phone
      ? Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 10,
          children: all,
        )
      : Wrap(spacing: 10, runSpacing: 10, children: all);

  static Widget _least(double width, bool phone, Widget child) => phone
      ? child
      : ConstrainedBox(
          constraints: BoxConstraints(minWidth: width),
          child: child,
        );

  Widget _ratio(String name, (int, int) size) {
    final on = name == ratio;
    final k = 30 / (size.$1 > size.$2 ? size.$1 : size.$2);
    return Semantics(
      selected: on,
      button: true,
      label: name,
      excludeSemantics: true,
      onTap: () => setState(() => ratio = name),
      child: Material(
        color: C.raised,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: BorderSide(color: on ? C.accent : C.raised, width: 2),
        ),
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: () => setState(() => ratio = name),
          child: Container(
            constraints: const BoxConstraints(minHeight: 92),
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                SizedBox(
                  height: 38,
                  child: Center(
                    child: Container(
                      width: size.$1 * k,
                      height: size.$2 * k,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(3),
                        border: Border.all(
                          width: 1.7,
                          color: on ? C.accent : C.quiet,
                        ),
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: 6),
                Text(
                  tr(name),
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _template(Map<String, dynamic> t, double height) {
    final cover = t['cover'] as String?, name = t['name'] as String;
    final aspect = (t['width'] as int) / (t['height'] as int);
    final own = t['own'] == true;
    return SizedBox(
      width: height * aspect.clamp(0.6, 1.8),
      child: Stack(
        children: [
          Tile(
            label: name,
            aspect: aspect.clamp(0.6, 1.8),
            onTap: widget.s.making.value ? null : () => _fromTemplate(t),
            child: Stack(
              fit: StackFit.expand,
              children: [
                if (cover != null)
                  Image.file(File(cover), fit: BoxFit.contain)
                else if (!own)
                  Image.asset(
                    'assets/looks/template_${name.toLowerCase().replaceAll(' ', '_')}.png',
                    fit: BoxFit.cover,
                  )
                else
                  const Center(child: Ico('media', size: 28, color: C.quiet)),
                Positioned(
                  left: 6,
                  top: 6,
                  child: badge('${t['places']} · ${short(t['duration'])}'),
                ),
              ],
            ),
          ),
          if (own)
            Positioned(
              right: 4,
              top: 4,
              child: _bin('Delete $name', () => _deleteTemplate(t)),
            ),
        ],
      ),
    );
  }

  Widget _bin(String label, VoidCallback onTap, [String icon = 'trash']) =>
      Container(
        decoration: BoxDecoration(
          color: C.ink.withValues(alpha: 0.7),
          borderRadius: BorderRadius.circular(8),
        ),
        child: IconBtn(
          icon,
          label,
          size: touch ? 40 : 32,
          iconSize: 16,
          onTap: onTap,
        ),
      );

  Widget _project(Map<String, dynamic> p) {
    final cover = p['cover'] as String?;
    return Stack(
      children: [
        Tile(
          label: p['name'],
          onTap: () => widget.s.open(p['id']),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (cover != null)
                Image.file(
                  File(cover),
                  key: ValueKey(p['modified']),
                  fit: BoxFit.contain,
                  errorBuilder: (_, _, _) => const SizedBox(),
                )
              else
                const Center(child: Ico('media', size: 28, color: C.quiet)),
              Positioned(
                left: 8,
                bottom: 8,
                child: badge(
                  '${short(p['duration'])} · ${tr(ago(p['modified'] as int))}',
                ),
              ),
            ],
          ),
        ),
        Positioned(
          right: 4,
          top: 4,
          child: Row(
            children: [
              _bin('Copy ${p['name']}', () => _copy(p), 'copy'),
              const SizedBox(width: 4),
              _bin('Delete ${p['name']}', () => _delete(p)),
            ],
          ),
        ),
      ],
    );
  }
}

typedef _How = ({String? tune, String? music, int seconds});

/// Asks how a first cut should be made.
class DraftDialog extends StatefulWidget {
  const DraftDialog(this.s, this.files, {super.key});
  final Session s;
  final int files;
  @override
  State<DraftDialog> createState() => _DraftDialogState();
}

class _DraftDialogState extends State<DraftDialog> {
  late final List<String> _all = (widget.s.options['music'] as List).cast();
  late String music = _all.first;
  String? tune;
  int length = 30;

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(tr('Make a first cut'), style: heading),
    content: SizedBox(
      width: 420,
      child: SingleChildScrollView(
        child: column([
          Text(
            tr(
              'The best moments of ${widget.files == 1 ? 'your file' : 'your ${widget.files} files'}, in the order you chose them. With music, the shots change on its beat. Everything can be changed afterwards.',
            ),
            style: const TextStyle(fontSize: 13, height: 1.5),
          ),
          Pick(
            'Music',
            [..._all, 'none', 'own'],
            tune != null ? 'own' : music,
            (v) async {
              if (v != 'own') {
                return setState(() {
                  music = v;
                  tune = null;
                });
              }
              final f = await chooseMedia(context, widget.s, soundOnly: true);
              if (f.isNotEmpty && mounted) setState(() => tune = f.first);
            },
            name: (v) => switch (v) {
              'none' => 'No music, keep the sound',
              'own' =>
                tune?.split(Platform.pathSeparator).last ?? 'From a file…',
              _ => title(v),
            },
          ),
          const Label('Length'),
          Seg(
            const {15: '15 s', 30: '30 s', 60: '1 min', 180: '3 min'},
            length,
            (v) => setState(() => length = v),
          ),
        ]),
      ),
    ),
    actions: [
      Btn('Cancel', onTap: () => Navigator.pop(context)),
      Btn(
        'Make it',
        icon: 'effect',
        primary: true,
        onTap: () => Navigator.pop<_How>(context, (
          tune: tune,
          music: tune == null && music != 'none' ? music : null,
          seconds: length,
        )),
      ),
    ],
  );
}

/// Projects deleted in the last 30 days.
class Deleted extends StatefulWidget {
  const Deleted(this.s, {super.key});
  final Session s;
  @override
  State<Deleted> createState() => _DeletedState();
}

class _DeletedState extends State<Deleted> {
  late List<Map<String, dynamic>> gone = _load();
  String? sure;
  List<Map<String, dynamic>> _load() =>
      ((widget.s.run('deleted') as List?) ?? const []).cast();

  void _do(String cmd, String id) {
    widget.s.run(cmd, {'id': id});
    setState(() {
      gone = _load();
      sure = null;
    });
  }

  /// How long it stays; the engine noted when it was deleted.
  static String _left(int since) {
    final passed = DateTime.now().difference(
      DateTime.fromMillisecondsSinceEpoch(since * 1000),
    );
    final days = (30 - passed.inDays).clamp(1, 30);
    return days == 1 ? '1 day left' : '$days days left';
  }

  void _eraseAll() {
    for (final p in gone) {
      widget.s.run('erase', {'id': p['id']});
    }
    setState(() {
      gone = _load();
      sure = null;
    });
  }

  @override
  Widget build(BuildContext context) => SheetFrame(
    title: 'Recently deleted',
    about: gone.isEmpty
        ? null
        : 'Projects stay here for 30 days. After that they are gone for good.',
    actions: [
      if (gone.length > 1)
        sure == 'all'
            ? Btn('Really delete all ${gone.length}?', onTap: _eraseAll)
            : Btn(
                'Delete all for good',
                icon: 'trash',
                onTap: () => setState(() => sure = 'all'),
              ),
    ],
    child: gone.isEmpty
        ? const EmptyState(
            'trash',
            'Nothing here',
            'Deleted projects stay here for 30 days.',
          )
        : RowGroup(color: C.ink, [for (final p in gone) _row(p)]),
  );

  Widget _row(Map<String, dynamic> p) {
    final cover = p['cover'] as String?, asked = sure == p['id'];
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 12, 12, 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: Container(
                  width: 72,
                  height: 46,
                  color: C.raised,
                  child: cover == null
                      ? const Center(
                          child: Ico('media', size: 18, color: C.quiet),
                        )
                      : Image.file(
                          File(cover),
                          fit: BoxFit.cover,
                          errorBuilder: (_, _, _) => const SizedBox(),
                        ),
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      p['name'],
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 14,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      '${short(p['duration'] as int)} · ${tr(_left(p['modified'] as int))}',
                      style: small,
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Row(
            spacing: 8,
            children: [
              Expanded(
                child: Btn(
                  asked ? 'Really delete?' : 'Delete for good',
                  side: 8,
                  onTap: () => asked
                      ? _do('erase', p['id'])
                      : setState(() => sure = p['id']),
                ),
              ),
              Expanded(
                child: Btn(
                  'Restore',
                  primary: true,
                  side: 8,
                  onTap: () => _do('restore', p['id']),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class Settings extends StatefulWidget {
  const Settings(this.s, {super.key});
  final Session s;
  @override
  State<Settings> createState() => _SettingsState();
}

class _SettingsState extends State<Settings> {
  late Map used = widget.s.run('storage') ?? const {'cache': 0, 'media': 0};

  static String _size(int bytes) => bytes < 1 << 30
      ? '${(bytes / (1 << 20)).toStringAsFixed(bytes < 10 << 20 ? 1 : 0)} MB'
      : '${(bytes / (1 << 30)).toStringAsFixed(1)} GB';

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(tr('Settings'), style: heading),
    content: SizedBox(
      width: 420,
      child: SingleChildScrollView(
        child: column([
          const Label('Language of the menus'),
          ValueListenableBuilder(
            valueListenable: language,
            builder: (_, now, _) => Seg(
              const {'': 'Auto', ...languageNames},
              now,
              widget.s.setLanguage,
            ),
          ),
          if (!Platform.isAndroid && !Platform.isIOS)
            Btn(
              'Keyboard shortcuts',
              onTap: () => showDialog<void>(
                context: context,
                builder: (_) => KeysDialog(widget.s),
              ),
            ),
          ...previewSettings(widget.s),
          const Label('Storage'),
          Text(
            '${tr('Media copied into ClipCraft: ${_size(used['media'])}')}\n${tr('Previews and light copies: ${_size(used['cache'])}')}',
            style: const TextStyle(fontSize: 13, height: 1.6),
          ),
          Btn(
            'Clear previews and light copies',
            icon: 'trash',
            onTap: used['cache'] == 0
                ? null
                : () {
                    widget.s.run('clear_cache');
                    setState(() => used = widget.s.run('storage') ?? used);
                  },
          ),
          const Empty('They are made again when a project needs them.'),
          const Label('About'),
          Text(
            tr('ClipCraft $version. Your films stay on this device.'),
            style: TextStyle(fontSize: 13),
          ),
          if (canUpdate)
            Btn(
              'Check for updates',
              icon: 'get',
              onTap: () => showDialog<void>(
                context: context,
                builder: (_) => UpdateDialog(widget.s),
              ),
            ),
          Btn(
            'Problem report',
            onTap: () => showDialog<void>(
              context: context,
              builder: (_) => ProblemDialog(widget.s),
            ),
          ),
          Btn(
            'Licences',
            onTap: () => showLicensePage(
              context: context,
              applicationName: 'ClipCraft',
              applicationVersion: version,
            ),
          ),
        ]),
      ),
    ),
    actions: [Btn('Close', onTap: () => Navigator.pop(context))],
  );
}

class LogoPainter extends CustomPainter {
  const LogoPainter();
  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    void block(double x, double y, double ww, Color c) => canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(w * x, h * y, w * ww, h * 0.44),
        const Radius.circular(2),
      ),
      Paint()..color = c,
    );
    block(0, 0, 0.6, C.accent);
    block(0.68, 0, 0.32, C.text);
    block(0, 0.56, 0.32, C.text);
    block(0.4, 0.56, 0.6, C.accent);
  }

  @override
  bool shouldRepaint(LogoPainter old) => false;
}

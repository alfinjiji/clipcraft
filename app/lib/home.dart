import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'panels.dart';
import 'session.dart';
import 'ui.dart';

class Home extends StatefulWidget {
  const Home(this.s, {super.key});
  final Session s;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  late List<Map<String, dynamic>> projects = widget.s.projects();
  String ratio = '16:9', query = '';

  String _nextName() {
    final taken = {for (final p in projects) p['name']};
    for (var i = projects.length + 1; ; i++) {
      if (!taken.contains('Video $i')) return 'Video $i';
    }
  }

  Future<void> _create({bool pick = true}) async {
    final files = pick ? await chooseMedia(widget.s) : const <String>[];
    if (pick && files.isEmpty) return;
    final (w, h) = ratios[ratio]!;
    if (widget.s.create(_nextName(), w, h)) {
      widget.s.import(files, addToTimeline: true);
    }
  }

  Future<void> _delete(Map<String, dynamic> p) async {
    final yes = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Delete “${p['name']}”?', style: heading),
        content: const Text(
          'The project is removed for good. Your videos, photos and exported files stay where they are.',
          style: TextStyle(fontSize: 13, height: 1.5),
        ),
        actions: [
          Btn('Cancel', onTap: () => Navigator.pop(context, false)),
          Btn(
            'Delete project',
            primary: true,
            onTap: () => Navigator.pop(context, true),
          ),
        ],
      ),
    );
    if (yes != true) return;
    widget.s.run('delete_project', {'id': p['id']});
    if (mounted) setState(() => projects = widget.s.projects());
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      child: LayoutBuilder(
        builder: (context, box) {
          final phone = box.maxWidth < 700;
          final shown = projects.where(
            (p) => (p['name'] as String).toLowerCase().contains(
              query.toLowerCase(),
            ),
          );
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
                        Text(
                          'ClipCraft',
                          style: heading.copyWith(fontSize: 18),
                        ),
                      ],
                    ),
                    const SizedBox(height: 28),
                    _start(phone),
                    const SizedBox(height: 36),
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            'Projects',
                            style: heading.copyWith(fontSize: 20),
                          ),
                        ),
                        if (projects.length > 6)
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
                      const Empty(
                        'Your projects appear here. Everything is kept on this device.',
                      )
                    else
                      TileGrid(width: phone ? 170 : 270, [
                        for (final p in shown) _project(p),
                      ]),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    ),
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
          'Start a new video',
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
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            SizedBox(
              width: 180,
              child: Btn(
                'Choose files',
                icon: 'folder',
                primary: true,
                height: 44,
                onTap: _create,
              ),
            ),
            SizedBox(
              width: 140,
              child: Btn(
                'Start empty',
                height: 44,
                onTap: () => _create(pick: false),
              ),
            ),
          ],
        ),
      ],
    ),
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
          child: SizedBox(
            height: 92,
            child: Column(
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
                  name,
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
                child: badge(short(p['duration'])),
              ),
            ],
          ),
        ),
        Positioned(
          right: 4,
          top: 4,
          child: Container(
            decoration: BoxDecoration(
              color: C.ink.withValues(alpha: 0.7),
              borderRadius: BorderRadius.circular(8),
            ),
            child: IconBtn(
              'trash',
              'Delete ${p['name']}',
              size: 32,
              iconSize: 16,
              onTap: () => _delete(p),
            ),
          ),
        ),
      ],
    );
  }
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

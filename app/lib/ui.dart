import 'dart:math' show max, min;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'icons.dart';
import 'platform.dart' show touch;
import 'words.dart';

export 'words.dart' show sentence, tr;

abstract final class C {
  static const ink = Color(0xFF111318);
  static const panel = Color(0xFF191C23);
  static const raised = Color(0xFF232732);
  static const line = Color(0xFF2E3340);
  static const text = Color(0xFFF1F3F7);
  static const quiet = Color(0xFFA3AAB8);
  static const accent = Color(0xFFD6EE4E);
  static const onAccent = Color(0xFF14170A);
  static const stage = Color(0xFF0B0C10);
  static const video = Color(0xFF4F78A8);
  static const overlay = Color(0xFF8E68B4);
  static const layer = Color(0xFFB0507E);
  static const title = Color(0xFFD99A3D);
  static const audio = Color(0xFF26796B);
  static const danger = Color(0xFFFF8A7A);
}

/// How tall things to press are.
final tall = touch ? 44.0 : 36.0;

const heading = TextStyle(
  fontFamily: 'Space Grotesk',
  fontWeight: FontWeight.w600,
  fontSize: 16,
  color: C.text,
);
const small = TextStyle(fontSize: 12, color: C.quiet);
const digits = TextStyle(
  fontFeatures: [FontFeature.tabularFigures()],
  fontSize: 13,
  color: C.quiet,
);

ThemeData theme() {
  final base = ThemeData(
    brightness: Brightness.dark,
    fontFamily: 'Inter',
    colorScheme: const ColorScheme.dark(
      primary: C.accent,
      onPrimary: C.onAccent,
      surface: C.panel,
      onSurface: C.text,
      error: C.danger,
      outline: C.line,
    ),
    scaffoldBackgroundColor: C.ink,
    splashFactory: NoSplash.splashFactory,
  );
  const none = RoundedRectangleBorder(
    borderRadius: BorderRadius.all(Radius.circular(12)),
  );
  return base.copyWith(
    textTheme: base.textTheme.apply(bodyColor: C.text, displayColor: C.text),
    dialogTheme: const DialogThemeData(backgroundColor: C.panel, shape: none),
    popupMenuTheme: const PopupMenuThemeData(
      color: C.raised,
      shape: none,
      textStyle: TextStyle(fontFamily: 'Inter', fontSize: 13, color: C.text),
    ),
    snackBarTheme: const SnackBarThemeData(
      backgroundColor: C.raised,
      behavior: SnackBarBehavior.floating,
      shape: none,
      contentTextStyle: TextStyle(
        fontFamily: 'Inter',
        fontSize: 13,
        color: C.text,
      ),
    ),
    tooltipTheme: const TooltipThemeData(
      waitDuration: Duration(milliseconds: 500),
      decoration: BoxDecoration(
        color: C.raised,
        borderRadius: BorderRadius.all(Radius.circular(6)),
      ),
      textStyle: TextStyle(fontFamily: 'Inter', fontSize: 12, color: C.text),
    ),
    sliderTheme: const SliderThemeData(
      trackHeight: 4,
      activeTrackColor: C.text,
      inactiveTrackColor: C.line,
      thumbColor: C.text,
      overlayColor: Color(0x22F1F3F7),
      thumbShape: RoundSliderThumbShape(enabledThumbRadius: 8, elevation: 0),
      overlayShape: RoundSliderOverlayShape(overlayRadius: 16),
    ),
  );
}

class Ico extends StatelessWidget {
  const Ico(this.name, {super.key, this.size = 18, this.color = C.text});
  final String name;
  final double size;
  final Color color;
  @override
  Widget build(BuildContext context) =>
      CustomPaint(size: Size.square(size), painter: _IcoPainter(name, color));
}

void drawIcon(Canvas canvas, String name, Offset at, double size, Color color) {
  canvas.save();
  canvas.translate(at.dx, at.dy);
  canvas.scale(size / 24);
  final solid = name == 'play';
  canvas.drawPath(
    iconPath(name),
    Paint()
      ..color = color
      ..style = solid ? PaintingStyle.fill : PaintingStyle.stroke
      ..strokeWidth = name == 'more' ? 3 : 1.7
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round,
  );
  canvas.restore();
}

class _IcoPainter extends CustomPainter {
  _IcoPainter(this.name, this.color);
  final String name;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) =>
      drawIcon(canvas, name, Offset.zero, size.width, color);
  @override
  bool shouldRepaint(_IcoPainter old) => old.name != name || old.color != color;
}

class Btn extends StatelessWidget {
  const Btn(
    this.label, {
    super.key,
    this.icon,
    this.primary = false,
    required this.onTap,
    this.height,
    this.side = 14,
  });

  /// Room left and right of what stands in it.
  final double side;
  final String label;
  final String? icon;
  final bool primary;
  final VoidCallback? onTap;
  final double? height;
  @override
  Widget build(BuildContext context) {
    final ink = primary ? C.onAccent : C.text;
    return Opacity(
      opacity: onTap == null ? 0.4 : 1,
      child: Material(
        color: primary ? C.accent : C.raised,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(10),
          side: BorderSide(color: primary ? C.accent : C.line),
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Container(
            constraints: BoxConstraints(minHeight: height ?? tall),
            padding: EdgeInsets.symmetric(horizontal: side, vertical: 6),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                if (icon != null) ...[
                  Ico(icon!, size: 16, color: ink),
                  const SizedBox(width: 8),
                ],
                Flexible(
                  child: Text(
                    tr(label),
                    // Grows rather than cut off words of a longer language.
                    maxLines: 2,
                    textAlign: TextAlign.center,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                      color: ink,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class IconBtn extends StatelessWidget {
  const IconBtn(
    this.icon,
    this.label, {
    super.key,
    required this.onTap,
    this.color = C.text,
    this.size = 36,
    this.iconSize = 18,
  });
  final String icon, label;
  final VoidCallback? onTap;
  final Color color;
  final double size, iconSize;
  @override
  Widget build(BuildContext context) => Tooltip(
    message: tr(label),
    child: Semantics(
      button: true,
      label: tr(label),
      excludeSemantics: true,
      onTap: onTap,
      child: Material(
        type: MaterialType.transparency,
        child: InkWell(
          borderRadius: BorderRadius.circular(10),
          onTap: onTap,
          child: SizedBox.square(
            dimension: size,
            child: Center(
              child: Ico(
                icon,
                size: iconSize,
                color: onTap == null ? color.withValues(alpha: 0.35) : color,
              ),
            ),
          ),
        ),
      ),
    ),
  );
}

/// Segmented choice. A null value in [items] order means nothing is chosen.
/// Goes on in another row where the words would not fit.
class Seg<T> extends StatelessWidget {
  const Seg(this.items, this.value, this.onChanged, {super.key});
  final Map<T, String> items;
  final T? value;
  final ValueChanged<T>? onChanged;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(3),
    decoration: BoxDecoration(
      color: C.ink,
      borderRadius: BorderRadius.circular(10),
      border: Border.all(color: C.line),
    ),
    child: LayoutBuilder(
      builder: (context, box) {
        final all = items.entries.toList();
        final n = _columns(context, box.maxWidth);
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var i = 0; i < all.length; i += n)
              Row(
                children: [
                  for (var k = i; k < i + n; k++)
                    Expanded(
                      child: k < all.length ? _one(all[k]) : const SizedBox(),
                    ),
                ],
              ),
          ],
        );
      },
    ),
  );

  static const _style = TextStyle(fontSize: 12, fontWeight: FontWeight.w600);

  /// How many fit beside each other, in rows about as long as each other.
  int _columns(BuildContext context, double width) {
    if (items.length < 2 || !width.isFinite) return max(1, items.length);
    var widest = 0.0;
    for (final label in items.values) {
      final text = TextPainter(
        text: TextSpan(
          text: tr(label),
          style: DefaultTextStyle.of(context).style.merge(_style),
        ),
        textDirection: TextDirection.ltr,
        textScaler: MediaQuery.textScalerOf(context),
        maxLines: 1,
      )..layout();
      widest = max(widest, text.width);
      text.dispose();
    }
    final fit = (width / (widest + 8)).floor().clamp(1, items.length);
    return (items.length / (items.length / fit).ceil()).ceil();
  }

  Widget _one(MapEntry<T, String> e) => Semantics(
    button: true,
    selected: e.key == value,
    child: Material(
      color: e.key == value ? C.raised : Colors.transparent,
      borderRadius: BorderRadius.circular(8),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: onChanged == null ? null : () => onChanged!(e.key),
        child: Container(
          height: tall - 4,
          alignment: Alignment.center,
          child: Text(
            tr(e.value),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: _style.copyWith(color: e.key == value ? C.text : C.quiet),
          ),
        ),
      ),
    ),
  );
}

/// A labelled slider. Double-click the value to reset it.
class Dial extends StatefulWidget {
  const Dial(
    this.label, {
    super.key,
    required this.value,
    required this.min,
    required this.max,
    required this.show,
    required this.onChanged,
    required this.group,
    this.reset,
    this.keyed,
    this.onKey,
  });
  final String label;
  final double value, min, max;
  final String Function(double) show;

  /// Receives the value and the undo group of the drag.
  final void Function(double, String) onChanged;
  final String Function() group;
  final double? reset;

  /// Null hides the keyframe button; true when a keyframe is under the playhead.
  final bool? keyed;
  final VoidCallback? onKey;
  @override
  State<Dial> createState() => _DialState();
}

class _DialState extends State<Dial> {
  String? _group;
  @override
  Widget build(BuildContext context) {
    final w = widget;
    return Column(
      children: [
        SizedBox(
          height: touch ? 36 : 28,
          child: Row(
            children: [
              Expanded(
                child: Text(
                  tr(w.label),
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 13),
                ),
              ),
              if (w.keyed != null)
                IconBtn(
                  'key',
                  w.keyed!
                      ? 'Remove ${w.label} keyframe'
                      : 'Add ${w.label} keyframe',
                  onTap: w.onKey,
                  size: touch ? 40 : 28,
                  iconSize: touch ? 16 : 14,
                  color: w.keyed! ? C.accent : C.quiet,
                ),
              Tooltip(
                message: w.reset == null ? '' : tr('Double-click to reset'),
                child: GestureDetector(
                  onDoubleTap: w.reset == null
                      ? null
                      : () => w.onChanged(w.reset!, w.group()),
                  child: Container(
                    constraints: const BoxConstraints(minWidth: 48),
                    alignment: Alignment.centerRight,
                    child: Text(w.show(w.value), style: digits),
                  ),
                ),
              ),
            ],
          ),
        ),
        SizedBox(
          height: touch ? 36 : 28,
          child: SliderTheme(
            data: SliderTheme.of(context).copyWith(
              trackShape: _FromZero(
                w.min < 0 && w.max > 0 ? -w.min / (w.max - w.min) : 0,
              ),
            ),
            child: Slider(
              // On phones its ends keep off the edges of the screen, where a drag means
              // "back" to Android and would close the panel.
              padding: EdgeInsets.symmetric(horizontal: touch ? 24 : 8),
              value: w.value.clamp(w.min, w.max),
              min: w.min,
              max: w.max,
              semanticFormatterCallback: w.show,
              onChangeStart: (_) => _group = w.group(),
              // Keyboard changes arrive without a drag start.
              onChanged: (v) => w.onChanged(v, _group ?? w.group()),
              onChangeEnd: (_) => _group = null,
            ),
          ),
        ),
      ],
    );
  }
}

/// Fills a slider's track from where its value is zero, not always from its beginning.
class _FromZero extends SliderTrackShape with BaseSliderTrackShape {
  const _FromZero(this.zero);

  /// Where on the track that is, 0 to 1.
  final double zero;
  @override
  void paint(
    PaintingContext context,
    Offset offset, {
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required Animation<double> enableAnimation,
    required TextDirection textDirection,
    required Offset thumbCenter,
    Offset? secondaryOffset,
    bool isDiscrete = false,
    bool isEnabled = false,
  }) {
    final r = getPreferredRect(
      parentBox: parentBox,
      offset: offset,
      sliderTheme: sliderTheme,
    );
    final round = Radius.circular(r.height / 2);
    final from = r.left + r.width * zero;
    void fill(double a, double b, Color? color) => context.canvas.drawRRect(
      RRect.fromLTRBR(a, r.top, b, r.bottom, round),
      Paint()..color = color!,
    );
    fill(r.left, r.right, sliderTheme.inactiveTrackColor);
    fill(
      min(from, thumbCenter.dx),
      max(from, thumbCenter.dx),
      sliderTheme.activeTrackColor,
    );
    // Shows where zero is while the thumb is elsewhere.
    if (zero > 0) {
      context.canvas.drawRRect(
        RRect.fromLTRBR(
          from - 1,
          r.top - 3,
          from + 1,
          r.bottom + 3,
          const Radius.circular(1),
        ),
        Paint()..color = sliderTheme.activeTrackColor!,
      );
    }
  }
}

String percent(double v) => '${(v * 100).round()}%';

class Tile extends StatelessWidget {
  const Tile({
    super.key,
    required this.label,
    required this.child,
    required this.onTap,
    this.selected = false,
    this.aspect = 1.6,
    this.named = true,
  });

  /// Whether the label is also written below.
  final bool named;
  final String label;
  final Widget child;
  final VoidCallback? onTap;
  final bool selected;
  final double aspect;

  /// In two lines if need be. A word is made smaller rather than broken in two, but not the long
  /// name of a file, which would become too small to read.
  Widget _name(String name) {
    final word = name.length <= 16 && !name.contains(' ');
    final text = Text(
      name,
      maxLines: word ? 1 : 2,
      overflow: TextOverflow.ellipsis,
      style: TextStyle(
        fontSize: 12,
        fontWeight: FontWeight.w500,
        color: selected ? C.text : C.quiet,
      ),
    );
    return word ? FittedBox(fit: BoxFit.scaleDown, child: text) : text;
  }

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    selected: selected,
    label: tr(label),
    excludeSemantics: true,
    onTap: onTap,
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          AspectRatio(
            aspectRatio: aspect,
            child: Container(
              foregroundDecoration: BoxDecoration(
                borderRadius: BorderRadius.circular(10),
                border: selected ? Border.all(color: C.accent, width: 2) : null,
              ),
              child: Material(
                color: C.raised,
                borderRadius: BorderRadius.circular(10),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: onTap,
                  child: SizedBox.expand(child: child),
                ),
              ),
            ),
          ),
          if (named) ...[const SizedBox(height: 6), _name(tr(label))],
        ],
      ),
    ),
  );
}

class TileGrid extends StatelessWidget {
  const TileGrid(this.children, {super.key, this.width = 118, this.most = 8});
  final List<Widget> children;
  final int most;
  final double width;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final n = (box.maxWidth / width).round().clamp(2, most);
      final w = (box.maxWidth - 12 * (n - 1)) / n;
      return Wrap(
        spacing: 12,
        runSpacing: 12,
        children: [
          for (final c in children)
            SizedBox(width: w.floorToDouble(), child: c),
        ],
      );
    },
  );
}

const swatches = [
  Color(0xFFFFFFFF),
  Color(0xFF14170A),
  Color(0xFFD6EE4E),
  Color(0xFFF2B84B),
  Color(0xFFE9738A),
  Color(0xFFA9D8EA),
  Color(0xFF2B1B3D),
  Color(0xFF35B56A),
];

List<double> rgba(Color c) => [c.r, c.g, c.b, c.a];
Color fromRgba(List v) => Color.from(
  alpha: v.length > 3 ? (v[3] as num).toDouble() : 1,
  red: (v[0] as num).toDouble(),
  green: (v[1] as num).toDouble(),
  blue: (v[2] as num).toDouble(),
);

/// Swatches plus a hexadecimal field for any other colour.
class ColorRow extends StatelessWidget {
  const ColorRow(this.label, this.value, this.onChanged, {super.key});
  final String label;
  final Color value;
  final ValueChanged<Color> onChanged;
  static final _side = touch ? 38.0 : 30.0;

  static String hex(Color c) =>
      (c.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0').toUpperCase();

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Row(
        children: [
          Expanded(child: Label(label)),
          SizedBox(
            // Six wide digits and the room around them, however large.
            width: max(92, MediaQuery.textScalerOf(context).scale(13) * 5 + 27),
            child: Field(hex(value), (v) {
              final n = int.tryParse(v.replaceAll('#', ''), radix: 16);
              if (n != null && v.replaceAll('#', '').length == 6) {
                onChanged(Color(0xFF000000 | n));
              }
            }, label: '$label, hexadecimal'),
          ),
        ],
      ),
      const SizedBox(height: 6),
      Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final c in swatches)
            Semantics(
              button: true,
              label: tr('Colour ${hex(c)}'),
              child: InkWell(
                onTap: () => onChanged(c),
                borderRadius: BorderRadius.circular(8),
                child: Container(
                  width: _side,
                  height: _side,
                  decoration: BoxDecoration(
                    color: c,
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(
                      width: 2,
                      color: hex(c) == hex(value) && value.a > 0
                          ? C.accent
                          : C.line,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    ],
  );
}

class Label extends StatelessWidget {
  const Label(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 6),
    child: Text(tr(text), style: small),
  );
}

/// Text field that follows outside changes and reports when editing ends.
class Field extends StatefulWidget {
  const Field(
    this.value,
    this.onDone, {
    super.key,
    required this.label,
    this.onChanged,
    this.onEnter,
    this.lines = 1,
    this.hint,
  });
  final String value, label;
  final String? hint;
  final ValueChanged<String> onDone;
  final ValueChanged<String>? onChanged;

  /// For the enter key, which then searches.
  final VoidCallback? onEnter;
  final int lines;
  @override
  State<Field> createState() => _FieldState();
}

class _FieldState extends State<Field> {
  late final _text = TextEditingController(text: widget.value);
  final _focus = FocusNode();
  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus && _text.text != widget.value) {
        widget.onDone(_text.text);
        // A refused value falls back to the real one.
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && widget.onChanged == null) _text.text = widget.value;
        });
      }
    });
  }

  @override
  void didUpdateWidget(Field old) {
    super.didUpdateWidget(old);
    if (old.value != widget.value && _text.text != widget.value) {
      _text.text = widget.value;
    }
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    label: tr(widget.label),
    child: TextField(
      controller: _text,
      focusNode: _focus,
      minLines: widget.lines,
      maxLines: widget.lines,
      style: const TextStyle(fontSize: 13),
      onChanged: widget.onChanged,
      textInputAction: widget.onEnter == null ? null : TextInputAction.search,
      onSubmitted: widget.lines == 1
          ? (_) {
              _focus.unfocus();
              widget.onEnter?.call();
            }
          : null,
      decoration: InputDecoration(
        isDense: true,
        hintText: widget.hint == null ? null : tr(widget.hint!),
        hintStyle: const TextStyle(color: C.quiet),
        filled: true,
        fillColor: C.ink,
        contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 9),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: C.line),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: C.accent),
        ),
      ),
    ),
  );
}

/// Rows of one height inside something that scrolls. Only those near the visible part are made, as
/// there can be thousands, and the one being typed in.
class LazyRows extends StatefulWidget {
  const LazyRows({
    super.key,
    required this.ids,
    required this.height,
    required this.gap,
    required this.row,
  });

  /// What tells the rows apart when some are added or taken away.
  final List<String> ids;
  final double height, gap;
  final Widget Function(int) row;
  @override
  State<LazyRows> createState() => _LazyRowsState();
}

class _LazyRowsState extends State<LazyRows> {
  ScrollPosition? _scroll;
  String? _typing;
  int _from = 0, _to = 20;

  double get _step => widget.height + widget.gap;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _scroll?.removeListener(_look);
    _scroll = Scrollable.maybeOf(context)?.position?..addListener(_look);
  }

  @override
  void dispose() {
    _scroll?.removeListener(_look);
    super.dispose();
  }

  /// Finds out which rows are near the visible part.
  void _look() {
    if (!mounted) return;
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _look());
      return;
    }
    final me = context.findRenderObject() as RenderBox?;
    final around =
        Scrollable.maybeOf(context)?.context.findRenderObject() as RenderBox?;
    if (me == null || around == null || !me.hasSize || !around.hasSize) return;
    final top = me.localToGlobal(Offset.zero, ancestor: around).dy;
    final view = around.size.height, more = max(view, 600.0);
    final from = ((-top - more / 2) / _step).floor(),
        to = ((view - top + more / 2) / _step).ceil();
    // Those that are made reach further than those that must be, so most movements change nothing.
    if (from >= _from &&
        to <= _to &&
        _to - _from <= (view + 3 * more) / _step) {
      return;
    }
    final extra = (more / 2 / _step).ceil();
    setState(() {
      _from = from - extra;
      _to = to + extra;
    });
  }

  @override
  Widget build(BuildContext context) {
    WidgetsBinding.instance.addPostFrameCallback((_) => _look());
    final n = widget.ids.length, all = _scroll == null;
    return SizedBox(
      height: max(0, n * _step - widget.gap),
      child: Stack(
        children: [
          for (var i = 0; i < n; i++)
            if (all || i >= _from && i < _to || widget.ids[i] == _typing)
              Positioned(
                key: ValueKey(widget.ids[i]),
                top: i * _step,
                left: 0,
                right: 0,
                height: widget.height,
                child: Focus(
                  canRequestFocus: false,
                  skipTraversal: true,
                  onFocusChange: (on) {
                    if (on) {
                      _typing = widget.ids[i];
                    } else if (_typing == widget.ids[i]) {
                      _typing = null;
                    }
                  },
                  child: widget.row(i),
                ),
              ),
        ],
      ),
    );
  }
}

class Pick extends StatelessWidget {
  const Pick(
    this.label,
    this.items,
    this.value,
    this.onChanged, {
    super.key,
    this.name = title,
  });

  /// What an item is called on screen.
  final String Function(String) name;
  final String label, value;
  final List<String> items;
  final ValueChanged<String> onChanged;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Label(label),
      PopupMenuButton<String>(
        tooltip: tr(label),
        initialValue: value,
        constraints: const BoxConstraints(maxHeight: 360, minWidth: 180),
        onSelected: onChanged,
        itemBuilder: (_) => [
          for (final i in items)
            PopupMenuItem(value: i, height: tall, child: Text(tr(name(i)))),
        ],
        child: Container(
          height: tall,
          padding: const EdgeInsets.symmetric(horizontal: 10),
          decoration: BoxDecoration(
            color: C.ink,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: C.line),
          ),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  tr(name(value)),
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 13),
                ),
              ),
              const Ico('down', size: 16, color: C.quiet),
            ],
          ),
        ),
      ),
    ],
  );
}

/// Engine names to interface names.
String title(String id) => switch (id) {
  'fade_black' => 'Dip to black',
  'fade_white' => 'Dip to white',
  'rgb_split' => 'Colour split',
  'scanlines' => 'Scan lines',
  'posterize' => 'Posterise',
  'edges' => 'Outline',
  'zoom_blur' => 'Rush',
  'dots' => 'Newsprint',
  'words' => 'Word by word',
  'highlight' => 'Highlight each word',
  'speeding' => 'Speeding up',
  'slowing' => 'Slowing down',
  'hold' => 'Stay, then jump',
  'none' => 'None',
  _ when id.isEmpty => id,
  _ => id[0].toUpperCase() + id.substring(1).replaceAll('_', ' '),
};

Widget look(String name) => Image.asset(
  'assets/looks/$name.png',
  fit: BoxFit.cover,
  excludeFromSemantics: true,
);

class Empty extends StatelessWidget {
  const Empty(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 4),
    child: Text(tr(text), style: small.copyWith(height: 1.5, fontSize: 13)),
  );
}

/// True while the user is typing, so single-key shortcuts stay out of the way.
bool get isTyping =>
    FocusManager.instance.primaryFocus?.context
        ?.findAncestorWidgetOfExactType<EditableText>() !=
    null;

bool get primaryModifier =>
    HardwareKeyboard.instance.isControlPressed ||
    HardwareKeyboard.instance.isMetaPressed;

/// Asks for a name. Null if the user changed their mind.
Future<String?> askName(
  BuildContext context,
  String title, {
  required String action,
  required String label,
  String name = '',
}) async {
  final ok = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(tr(title), style: heading),
      content: SizedBox(
        width: 320,
        child: Field(name, (_) {}, label: label, onChanged: (v) => name = v),
      ),
      actions: [
        Btn('Cancel', onTap: () => Navigator.pop(context, false)),
        Btn(action, primary: true, onTap: () => Navigator.pop(context, true)),
      ],
    ),
  );
  name = name.trim();
  return ok == true && name.isNotEmpty ? name : null;
}

/// A labelled switch. Its label works too.
Widget toggle(String label, bool value, ValueChanged<bool> onChanged) =>
    MergeSemantics(
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        excludeFromSemantics: true,
        onTap: () => onChanged(!value),
        child: Row(
          children: [
            Expanded(
              child: Text(tr(label), style: const TextStyle(fontSize: 13)),
            ),
            Switch(
              value: value,
              activeThumbColor: C.onAccent,
              activeTrackColor: C.accent,
              onChanged: onChanged,
            ),
          ],
        ),
      ),
    );

/// How long ago something was, for people: today, yesterday, or in days.
String ago(int seconds) {
  final then = DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  final now = DateTime.now();
  // By the calendar, not by hours; at noon, so that no clock change matters.
  final days = DateTime(
    now.year,
    now.month,
    now.day,
    12,
  ).difference(DateTime(then.year, then.month, then.day, 12)).inDays;
  return days <= 0
      ? 'Today'
      : days == 1
      ? 'Yesterday'
      : '$days days ago';
}

/// Opens [child], usually a [SheetFrame]: from below on a phone, in the middle elsewhere.
Future<T?> showSheet<T>(BuildContext context, Widget child) =>
    showGeneralDialog<T>(
      context: context,
      barrierDismissible: true,
      barrierLabel: tr('Close'),
      barrierColor: const Color(0xB3000000),
      transitionDuration: const Duration(milliseconds: 240),
      pageBuilder: (_, _, _) => child,
      transitionBuilder: (context, a, _, page) {
        final soft = CurvedAnimation(parent: a, curve: Curves.easeOutCubic);
        return isPhone(context)
            ? SlideTransition(
                position: soft.drive(
                  Tween(begin: const Offset(0, 1), end: Offset.zero),
                ),
                child: page,
              )
            : FadeTransition(opacity: soft, child: page);
      },
    );

bool isPhone(BuildContext context) => MediaQuery.sizeOf(context).width < 700;

/// A panel over everything: at the lower edge of a phone, in the middle elsewhere. What is in it
/// scrolls; its title and the [actions] stay.
class SheetFrame extends StatelessWidget {
  const SheetFrame({
    super.key,
    required this.title,
    this.about,
    required this.child,
    this.actions = const [],
    this.closes = true,
  });
  final String title;
  final String? about;
  final Widget child;
  final List<Widget> actions;

  /// Whether there is a cross to close it.
  final bool closes;

  @override
  Widget build(BuildContext context) {
    final phone = isPhone(context);
    final media = MediaQuery.of(context);
    return SafeArea(
      bottom: false,
      child: Padding(
        padding: EdgeInsets.only(top: 24, bottom: media.viewInsets.bottom),
        child: Align(
          alignment: phone ? Alignment.bottomCenter : Alignment.center,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: phone ? 640 : 480),
            child: Material(
              color: C.panel,
              clipBehavior: Clip.antiAlias,
              shape: RoundedRectangleBorder(
                side: const BorderSide(color: C.line),
                borderRadius: phone
                    ? const BorderRadius.vertical(top: Radius.circular(24))
                    : BorderRadius.circular(20),
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Padding(
                    padding: const EdgeInsets.fromLTRB(20, 18, 10, 0),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Padding(
                                padding: const EdgeInsets.only(top: 8),
                                child: Text(
                                  tr(title),
                                  style: heading.copyWith(fontSize: 19),
                                ),
                              ),
                              if (about != null) ...[
                                const SizedBox(height: 6),
                                Text(
                                  tr(about!),
                                  style: small.copyWith(
                                    fontSize: 13,
                                    height: 1.45,
                                  ),
                                ),
                              ],
                            ],
                          ),
                        ),
                        if (closes)
                          IconBtn(
                            'x',
                            'Close',
                            size: 44,
                            color: C.quiet,
                            onTap: () => Navigator.pop(context),
                          ),
                      ],
                    ),
                  ),
                  Flexible(
                    child: SingleChildScrollView(
                      padding: const EdgeInsets.fromLTRB(20, 18, 20, 20),
                      child: child,
                    ),
                  ),
                  if (actions.isNotEmpty)
                    Container(
                      decoration: const BoxDecoration(
                        border: Border(top: BorderSide(color: C.line)),
                      ),
                      padding: const EdgeInsets.fromLTRB(20, 12, 20, 12),
                      child: Row(
                        spacing: 10,
                        children: [for (final a in actions) Expanded(child: a)],
                      ),
                    ),
                  SizedBox(height: phone ? media.padding.bottom : 0),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// An icon on a tinted ground.
class IconTile extends StatelessWidget {
  const IconTile(this.icon, {super.key, this.color = C.accent, this.size = 42});
  final String icon;
  final Color color;
  final double size;
  @override
  Widget build(BuildContext context) => Container(
    width: size,
    height: size,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      color: color.withValues(alpha: 0.13),
      borderRadius: BorderRadius.circular(size * 0.28),
    ),
    child: Ico(icon, size: size * 0.48, color: color),
  );
}

/// A line of a list: an icon, what it is, what that means, and a way on.
class ListRow extends StatelessWidget {
  const ListRow({
    super.key,
    required this.icon,
    required this.title,
    this.about,
    required this.onTap,
    this.color = C.accent,
    this.end = const Ico('go', size: 16, color: C.quiet),
  });
  final String icon, title;
  final String? about;
  final VoidCallback? onTap;
  final Color color;
  final Widget end;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    enabled: onTap != null,
    child: Opacity(
      opacity: onTap == null ? 0.45 : 1,
      child: Material(
        type: MaterialType.transparency,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
            child: Row(
              children: [
                IconTile(icon, color: color),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        tr(title),
                        style: const TextStyle(
                          fontSize: 14.5,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      if (about != null) ...[
                        const SizedBox(height: 3),
                        Text(tr(about!), style: small.copyWith(height: 1.35)),
                      ],
                    ],
                  ),
                ),
                const SizedBox(width: 10),
                end,
              ],
            ),
          ),
        ),
      ),
    ),
  );
}

/// Lines that belong together, on one ground.
class RowGroup extends StatelessWidget {
  const RowGroup(
    this.rows, {
    super.key,
    this.color = C.panel,
    this.indent = 70,
  });

  /// Where the lines between begin.
  final double indent;
  final List<Widget> rows;
  final Color color;
  @override
  Widget build(BuildContext context) => Material(
    color: color,
    clipBehavior: Clip.antiAlias,
    shape: RoundedRectangleBorder(
      side: const BorderSide(color: C.line),
      borderRadius: BorderRadius.circular(16),
    ),
    child: Column(
      children: [
        for (final (i, r) in rows.indexed) ...[
          if (i > 0) Divider(height: 1, indent: indent, color: C.line),
          r,
        ],
      ],
    ),
  );
}

/// Says why there is nothing here yet, and what to do about it.
class EmptyState extends StatelessWidget {
  const EmptyState(this.icon, this.title, this.about, {super.key, this.action});
  final String icon, title, about;
  final Widget? action;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 24, horizontal: 16),
    child: Column(
      children: [
        IconTile(icon, size: 56),
        const SizedBox(height: 14),
        Text(tr(title), textAlign: TextAlign.center, style: heading),
        const SizedBox(height: 6),
        Text(
          tr(about),
          textAlign: TextAlign.center,
          style: small.copyWith(fontSize: 13, height: 1.5),
        ),
        if (action != null) ...[const SizedBox(height: 16), action!],
      ],
    ),
  );
}

import type { TextStyle } from '@clipcraft/project-schema';
import { validateText, validateTextStyle } from '@clipcraft/project-schema';
import { fontFamily, checkQualifiedText } from '@clipcraft/media-engine';
type TextContext = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
export function layoutText(context: TextContext, text: string, style: TextStyle) {
  validateText(text);
  validateTextStyle(style);
  checkQualifiedText(text);
  context.font = `${style.fontSize}px "${fontFamily(style.fontId)}"`;
  const limit = style.boxWidth - style.outlineWidth * 2;
  const lines: string[] = [];
  for (const paragraph of text.split('\n')) {
    let line = '';
    // Code-point wrapping preserves spaces and text exactly; complex shaping is not enabled.
    for (const c of paragraph) {
      if (context.measureText(c).width > limit)
        throw new Error('Text box is too narrow for this glyph.');
      if (line && context.measureText(line + c).width > limit) {
        lines.push(line);
        line = '';
      }
      line += c;
    }
    lines.push(line);
  }
  const lineHeight = style.fontSize * 1.4;
  if (lines.length > 16 || lines.length * lineHeight + style.outlineWidth * 2 > style.boxHeight)
    throw new Error('Text exceeds its box/16 lines. Enlarge the box or reduce font size.');
  return { lines, lineHeight };
}
export function drawText(
  context: TextContext,
  width: number,
  height: number,
  text: string,
  style: TextStyle,
) {
  const { lines, lineHeight } = layoutText(context, text, style);
  const left = (width - style.boxWidth) / 2,
    top = (height - style.boxHeight) / 2;
  context.save();
  try {
    context.textBaseline = 'top';
    context.textAlign = style.align;
    if (style.background) {
      context.fillStyle = style.background;
      context.fillRect(left, top, style.boxWidth, style.boxHeight);
    }
    context.fillStyle = style.fill;
    context.strokeStyle = style.outlineColor;
    context.lineWidth = style.outlineWidth * 2;
    context.lineJoin = 'round';
    const x =
      style.align === 'left'
        ? left + style.outlineWidth
        : style.align === 'right'
          ? left + style.boxWidth - style.outlineWidth
          : width / 2;
    for (const [i, line] of lines.entries()) {
      const y = top + style.outlineWidth + i * lineHeight;
      if (style.outlineWidth) context.strokeText(line, x, y);
      context.fillText(line, x, y);
    }
  } finally {
    context.restore();
  }
}

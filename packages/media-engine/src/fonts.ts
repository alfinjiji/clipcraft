import { BUNDLED_FONTS } from '@clipcraft/project-schema';
import type { FontId } from '@clipcraft/project-schema';
export interface FontSetPort {
  add(face: FontFace): void;
  delete(face: FontFace): boolean;
}
export const fontFamily = (id: FontId) => `ClipCraft-${id}`;
/** Qualification deliberately limits shaping; unsupported glyphs never use a system fallback. */
export function checkQualifiedText(text: string) {
  for (const c of text) {
    const n = c.codePointAt(0)!;
    if (
      c !== '\n' &&
      !(n >= 32 && n <= 126) &&
      !(n >= 160 && n <= 255) &&
      ![8211, 8212, 8216, 8217, 8220, 8221, 8226, 8230].includes(n)
    )
      throw new Error(
        `Unqualified text character U+${n.toString(16).toUpperCase()}. This release supports Latin/Latin-1 and common punctuation.`,
      );
  }
}
function glyphPresent(bytes: ArrayBuffer, code: number): boolean {
  const view = new DataView(bytes),
    count = view.getUint16(4);
  for (let i = 0; i < count; i++) {
    const table = 12 + i * 16;
    if (view.getUint32(table) !== 0x636d6170) continue;
    const base = view.getUint32(table + 8),
      subtables = view.getUint16(base + 2);
    for (let j = 0; j < subtables; j++) {
      const sub = base + view.getUint32(base + 4 + j * 8 + 4);
      if (view.getUint16(sub) !== 4) continue;
      const length = view.getUint16(sub + 2),
        segments = view.getUint16(sub + 6) / 2;
      for (let k = 0; k < segments; k++) {
        const end = view.getUint16(sub + 14 + k * 2),
          start = view.getUint16(sub + 16 + segments * 2 + k * 2);
        if (code < start || code > end) continue;
        const delta = view.getInt16(sub + 16 + segments * 4 + k * 2),
          address = sub + 16 + segments * 6 + k * 2,
          offset = view.getUint16(address);
        if (!offset) return ((code + delta) & 65535) !== 0;
        const target = address + offset + (code - start) * 2;
        if (target + 2 > sub + length) return false;
        const glyph = view.getUint16(target);
        return glyph !== 0 && ((glyph + delta) & 65535) !== 0;
      }
    }
  }
  return false;
}
export class BundledFonts {
  private faces = new Map<FontId, { face: FontFace; bytes: ArrayBuffer }>();
  constructor(
    private readonly urls: Record<FontId, string>,
    private readonly set: FontSetPort,
  ) {}
  async prepare(id: FontId, text: string) {
    checkQualifiedText(text);
    let value = this.faces.get(id);
    if (!value) {
      const url = new URL(this.urls[id], location.href);
      if (url.origin !== location.origin) throw new Error('Remote fonts are forbidden.');
      const response = await fetch(url, { credentials: 'omit', redirect: 'error' });
      if (!response.ok)
        throw new Error(`Missing bundled font ${id}. Reload the application assets.`);
      const bytes = await response.arrayBuffer();
      if (bytes.byteLength > 1024 ** 2) throw new Error('Bundled font exceeds byte budget.');
      const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (v) =>
        v.toString(16).padStart(2, '0'),
      ).join('');
      if (hash !== BUNDLED_FONTS[id])
        throw new Error(`Bundled font ${id} failed identity verification.`);
      const face = await new FontFace(fontFamily(id), bytes).load();
      this.set.add(face);
      value = { face, bytes };
      this.faces.set(id, value);
    }
    for (const c of text)
      if (c !== '\n' && !glyphPresent(value.bytes, c.codePointAt(0)!))
        throw new Error(`Missing glyph in ${id}. Edit the title/caption.`);
  }
  dispose() {
    for (const { face } of this.faces.values()) this.set.delete(face);
    this.faces.clear();
  }
  get count() {
    return this.faces.size;
  }
}

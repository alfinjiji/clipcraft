import { it, expect } from 'vitest';
import { defaultTextStyle } from '@clipcraft/project-schema';
import { layoutText } from './text';
const context = {
  font: '',
  measureText: (text: string) => ({ width: Array.from(text).length * 10 }),
} as unknown as CanvasRenderingContext2D;
it('shared wrapping preserves code points/line breaks and rejects overflow without truncation', () => {
  const style = { ...defaultTextStyle(), fontSize: 20, boxWidth: 40, boxHeight: 140 };
  expect(layoutText(context, 'Café ok\nNext', style).lines).toEqual(['Café', ' ok', 'Next']);
  expect(() => layoutText(context, 'hello', { ...style, boxHeight: 32 })).toThrow('box');
  expect(() => layoutText(context, '😀', style)).toThrow('Unqualified');
});

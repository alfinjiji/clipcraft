import { it, expect } from 'vitest';
import { normalizeProjectName } from './index';
it('bounds session names and supplies a nonempty default', () => {
  expect(normalizeProjectName(' x ')).toBe('x');
  expect(normalizeProjectName('')).toBe('Untitled project');
  expect(normalizeProjectName('a'.repeat(200))).toHaveLength(120);
});

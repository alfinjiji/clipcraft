import { it, expect } from 'vitest';
import { rasterMetadata, checkImageSize } from './images';
import { checkQualifiedText } from './fonts';
it('raster header bounds are enforced before native decode and animated/profile PNG is blocked', () => {
  const bytes = new Uint8Array(45),
    v = new DataView(bytes.buffer);
  bytes.set([137, 80, 78, 71, 13, 10, 26, 10]);
  v.setUint32(8, 13);
  bytes.set([73, 72, 68, 82], 12);
  v.setUint32(16, 100);
  v.setUint32(20, 50);
  bytes[24] = 8;
  bytes[25] = 6;
  bytes.set([73, 69, 78, 68], 37);
  expect(rasterMetadata(bytes)).toEqual({ format: 'png', width: 100, height: 50 });
  v.setUint32(16, 10000);
  expect(() => rasterMetadata(bytes)).toThrow('8192');
  v.setUint32(16, 100);
  bytes.set([97, 99, 84, 76], 37);
  expect(() => rasterMetadata(bytes)).toThrow('Animated');
  expect(() => checkImageSize(8192, 8192)).toThrow('16 megapixels');
  expect(() => rasterMetadata(new Uint8Array([1, 2, 3]))).toThrow('PNG or JPEG');
});
it('unqualified shaping and emoji produce actionable errors, never silent fallback', () => {
  expect(() => checkQualifiedText('Café — “Hello”\nNext')).not.toThrow();
  expect(() => checkQualifiedText('hello 😀')).toThrow('U+1F600');
  expect(() => checkQualifiedText('مرحبا')).toThrow('Unqualified');
});

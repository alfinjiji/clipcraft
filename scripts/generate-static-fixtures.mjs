import { Buffer } from 'node:buffer';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { deflateSync } from 'node:zlib';
import { writeFile, readFile, mkdtemp, rm } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
function crc(bytes) {
  let value = 0xffffffff;
  for (const byte of bytes) {
    value ^= byte;
    for (let i = 0; i < 8; i++) value = (value >>> 1) ^ (value & 1 ? 0xedb88320 : 0);
  }
  return (value ^ 0xffffffff) >>> 0;
}
function chunk(tag, data) {
  const name = Buffer.from(tag),
    out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length);
  name.copy(out, 4);
  data.copy(out, 8);
  out.writeUInt32BE(crc(Buffer.concat([name, data])), 8 + data.length);
  return out;
}
const header = Buffer.alloc(13);
header.writeUInt32BE(160);
header.writeUInt32BE(90, 4);
header[8] = 8;
header[9] = 6;
const rgba = Buffer.alloc(90 * (1 + 160 * 4));
for (let y = 0; y < 90; y++)
  for (let x = 0; x < 160; x++) {
    const offset = y * (1 + 160 * 4) + 1 + x * 4;
    rgba[offset] = x < 80 ? 240 : 20;
    rgba[offset + 1] = x < 80 ? 20 : 220;
    rgba[offset + 2] = 20;
    rgba[offset + 3] = x < 20 || y < 10 ? 0 : 128;
  }
await writeFile(
  'tests/fixtures/overlay-alpha.png',
  Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(rgba)),
    chunk('IEND', Buffer.alloc(0)),
  ]),
);
const directory = await mkdtemp(join(tmpdir(), 'clipcraft-static-fixture-'));
const path = join(directory, 'owned.jpg');
execFileSync(process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg', [
  '-y',
  '-v',
  'error',
  '-f',
  'lavfi',
  '-i',
  'color=c=red:s=80x40',
  '-vf',
  'drawbox=x=40:y=0:w=40:h=40:color=blue:t=fill',
  '-frames:v',
  '1',
  '-threads',
  '1',
  '-q:v',
  '2',
  path,
]);
const jpeg = await readFile(path),
  exif = Buffer.alloc(32);
exif.write('Exif\0\0');
exif.write('II', 6);
exif.writeUInt16LE(42, 8);
exif.writeUInt32LE(8, 10);
exif.writeUInt16LE(1, 14);
exif.writeUInt16LE(0x112, 16);
exif.writeUInt16LE(3, 18);
exif.writeUInt32LE(1, 20);
exif.writeUInt16LE(6, 24);
const app = Buffer.alloc(4);
app[0] = 255;
app[1] = 225;
app.writeUInt16BE(exif.length + 2, 2);
await writeFile(
  'tests/fixtures/oriented.jpg',
  Buffer.concat([jpeg.subarray(0, 2), app, exif, jpeg.subarray(2)]),
);
await writeFile(
  'tests/fixtures/manual-captions.srt',
  '1\n00:00:00,500 --> 00:00:01,500\nCafé caption\n\n2\n00:00:01,500 --> 00:00:03,000\nSecond line\n',
);
await rm(directory, { recursive: true, force: true });
console.log('Generated owned static image/caption fixtures.');

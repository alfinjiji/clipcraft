import { spawnSync } from 'node:child_process';
import { readFile, writeFile, truncate, mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { Buffer } from 'node:buffer';
const ffmpeg = process.env.CLIPCRAFT_FFMPEG || 'ffmpeg';
const run = (args) => {
  const result = spawnSync(ffmpeg, ['-hide_banner', '-loglevel', 'error', '-y', ...args], {
    stdio: 'inherit',
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error('Fixture generation failed.');
};
run([
  '-i',
  'tests/fixtures/colors-avc.mp4',
  '-c:v',
  'copy',
  '-bsf:v',
  'h264_metadata=colour_primaries=5:transfer_characteristics=6:matrix_coefficients=5',
  '-movflags',
  '+faststart',
  'tests/fixtures/pal-sdr-avc.mp4',
]);
run([
  '-i',
  'tests/fixtures/colors-avc.mp4',
  '-i',
  'tests/fixtures/stereo-48000.wav',
  '-map',
  '0:v',
  '-map',
  '1:a',
  '-c:v',
  'copy',
  '-c:a',
  'aac',
  '-b:a',
  '128k',
  '-movflags',
  '+faststart',
  '-shortest',
  'tests/fixtures/av-h264-aac.mp4',
]);
run([
  '-i',
  'tests/fixtures/stereo-48000.wav',
  '-c:a',
  'libmp3lame',
  '-b:a',
  '128k',
  'tests/fixtures/tone.mp3',
]);
run([
  '-i',
  'tests/fixtures/colors-avc.mp4',
  '-i',
  'tests/fixtures/stereo-48000.wav',
  '-map',
  '0:v',
  '-map',
  '1:a',
  '-c:v',
  'copy',
  '-c:a',
  'alac',
  '-shortest',
  'tests/fixtures/av-h264-alac.mp4',
]);
run([
  '-f',
  'lavfi',
  '-i',
  'color=c=red:size=3840x2160:rate=30:duration=1',
  '-c:v',
  'libx264',
  '-preset',
  'ultrafast',
  '-threads',
  '2',
  '-pix_fmt',
  'yuv420p',
  '-movflags',
  '+faststart',
  'tests/fixtures/red-4k.mp4',
]);
run([
  '-f',
  'lavfi',
  '-i',
  'color=c=blue:size=160x90:rate=1:duration=601',
  '-c:v',
  'libx264',
  '-preset',
  'ultrafast',
  '-threads',
  '2',
  '-pix_fmt',
  'yuv420p',
  '-movflags',
  '+faststart',
  'tests/fixtures/long-601s.mp4',
]);
const directory = process.env.CLIPCRAFT_LARGE_FIXTURES || '/tmp/clipcraft-large-fixtures';
await mkdir(directory, { recursive: true });
run([
  '-f',
  'lavfi',
  '-i',
  'testsrc2=size=1280x720:rate=30:duration=12',
  '-c:v',
  'libx264',
  '-preset',
  'ultrafast',
  '-crf',
  '10',
  '-threads',
  '2',
  '-pix_fmt',
  'yuv420p',
  '-movflags',
  '+faststart',
  resolve(directory, 'large-real.mp4'),
]);
// A legal free box exercises byte I/O at 2 GiB without pretending to qualify two hours of camera decoding.
const original = await readFile('tests/fixtures/colors-avc.mp4');
const total = 2 * 1024 ** 3;
const free = Buffer.alloc(8);
free.writeUInt32BE(total - original.length);
free.write('free', 4);
const path = resolve(directory, 'io-2gib.mp4');
await writeFile(path, Buffer.concat([original, free]));
await truncate(path, total);
console.log(
  `Owned compatibility fixtures generated; large encoded/padded I/O fixtures are outside Git: ${directory}`,
);

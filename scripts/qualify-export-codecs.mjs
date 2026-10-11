import { Buffer } from 'node:buffer';
import { chromium } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
const browser = await chromium.launch({
  channel: 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
});
const destination = process.env.CLIPCRAFT_CODEC_OUTPUTS ?? '/tmp/clipcraft-m4-codecs';
await mkdir(destination, { recursive: true });
try {
  const page = await browser.newPage();
  await page.goto(
    `${process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4573'}/qualification.html`,
  );
  const report = await page.evaluate(async () => {
    const { qualifyExportCodecs } = await import('/qualification/export-codecs.ts');
    const report = await qualifyExportCodecs();
    for (const result of report.results)
      for (const output of result.outputs) output.bytes = Array.from(new Uint8Array(output.bytes));
    return report;
  });
  for (const result of report.results)
    for (const output of result.outputs) {
      const file = `${destination}/${result.codec}-${result.resolution}-${result.shape}-${output.audio ? 'audio' : 'silent'}.${result.codec === 'avc' ? 'mp4' : 'webm'}`;
      const data = Buffer.from(output.bytes);
      delete output.bytes;
      output.byteLength = data.length;
      await writeFile(file, data);
      const env = process.env;
      const probe = spawnSync(
        process.env.CLIPCRAFT_FFPROBE ?? 'ffprobe',
        ['-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', file],
        { env, encoding: 'utf8' },
      );
      if (probe.status !== 0) throw new Error(probe.stderr);
      output.independentProbe = JSON.parse(probe.stdout);
      delete output.independentProbe.format.filename;
      const decode = spawnSync(
        process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
        ['-v', 'error', '-i', file, '-f', 'null', '-'],
        { env, encoding: 'utf8' },
      );
      output.independentDecode = { exitCode: decode.status, stderr: decode.stderr };
      const video = output.independentProbe.streams.find((s) => s.codec_type === 'video');
      if (
        decode.status !== 0 ||
        Number(video.nb_read_frames) !== 30 ||
        video.width !== result.width ||
        video.height !== result.height ||
        output.independentProbe.streams.some((s) => s.codec_type === 'audio') !== output.audio
      )
        throw new Error(`Invalid output: ${file}`);
    }
  report.environment = {
    browser: browser.version(),
    headed: process.env.CLIPCRAFT_HEADED === '1',
    revision: spawnSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).stdout.trim(),
    ffmpeg: spawnSync(process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg', ['-version'], {
      env: process.env,
      encoding: 'utf8',
    }).stdout.split('\n')[0],
  };
  await writeFile(
    process.env.CLIPCRAFT_CODEC_REPORT ?? '/tmp/clipcraft-m4-codecs.json',
    JSON.stringify(report, null, 2) + '\n',
  );
  console.log(
    JSON.stringify(
      report.results.map(
        ({ codec, resolution, shape, videoSupported, audioSupported, error, outputs }) => ({
          codec,
          resolution,
          shape,
          videoSupported,
          audioSupported,
          error,
          outputs: outputs.map((o) => ({
            audio: o.audio,
            bytes: o.byteLength,
            decode: o.independentDecode.exitCode,
          })),
        }),
      ),
      null,
      2,
    ),
  );
} finally {
  await browser.close();
}

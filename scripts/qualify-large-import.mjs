import { chromium, expect } from '@playwright/test';
import { mkdtemp, rm, writeFile, stat } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { basename, resolve } from 'node:path';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
import { setInterval, clearInterval } from 'node:timers';
const paths = process.argv.slice(2).map((path) => resolve(path));
if (!paths.length)
  throw new Error('Pass real media paths, including a generated 2 GiB I/O fixture.');
const profile = await mkdtemp(resolve(os.tmpdir(), 'clipcraft-large-profile-'));
const context = await chromium.launchPersistentContext(profile, {
  channel: process.env.PLAYWRIGHT_CHANNEL || 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
  viewport: { width: 1440, height: 900 },
});
const report = {
  browser: context.browser().version(),
  platform: os.platform(),
  cpu: os.cpus()[0]?.model,
  ramGiB: os.totalmem() / 1024 ** 3,
  files: [],
  peakChromeAggregateRssBytes: 0,
  baselineChromeAggregateRssBytes: 0,
};
const sampleRss = () => {
  const rows = execFileSync('ps', ['-eo', 'pid,ppid,rss,args'], { encoding: 'utf8' })
    .split('\n')
    .flatMap((line) => {
      const match = line.match(/^\s*(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/);
      return match
        ? [{ pid: +match[1], parent: +match[2], rss: +match[3] * 1024, command: match[4] }]
        : [];
    });
  const included = new Set(
    rows.filter((row) => row.command.includes(`--user-data-dir=${profile}`)).map((row) => row.pid),
  );
  for (let n = 0; n < 8; n++)
    for (const row of rows) if (included.has(row.parent)) included.add(row.pid);
  const bytes = rows.filter((row) => included.has(row.pid)).reduce((sum, row) => sum + row.rss, 0);
  report.peakChromeAggregateRssBytes = Math.max(report.peakChromeAggregateRssBytes, bytes);
  return bytes;
};
const sampler = setInterval(sampleRss, 250);
try {
  const page = await context.newPage();
  await page.addInitScript(() => {
    globalThis.clipcraftReadAudit = {
      maxReadBytes: 0,
      totalReadBytes: 0,
      created: 0,
      terminated: 0,
    };
    const Native = globalThis.Worker;
    globalThis.Worker = class extends Native {
      constructor(url, options) {
        const source = `const pending=[]; const queue=e=>{pending.push(e.data);e.stopImmediatePropagation()}; self.addEventListener('message',queue); const native=Blob.prototype.arrayBuffer; Blob.prototype.arrayBuffer=function(){ if(this.size>1048576) throw new Error('Unbounded JS byte read: '+this.size); self.postMessage({clipcraftReadAudit:this.size}); return native.call(this); }; await import(${JSON.stringify(new URL(String(url), globalThis.location.href).href)}); self.removeEventListener('message',queue); for(const data of pending)self.dispatchEvent(new MessageEvent('message',{data}));`;
        const wrapper = URL.createObjectURL(
          new globalThis.Blob([source], { type: 'text/javascript' }),
        );
        super(wrapper, options);
        this.wrapper = wrapper;
        this.ended = false;
        globalThis.clipcraftReadAudit.created++;
        this.addEventListener('message', (event) => {
          if (!event.data.clipcraftReadAudit) return;
          event.stopImmediatePropagation();
          globalThis.clipcraftReadAudit.maxReadBytes = Math.max(
            globalThis.clipcraftReadAudit.maxReadBytes,
            event.data.clipcraftReadAudit,
          );
          globalThis.clipcraftReadAudit.totalReadBytes += event.data.clipcraftReadAudit;
        });
      }
      terminate() {
        if (!this.ended) {
          this.ended = true;
          globalThis.clipcraftReadAudit.terminated++;
          URL.revokeObjectURL(this.wrapper);
        }
        super.terminate();
      }
    };
  });
  await page.goto(process.env.CLIPCRAFT_BASE_URL || 'http://127.0.0.1:4373');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  report.baselineChromeAggregateRssBytes = sampleRss();
  const cdp = await context.newCDPSession(page);
  for (const path of paths) {
    const bytes = (await stat(path)).size;
    const reference = createHash('sha256');
    for await (const chunk of createReadStream(path)) reference.update(chunk);
    const expectedHash = reference.digest('hex');
    const start = performance.now(),
      name = basename(path);
    console.log(`Importing ${name}: ${bytes} bytes`);
    await page.getByLabel('Choose media file').setInputFiles(path);
    await expect(page.getByRole('button', { name: `Add ${name} at playhead` })).toBeVisible({
      timeout: 240000,
    });
    const importedMs = performance.now() - start;
    console.log(`Verified import: ${name}, ${Math.round(importedMs)} ms`);
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
    const snapshot = await page.evaluate(async () => {
      const db = await new Promise((resolve) => {
        const r = globalThis.indexedDB.open('clipcraft-v1');
        r.onsuccess = () => resolve(r.result);
      });
      const row = await new Promise((resolve) => {
        const r = db
          .transaction('projects')
          .objectStore('projects')
          .get(globalThis.sessionStorage.getItem('clipcraft-active-project'));
        r.onsuccess = () => resolve(r.result);
      });
      db.close();
      return JSON.parse(row.current);
    });
    const asset = snapshot.assets.find((asset) => asset.name === name);
    expect(asset.hash).toBe(expectedHash);
    expect(asset.byteLength).toBe(bytes);
    const audit = await page.evaluate(() => globalThis.clipcraftReadAudit);
    expect(audit.maxReadBytes).toBeLessThanOrEqual(1048576);
    const storage = await page.evaluate(() => globalThis.navigator.storage.estimate());
    await cdp.send('HeapProfiler.collectGarbage');
    const heap = await cdp.send('Runtime.getHeapUsage');
    await page.reload();
    await expect(page.getByRole('button', { name: `Add ${name} at playhead` })).toBeVisible();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    const seekMs = [];
    for (const frame of [0, 30, 60, 1, 59, 89]) {
      await page.getByLabel('Seek frame').fill(String(frame));
      await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
        'data-frame',
        String(frame),
      );
      seekMs.push(
        JSON.parse(await page.getByTestId('preview-diagnostics').textContent()).lastSeekMs,
      );
    }
    report.files.push({
      name,
      bytes,
      expectedHash,
      importMs: importedMs,
      storage,
      mainRendererHeapBytesAfterGc: heap.usedSize,
      audit,
      seeksMs: seekMs,
      diagnostics: JSON.parse(await page.getByTestId('preview-diagnostics').textContent()),
      ioPaddingFixture: name.includes('2gib'),
    });
    await page.locator('.project-menu summary').click();
    await page.getByRole('button', { name: 'New project', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText(
      'Empty timeline',
    );
    await expect
      .poll(async () =>
        page.evaluate(
          () => globalThis.clipcraftReadAudit.created - globalThis.clipcraftReadAudit.terminated,
        ),
      )
      .toBe(0);
    report.files.at(-1).cleanupAfterProjectSwitch = await page.evaluate(
      () => globalThis.clipcraftReadAudit,
    );
  }
  report.measurementLimits =
    '2 GiB fixture is original three-second H.264 plus a legal free box: validates streamed hash/write/verification/reopen/seek I/O, not 2 GiB of compressed camera footage. RSS samples sum Chrome processes every 250 ms, including shared-page double counting and browser overhead; not private memory or a continuous maximum. Main heap excludes workers/native/GPU. No universal camera/4K/long-project FPS guarantee.';
  await writeFile(
    process.env.CLIPCRAFT_LARGE_REPORT || 'docs/implementation/MILESTONE_3_1_LARGE_IMPORT.json',
    JSON.stringify(report, null, 2) + '\n',
  );
  console.log(JSON.stringify(report, null, 2));
} finally {
  clearInterval(sampler);
  await context.close();
  await rm(profile, { recursive: true, force: true });
}

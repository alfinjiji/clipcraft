import { chromium } from '@playwright/test';
import { resolve, basename } from 'node:path';
import { writeFile } from 'node:fs/promises';
const browser = await chromium.launch({ channel: process.env.PLAYWRIGHT_CHANNEL || 'chrome' });
try {
  const page = await browser.newPage();
  await page.goto(
    `${process.env.CLIPCRAFT_BASE_URL || 'http://127.0.0.1:4373'}/qualification.html`,
  );
  await page.waitForFunction(() => !!globalThis.clipcraftMediaLab);
  await page.evaluate(() => {
    const input = globalThis.document.createElement('input');
    input.type = 'file';
    input.id = 'diagnosis-file';
    globalThis.document.body.append(input);
  });
  const names = process.argv.slice(2);
  const results = { browser: browser.version(), files: [] };
  for (const path of names) {
    await page.locator('#diagnosis-file').setInputFiles(resolve(path));
    const result = await page.evaluate(() =>
      globalThis.clipcraftMediaLab.diagnoseImport(
        globalThis.document.querySelector('#diagnosis-file').files[0],
      ),
    );
    results.files.push({ name: basename(path), ...result });
  }
  await writeFile(
    process.env.CLIPCRAFT_DIAGNOSIS_OUTPUT || '/tmp/clipcraft-import-diagnosis.json',
    JSON.stringify(results, null, 2) + '\n',
  );
  console.log(JSON.stringify(results, null, 2));
} finally {
  await browser.close();
}

import { chromium, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { writeFile, unlink, open } from 'node:fs/promises';

const name = `devex-probe-${randomUUID()}.js`;
const path = `apps/web/src/${name}`;
let created = false;
let browser;
try {
  const module = (value) =>
    `export const value = '${value}';\nglobalThis.__clipcraftDevexProbe = value;\nif (import.meta.hot) import.meta.hot.accept();\n`;
  const probe = await open(path, 'wx');
  created = true;
  try {
    await probe.writeFile(module('before'));
  } finally {
    await probe.close();
  }
  browser = await chromium.launch({
    ...(process.env.PLAYWRIGHT_CHANNEL ? { channel: process.env.PLAYWRIGHT_CHANNEL } : {}),
  });
  const page = await browser.newPage();
  await page.goto(`${process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:5173'}/#workspace`);
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue('Untitled project');
  await expect(page.getByRole('button', { name: 'Export video' })).toBeDisabled();
  await page.evaluate(async (name) => {
    await import(`/src/${name}`);
  }, name);
  await expect.poll(() => page.evaluate(() => globalThis.__clipcraftDevexProbe)).toBe('before');
  await writeFile(path, module('after'));
  await expect
    .poll(() => page.evaluate(() => globalThis.__clipcraftDevexProbe), { timeout: 10000 })
    .toBe('after');
  const capabilities = await page.evaluate(() => ({
    secureContext: globalThis.isSecureContext,
    opfs: Boolean(globalThis.navigator.storage?.getDirectory),
  }));
  expect(capabilities).toEqual({ secureContext: true, opfs: true });
  console.log(
    JSON.stringify({ browser: browser.version(), healthyEditor: true, hmr: true, ...capabilities }),
  );
} finally {
  try {
    await browser?.close();
  } finally {
    if (created) await unlink(path);
  }
}

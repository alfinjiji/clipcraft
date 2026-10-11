import { test, expect } from '@playwright/test';

test('starts with honest empty regions and supports persistent naming and tools', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('/');
  await expect(page).toHaveTitle('ClipCraft — Editor');
  await expect(page.getByRole('region', { name: 'Video preview' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Timeline' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Export video' })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeDisabled();
  const name = page.getByRole('textbox', { name: 'Project name' });
  await name.fill('Weekend film');
  await name.press('Enter');
  await expect(name).toHaveValue('Weekend film');
  await name.fill('discard');
  await name.press('Escape');
  await name.press('Tab');
  await expect(name).toHaveValue('Weekend film');
  await expect(page.getByRole('status', { name: 'Save status' })).toContainText('Saved locally');
  for (const tool of ['Audio', 'Text', 'Captions', 'Transitions', 'Effects', 'Filters', 'Media']) {
    await page.getByRole('tab', { name: tool, exact: true }).click();
    await expect(page.getByRole('tabpanel', { name: tool, exact: true })).toBeVisible();
  }
  await expect(page.getByRole('status', { name: 'Save status' })).toContainText('Saved locally');
  await page.reload();
  await expect(name).toHaveValue('Weekend film');
  expect(errors).toEqual([]);
});

test('keyboard focus and separators resize without changing project content', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  await page.keyboard.press('Tab');
  await expect(page.getByRole('link', { name: 'Skip to editor workspace' })).toBeFocused();
  await page.getByRole('tab', { name: 'Media', exact: true }).focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('tab', { name: 'Audio', exact: true })).toBeFocused();
  const handle = page.getByRole('separator', { name: 'Resize media panel' });
  await handle.focus();
  await page.keyboard.press('ArrowRight');
  await expect(handle).toHaveAttribute('aria-valuenow', '268');
  const box = await handle.boundingBox();
  if (!box) throw new Error('Missing resize handle geometry.');
  await page.mouse.move(box.x + box.width / 2, box.y + 100);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 30, box.y + 100);
  await page.mouse.up();
  await expect(handle).toHaveAttribute('aria-valuenow', '298');
  await page.getByRole('button', { name: 'Reset layout' }).click();
  await expect(handle).toHaveAttribute('aria-valuenow', '258');
  await page.getByRole('button', { name: 'Toggle properties panel' }).click();
  await expect(page.getByRole('complementary', { name: 'Properties' })).toBeHidden();
  await page.getByRole('button', { name: 'Toggle properties panel' }).click();
  await expect(page.getByRole('complementary', { name: 'Properties' })).toBeVisible();
});

test('preview ratio, preview sizing, and timeline zoom change actual view geometry', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  const frame = page.getByTestId('preview-frame');
  for (const [ratio, expected] of [
    ['16:9', 16 / 9],
    ['9:16', 9 / 16],
    ['1:1', 1],
  ] as const) {
    await page.getByLabel('Preview aspect ratio').selectOption(ratio);
    const box = await frame.boundingBox();
    if (!box) throw new Error('Missing frame.');
    expect(box.width / box.height).toBeCloseTo(expected, 1);
  }
  await page.getByLabel('Preview aspect ratio').selectOption('16:9');
  const full = await frame.boundingBox();
  await page.getByLabel('Preview size').selectOption('50');
  const half = await frame.boundingBox();
  if (!full || !half) throw new Error('Missing preview.');
  expect(half.width).toBeLessThan(full.width * 0.55);
  await page.getByRole('button', { name: 'Zoom in timeline' }).click();
  await expect(page.getByRole('slider', { name: 'Timeline zoom' })).toHaveValue('110');
  const before = await page.getByTestId('timeline-guide').boundingBox();
  await page.getByRole('button', { name: 'Zoom out timeline' }).click();
  await page.getByRole('button', { name: 'Zoom out timeline' }).click();
  const after = await page.getByTestId('timeline-guide').boundingBox();
  if (!before || !after) throw new Error('Missing timeline guide.');
  expect(after.width).toBeLessThan(before.width);
});

for (const width of [1440, 1024, 768, 390]) {
  test(`responsive workspace stays reachable without page overflow at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto('/');
    await expect(page.getByRole('region', { name: 'Video preview' })).toBeVisible();
    await expect(page.getByRole('region', { name: 'Timeline' })).toBeVisible();
    await expect(page.getByRole('tablist', { name: 'Tool library' })).toHaveAttribute(
      'aria-orientation',
      width <= 760 ? 'horizontal' : 'vertical',
    );
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
    ).toBe(true);
    await page.getByRole('tab', { name: 'Filters', exact: true }).click();
    await expect(page.getByRole('tabpanel', { name: 'Filters', exact: true })).toBeVisible();
  });
}

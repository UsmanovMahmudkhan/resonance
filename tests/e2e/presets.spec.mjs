import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';

test('presets save locally, export, import, and open from a share link', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const library = page.getByRole('combobox', { name: 'Preset library' });
  await expect(library.locator('option')).toHaveCount(28);
  await library.selectOption({ label: 'Fractal Bloom · Carbon Lace' });
  await expect(page.locator('#scene-name')).toHaveText('Fractal Bloom');
  await expect(page.getByRole('combobox', { name: 'Fractal form' })).toHaveValue('1');
  await library.selectOption({ label: 'Aurora · Polar Veil' });
  await expect(page.locator('#scene-name')).toHaveText('Aurora');
  await page.getByRole('textbox', { name: 'Preset name' }).fill('Midnight test');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(library.locator('option:checked')).toHaveText('Saved · Midnight test');

  await page.reload();
  await library.selectOption({ label: 'Saved · Midnight test' });
  await expect(page.locator('#scene-name')).toHaveText('Aurora');
  await page.getByText('More preset actions').click();
  const downloading = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const download = await downloading;
  const bytes = await readFile(await download.path());
  const preset = JSON.parse(bytes);
  expect(preset).toMatchObject({ version: 2, name: 'Midnight test', scene: 'aurora' });
  expect(bytes.toString()).not.toMatch(/audioPath|objectUrl/i);

  await page.getByRole('button', { name: 'Share', exact: true }).click();
  const link = await page.getByRole('textbox', { name: 'Preset share link' }).inputValue();
  await page.goto(link);
  await expect(page.locator('#scene-name')).toHaveText('Aurora');
  await expect(page.getByRole('textbox', { name: 'Preset name' })).toHaveValue('Midnight test');

  const file = page.locator('#preset-file');
  await file.setInputFiles({ name: 'bad.json', mimeType: 'application/json', buffer: Buffer.from('{bad') });
  await expect(page.locator('#message')).toHaveText('Malformed preset JSON.');
  await file.setInputFiles({ name: 'valid.json', mimeType: 'application/json', buffer: bytes });
  await expect(page.locator('#message')).toHaveText('Applied Midnight test');
});

test('modulation routes are visible in the matrix and included in exports', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  await page.getByText('Modulation matrix', { exact: true }).click();
  await page.locator('#route-source').selectOption({ label: 'LFO' });
  await page.locator('#route-target').selectOption({ label: 'Bloom' });
  await page.getByRole('button', { name: 'Add route' }).click();
  await expect(page.locator('#route-list option')).toHaveText('LFO → Bloom  +40%');
  await page.getByText('More preset actions').click();
  const downloading = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const download = await downloading;
  const preset = JSON.parse(await readFile(await download.path()));
  expect(preset.routes[0]).toMatchObject({ source: 'lfo', target: 'bloom' });
  await page.getByRole('button', { name: 'Remove selected' }).click();
  await expect(page.locator('#route-list option')).toHaveText('No routes');
});

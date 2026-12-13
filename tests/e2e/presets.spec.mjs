import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';

test('presets save locally, export, import, and open from a share link', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const library = page.getByRole('combobox', { name: 'Preset library' });
  await expect(library.locator('option')).toHaveCount(28);
  await expect(library.locator('optgroup[label="Built-in presets"] option')).toHaveCount(27);
  await expect(library.locator('optgroup[label="Saved on this device"]')).toHaveCount(0);
  await library.selectOption({ label: 'Fractal Bloom · Carbon Lace' });
  await expect(page.locator('#scene-name')).toHaveText('Fractal Bloom');
  await expect(page.getByRole('combobox', { name: 'Fractal form' })).toHaveValue('1');
  await library.selectOption({ label: 'Aurora · Polar Veil' });
  await expect(page.locator('#scene-name')).toHaveText('Aurora');
  await page.getByRole('textbox', { name: 'Preset name' }).fill('Midnight test');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(library.locator('optgroup[label="Saved on this device"] option:checked')).toHaveText('Midnight test');

  await page.reload();
  await library.selectOption({ label: 'Midnight test' });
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

test('saved preset removal confirms the target, restores focus, and persists on reload', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/?renderer=canvas');
  const drawer = page.getByRole('button', { name: 'Toggle scene library' });
  await drawer.click();
  const library = page.getByRole('combobox', { name: 'Preset library' });
  const name = page.getByRole('textbox', { name: 'Preset name' });
  const save = page.getByRole('button', { name: 'Save', exact: true });
  const remove = page.getByRole('button', { name: 'Remove saved preset' });
  const builtins = library.locator('optgroup[label="Built-in presets"] option');
  const saved = library.locator('optgroup[label="Saved on this device"] option');
  await page.getByText('More preset actions').click();
  await library.selectOption({ label: 'Aurora · Polar Veil' });
  await expect(remove).toBeDisabled();
  await name.fill('Keep this look');
  await save.click();
  await name.fill('Remove this look');
  await save.click();
  await expect(saved).toHaveText(['Keep this look', 'Remove this look']);
  await expect(remove).toBeEnabled();

  await remove.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Remove saved preset?' });
  await expect(dialog).toContainText('Remove this look');
  const keep = dialog.getByRole('button', { name: 'Keep preset' });
  await expect(keep).toBeFocused();
  await expect(keep).toHaveCSS('outline-style', 'solid');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(drawer).toHaveAttribute('aria-expanded', 'true');
  await expect(remove).toBeFocused();
  await expect(saved).toHaveCount(2);

  await remove.press('Enter');
  await dialog.getByRole('button', { name: 'Remove preset' }).press('Enter');
  await expect(dialog).toBeHidden();
  await expect(library).toBeFocused();
  await expect(remove).toBeDisabled();
  await expect(saved).toHaveText(['Keep this look']);
  await expect(page.locator('#scene-name')).toHaveText('Aurora');
  await expect(page.locator('#message')).toHaveText('Preset removed from this device');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);

  await page.reload();
  await drawer.click();
  await expect(builtins).toHaveCount(27);
  await expect(saved).toHaveText(['Keep this look']);
});

test('removing a session preset reports when browser storage is unavailable', async ({ page }) => {
  await page.addInitScript(() => {
    Storage.prototype.setItem = () => { throw new DOMException('blocked', 'SecurityError'); };
  });
  await page.goto('/?renderer=canvas');
  const library = page.getByRole('combobox', { name: 'Preset library' });
  await page.getByRole('textbox', { name: 'Preset name' }).fill('Session preset');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(library.locator('option:checked')).toHaveText('Session preset');
  await page.getByText('More preset actions').click();
  await page.getByRole('button', { name: 'Remove saved preset' }).click();
  await page.getByRole('button', { name: 'Remove preset', exact: true }).click();
  await expect(library.locator('optgroup[label="Saved on this device"]')).toHaveCount(0);
  await expect(page.locator('#message')).toHaveText('Preset removed for this session. Local storage is unavailable.');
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

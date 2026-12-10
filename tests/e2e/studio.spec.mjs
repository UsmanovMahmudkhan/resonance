import { expect, test } from '@playwright/test';

test('loads the WASM studio and draws a frame', async ({ page }) => {
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Singularity' })).toBeVisible();
  await expect(page.locator('#resolution')).toHaveText(/\d+ × \d+/);
  await expect(page.locator('#fps')).toHaveText(/\d+ FPS/);
  expect(errors).toEqual([]);
});

test('mobile controls open and close without horizontal overflow', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await page.goto('/');
  const toggle = page.getByRole('button', { name: 'Toggle scene library' });
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');
  await toggle.click();
  await expect(page.getByRole('heading', { name: 'Scene library' })).toBeVisible();
  await page.getByRole('button', { name: 'Close scene library' }).click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');
  await expect(toggle).toBeFocused();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
});

test('mobile drawers move keyboard focus inside and restore it when dismissed', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await page.goto('/?renderer=canvas');
  const library = page.getByRole('button', { name: 'Toggle scene library' });
  const inspector = page.getByRole('button', { name: 'Toggle controls' });

  await library.press('Enter');
  await expect(page.getByRole('button', { name: 'Close scene library' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: /Singularity/ })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(library).toHaveAttribute('aria-expanded', 'false');
  await expect(library).toBeFocused();

  await inspector.press('Enter');
  await expect(page.getByRole('button', { name: 'Close controls' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.locator('#intensity')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(inspector).toHaveAttribute('aria-expanded', 'false');
  await expect(inspector).toBeFocused();
});

test('keyboard changes scenes and cinema while preserving form input', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('#scene-name')).toHaveText('Spectrum');
  await page.keyboard.press('h');
  await expect(page.locator('#studio')).toHaveClass(/cinema/);
  await page.keyboard.press('Escape');
  await expect(page.locator('#studio')).not.toHaveClass(/cinema/);
  const name = page.getByRole('textbox', { name: 'Preset name' });
  await name.press('h');
  await expect(page.locator('#studio')).not.toHaveClass(/cinema/);
  await expect(name).toHaveValue('h');
});

test('comfort preferences persist on this device', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/?renderer=canvas');
  await page.getByText('Comfort settings', { exact: true }).click();
  await expect(page.getByRole('checkbox', { name: 'Reduced motion' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Low flash' })).toBeChecked();
  await page.getByRole('checkbox', { name: 'Low flash' }).uncheck();
  await page.reload();
  await page.getByText('Comfort settings', { exact: true }).click();
  await expect(page.getByRole('checkbox', { name: 'Low flash' })).not.toBeChecked();
});

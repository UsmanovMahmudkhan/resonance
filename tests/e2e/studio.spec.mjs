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
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
});

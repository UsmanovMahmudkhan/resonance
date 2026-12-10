import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';

test('the studio exports an actual PNG canvas image', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  await expect(page.locator('#resolution')).toHaveText(/\d+ × \d+/);
  const downloading = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export PNG' }).click();
  const download = await downloading;
  const png = await readFile(await download.path());
  expect(download.suggestedFilename()).toBe('resonance-frame.png');
  expect(png.subarray(0,8).toString('hex')).toBe('89504e470d0a1a0a');
  expect(png.readUInt32BE(16)).toBeGreaterThan(100);
  expect(png.readUInt32BE(20)).toBeGreaterThan(100);
  expect(png.length).toBeGreaterThan(1000);
});

test('recording keeps its resolution during a resize and exports the negotiated container', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const record = page.getByRole('button', { name: 'Record video' });
  const resolution = page.locator('#resolution');
  const quality = page.locator('#quality');
  await expect(resolution).toHaveText(/\d+ × \d+/);
  test.skip(!(await record.isEnabled()), 'Canvas recording is unavailable on this runner');
  await quality.selectOption('Balanced');
  await expect(page.locator('#perf-quality')).toHaveText('Balanced');
  const originalResolution = await resolution.textContent();
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#track-name')).toHaveText('Afterimage');
  await page.getByText('Capture settings', { exact: true }).click();
  await page.getByRole('checkbox', { name: 'Include source audio' }).check();
  await record.click();
  await page.setViewportSize({ width: 1024, height: 680 });
  await quality.selectOption('Eco');
  await expect(page.locator('#record-clock')).toHaveText(/^(?!00:00)\d{2}:\d{2}$/, { timeout: 7000 });
  await expect(resolution).toHaveText(originalResolution);
  const downloading = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Stop recording' }).click();
  const download = await downloading;
  const media = await readFile(await download.path());
  expect(media.length).toBeGreaterThan(1000);
  if (download.suggestedFilename().endsWith('.webm')) {
    expect(media.subarray(0,4).toString('hex')).toBe('1a45dfa3');
  } else {
    expect(download.suggestedFilename()).toMatch(/\.mp4$/);
    expect(media.subarray(4,8).toString()).toBe('ftyp');
  }
  await expect(page.locator('#message')).toHaveText('Recording exported.');
  await expect(resolution).not.toHaveText(originalResolution);
});

import { expect, test } from '@playwright/test';

test('Canvas 2D fallback renders with GPU disabled', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  await expect(page.locator('#backend')).toHaveText('Canvas 2D');
  await expect(page.locator('#visual')).toBeVisible();
  await expect.poll(() => page.locator('#visual').evaluate(canvas => {
    const ctx = canvas.getContext('2d');
    return ctx.getImageData(canvas.width / 2, canvas.height / 2, 1, 1).data[3] === 255;
  })).toBe(true);
});

test('WebGL2 compatibility pipeline renders when the adapter is available', async ({ page }) => {
  await page.goto('/?renderer=webgl');
  const available = await page.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2');
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
    return Boolean(gl);
  });
  test.skip(!available, 'Chromium has no WebGL2 context on this runner');
  await expect(page.locator('#backend')).toHaveText('WebGL2');
  await expect(page.locator('#visual-gpu')).toBeVisible();
});

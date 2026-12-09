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
  await expect.poll(async () => ({
    backend: await page.locator('#backend').textContent(),
    error: await page.locator('#viewport').getAttribute('data-renderer-error'),
  })).toEqual({ backend: 'WebGL2', error: null });
  await expect(page.locator('#visual-gpu')).toBeVisible();
});

const scenes = ['Singularity','Spectrum','Fluidity','Horizon','Infinity','Synapse','Morphosis','Aurora','Fractal Bloom'];

test('all nine Canvas scenes draw structurally distinct frames', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/?renderer=canvas');
  await expect(page.locator('#resolution')).toHaveText(/\d+ × \d+/);
  const signatures = new Set();
  for (const scene of scenes) {
    await page.getByRole('button', { name: new RegExp(scene) }).click();
    await expect(page.locator('#scene-name')).toHaveText(scene);
    const sample = await page.locator('#visual').evaluate(async canvas => {
      await new Promise(resolve => requestAnimationFrame(resolve));
      const ctx = canvas.getContext('2d');
      const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const histogram = new Uint32Array(12);
      for (let i = 0; i < data.length; i += 4) {
        for (let channel = 0; channel < 3; channel++) histogram[channel * 4 + (data[i+channel] >> 6)]++;
      }
      return Array.from(histogram).join(',');
    });
    signatures.add(sample);
  }
  expect(signatures.size).toBe(scenes.length);
});

test('all WebGPU scenes submit rendered frames without validation errors', async ({ page }) => {
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', message => {
    if (message.type() === 'error' || /validation error|invalid command/i.test(message.text())) errors.push(message.text());
  });
  await page.goto('/');
  const available = await page.evaluate(async () => Boolean(await navigator.gpu?.requestAdapter()));
  test.skip(!available, 'Chromium has no WebGPU adapter on this runner');
  await expect(page.locator('#backend')).toHaveText('WebGPU');
  for (const scene of scenes) {
    await page.getByRole('button', { name: new RegExp(scene) }).click();
    await expect(page.locator('#scene-name')).toHaveText(scene);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  }
  await page.getByRole('combobox', { name: 'Fractal form' }).selectOption('1');
  await page.getByText('Comfort settings', { exact: true }).click();
  await page.getByRole('checkbox', { name: 'Low flash' }).uncheck();
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await expect(page.locator('#visual-gpu')).toBeVisible();
  expect(errors).toEqual([]);
});

test('a frozen spectrum is deterministic across fresh browser pages', async ({ context }) => {
  const signatures = [];
  for (let i = 0; i < 2; i++) {
    const page = await context.newPage();
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/?renderer=canvas&freeze=1');
    await page.getByRole('button', { name: /Spectrum/ }).click();
    await expect(page.locator('#resolution')).toHaveText(/\d+ × \d+/);
    const signature = await page.locator('#visual').evaluate(async canvas => {
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      return canvas.toDataURL('image/png');
    });
    signatures.push(signature);
    await page.close();
  }
  expect(signatures[0]).toBe(signatures[1]);
});

test('a lost WebGPU device recovers while audio continues playing', async ({ page }) => {
  await page.addInitScript(() => {
    if (!globalThis.GPUAdapter) return;
    const original = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function(...args) {
      const device = await original.apply(this,args);
      globalThis.lastTestDevice = device;
      return device;
    };
  });
  await page.goto('/');
  const available = await page.evaluate(async () => Boolean(await navigator.gpu?.requestAdapter()));
  test.skip(!available, 'Chromium has no WebGPU adapter on this runner');
  await expect(page.locator('#backend')).toHaveText('WebGPU');
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
  await page.evaluate(() => {
    globalThis.lostTestDevice = globalThis.lastTestDevice;
    globalThis.lostTestDevice.destroy();
  });
  await page.waitForFunction(() => globalThis.lastTestDevice !== globalThis.lostTestDevice);
  await expect(page.locator('#backend')).toHaveText('WebGPU');
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
});

test('profile changes lower the render budget during sustained playback', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const quality = page.getByRole('combobox', { name: 'Quality', exact: true });
  await quality.selectOption('High');
  await expect(page.locator('#resolution')).toHaveText(/\d+ × \d+/);
  const high = await page.locator('#visual').evaluate(canvas => canvas.width);
  await quality.selectOption('Eco');
  await expect.poll(() => page.locator('#visual').evaluate(canvas => canvas.width)).toBeLessThan(high);
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#viewport')).toHaveAttribute('data-engine','playing');
  await page.getByRole('button', { name: /Aurora/ }).click();
  await page.waitForFunction(() => Number(document.querySelector('#viewport').dataset.frameMs) > 0);
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
});

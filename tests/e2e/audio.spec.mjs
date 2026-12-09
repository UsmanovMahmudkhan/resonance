import { writeFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';

function wave() {
  const rate = 16_000;
  const frames = rate * 3;
  const file = Buffer.alloc(44 + frames * 2);
  file.write('RIFF', 0);
  file.writeUInt32LE(file.length - 8, 4);
  file.write('WAVEfmt ', 8);
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(rate, 24);
  file.writeUInt32LE(rate * 2, 28);
  file.writeUInt16LE(2, 32);
  file.writeUInt16LE(16, 34);
  file.write('data', 36);
  file.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) file.writeInt16LE(Math.round(Math.sin(i * 880 * Math.PI / rate) * 16_000), 44 + i * 2);
  return file;
}

test('procedural audio starts only after a gesture and pauses and resumes', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('#track-name')).toHaveText('Silent preview');
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#track-name')).toHaveText('Afterimage');
  await expect(page.locator('#clock')).toHaveText(/\/ 00:16/);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('PAUSED');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
});

test('a local WAV plays and a corrupt file reports a decoding error', async ({ page }) => {
  await page.goto('/');
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Open audio', exact: true }).click();
  await (await chooser).setFiles({ name: 'Local tone.wav', mimeType: 'audio/wav', buffer: wave() });
  const input = page.locator('#audio-file');
  await expect(page.locator('#track-name')).toHaveText('Local tone.wav');
  await expect(page.locator('#clock')).toHaveText(/\/ 00:03/);
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
  await input.setInputFiles({ name: 'broken.wav', mimeType: 'audio/wav', buffer: Buffer.from('invalid') });
  await expect(page.locator('#message')).toContainText(/decode|supported/i);
});

test('microphone permission denial keeps the studio usable', async ({ page }) => {
  await page.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = async () => {
      throw new DOMException('denied', 'NotAllowedError');
    };
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Mic', exact: true }).click();
  await expect(page.locator('#message')).toContainText('Microphone access was denied');
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
});

test('Rust FFT features update from browser PCM', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#audio-source-status')).toHaveText('AudioWorklet');
  await expect(page.locator('#audio-peak')).not.toHaveText('0.00');
  await page.locator('#fft-size').selectOption('4096');
  await expect(page.locator('#audio-centroid')).not.toHaveText('0 Hz');
});

test('a permission-granted microphone feeds PCM and releases its tracks', async ({ playwright, baseURL }, testInfo) => {
  const audio = testInfo.outputPath('original-tone.wav');
  await writeFile(audio, wave());
  const browser = await playwright.chromium.launch({
    channel:'chromium', args:['--use-fake-device-for-media-stream','--use-fake-ui-for-media-stream',
      '--use-file-for-fake-audio-capture=' + audio],
  });
  try {
    const page = await browser.newPage({ permissions:['microphone'] });
    await page.addInitScript(() => {
      const open = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getUserMedia = async (...args) => {
        const stream = await open(...args);
        globalThis.testMicTracks = stream.getTracks();
        return stream;
      };
    });
    await page.goto(baseURL + '/?renderer=canvas');
    await page.getByRole('button',{name:'Mic',exact:true}).click();
    await expect(page.locator('#track-name')).toHaveText('Microphone');
    await expect(page.locator('#audio-peak')).not.toHaveText('0.00');
    await page.getByRole('button',{name:'Stop capture'}).click();
    await expect(page.locator('#track-name')).toHaveText('Silent preview');
    expect(await page.evaluate(() => globalThis.testMicTracks.map(track => track.readyState))).toEqual(['ended']);
  } finally { await browser.close(); }
});

test('synth voices feed the analyser and share the playback controls', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const voice = page.getByRole('combobox', { name: 'Synth voice' });
  const playSynth = page.getByRole('button', { name: 'Play synth' });
  for (const [value, label] of [
    ['ensemble', 'Synth ensemble'], ['sub', 'Sub bass'],
    ['glass', 'Glass bells'], ['reed', 'Pulse reed'],
  ]) {
    await voice.selectOption(value);
    await playSynth.click();
    await expect(page.locator('#track-name')).toHaveText(label);
    await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
    await expect(page.locator('#audio-peak')).not.toHaveText('0.00');
  }
  await expect(page.locator('#clock')).toHaveText(/\/ 00:08/);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('PAUSED');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.locator('#viewport-signal')).toHaveText('AUDIO ACTIVE');
});

test('beat cycling can advance and then hold a selected scene', async ({ page }) => {
  await page.goto('/?renderer=canvas');
  const cycle = page.getByRole('combobox', { name: 'Advance scenes' });
  await cycle.selectOption('8');
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await expect(page.locator('#scene-name')).toHaveText('Spectrum', { timeout: 15_000 });
  await cycle.selectOption('0');
  await page.getByRole('button', { name: /Fractal Bloom/ }).click();
  await expect(page.locator('#scene-name')).toHaveText('Fractal Bloom');
  await expect(cycle).toHaveValue('0');
});

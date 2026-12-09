import { chromium } from 'playwright';

const url = process.env.RESONANCE_BENCH_URL ?? 'http://127.0.0.1:4173/';
const scenes = ['Singularity','Spectrum','Fluidity','Horizon','Infinity','Synapse','Morphosis','Aurora'];
const profile = process.env.RESONANCE_BENCH_QUALITY ?? 'Balanced';
const browser = await chromium.launch({ channel: 'chromium' });

try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  await page.goto(url);
  await page.waitForFunction(() => document.querySelector('#backend')?.textContent === 'WebGPU');
  await page.getByRole('combobox', { name: 'Quality', exact: true }).selectOption(profile);
  await page.getByRole('button', { name: 'Start Experience' }).click();
  await page.waitForFunction(() => document.querySelector('#viewport').dataset.engine === 'playing');
  const adapter = await page.evaluate(async () => {
    const gpu = await navigator.gpu.requestAdapter();
    const { vendor,architecture,device,description,isFallbackAdapter } = gpu.info;
    return { vendor,architecture,device,description,isFallbackAdapter };
  });
  console.log(JSON.stringify({ browser: browser.version(), adapter, profile, samples:120 }));
  for (const scene of scenes) {
    await page.getByRole('button', { name: new RegExp(scene) }).click();
    await page.waitForTimeout(550);
    const stats = await page.evaluate(async () => {
      const samples = [];
      await new Promise(resolve => {
        let previous;
        function sample(now) {
          if (previous !== undefined) samples.push(now-previous);
          previous = now;
          if (samples.length < 120) requestAnimationFrame(sample);
          else resolve();
        }
        requestAnimationFrame(sample);
      });
      const mean = samples.reduce((total,frame) => total+frame,0)/samples.length;
      samples.sort((a,b) => a-b);
      return {
        fps: Number((1000/mean).toFixed(1)),
        medianMs: samples[59],
        p95Ms: samples[Math.ceil(samples.length*0.95)-1],
        resolution: document.querySelector('#resolution').textContent,
        cpuMs: document.querySelector('#perf-cpu').textContent,
        count: document.querySelector('#perf-count').textContent,
      };
    });
    console.log(JSON.stringify({scene,...stats}));
  }
} finally {
  await browser.close();
}

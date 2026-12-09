import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';

const html = (await readFile('dist/index.html', 'utf8')).replace(/\r\n?/g, '\n');
const hashes = Array.from(html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi))
  .filter(([, attributes, body]) => !/\bsrc\s*=/i.test(attributes) && body.trim())
  .map(([, , body]) => "'sha256-" + createHash('sha256').update(body).digest('base64') + "'");
if (hashes.length === 0) throw new Error('Expected the inline Trunk bootstrap');
const directives = [
  "default-src 'self'",
  ["script-src 'self' 'wasm-unsafe-eval'", ...new Set(hashes)].join(' '),
  "style-src 'self'",
  "media-src 'self' blob:",
  "img-src 'self' data: blob:",
  "connect-src 'self'",
  "worker-src 'self'",
  "base-uri 'none'",
  "object-src 'none'",
  "frame-ancestors 'none'",
  "form-action 'none'",
];
await writeFile('dist/_headers', '/*\n  Content-Security-Policy: ' + directives.join('; ') + '\n');

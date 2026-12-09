import { createServer } from 'node:http';
import { readFile, realpath } from 'node:fs/promises';
import { dirname, extname, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = await realpath(resolve(dirname(fileURLToPath(import.meta.url)), '../dist'));
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
  '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png' };
const expectedOrigin = 'http://127.0.0.1';
const generatedHeaders = await readFile(resolve(root, '_headers'), 'utf8').catch(error => {
  if (error.code === 'ENOENT') return '';
  throw error;
});
const policy = generatedHeaders.match(/^  Content-Security-Policy: (.+)$/m)?.[1];
const headers = {
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'X-Frame-Options': 'DENY',
  'Permissions-Policy': 'camera=(), geolocation=(), microphone=(self), display-capture=(self)',
  ...(policy ? { 'Content-Security-Policy': policy } : {}),
};

createServer(async (request, response) => {
  try {
    const url = new URL(request.url, expectedOrigin);
    if (url.origin !== expectedOrigin || !['GET', 'HEAD'].includes(request.method)) {
      response.writeHead(400).end();
      return;
    }
    const pathname = url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname);
    const file = await realpath(resolve(root, '.' + pathname));
    if (!file.startsWith(root + sep)) {
      response.writeHead(404).end();
      return;
    }
    const bytes = await readFile(file);
    response.writeHead(200, {
      'Content-Type': types[extname(file)] ?? 'application/octet-stream',
      'Content-Length': bytes.length,
      ...headers,
    });
    response.end(request.method === 'HEAD' ? undefined : bytes);
  } catch {
    response.writeHead(404).end();
  }
}).listen(4173, '127.0.0.1');

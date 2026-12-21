#!/usr/bin/env node
/* Minimal static file server for serving the built Lore PWA (dist/) in CI.
 *
 * Why this exists: the Playwright job runs in the pinned
 * mcr.microsoft.com/playwright:v1.66.1 image (plan §7 determinism fix #5),
 * which has Node + the browser but NO Rust/Trunk. The `rust` job builds
 * dist/ and uploads it as an artifact; this job downloads it and serves it so
 * Playwright's webServer `reuseExistingServer: true` reuses it on port 8881
 * instead of trying to run `trunk serve`.
 *
 * It sets the MIME types the app actually needs — notably:
 *   - application/wasm        for the WASM bundle (WebAssembly.instantiateStreaming)
 *   - text/javascript         for the ES-module JS (type="module" is strict)
 *   - font/woff2              for the self-hosted fonts
 *   - application/manifest+json for the PWA manifest
 * and falls back to index.html for unknown paths (SPA), matching Caddy's
 * `try_files {path} /index.html` in the production route.
 *
 * Binds 127.0.0.1 only (never 0.0.0.0 — LORE-BUILD.md §12); in CI the server
 * and Playwright share the same container, so loopback is all that's needed.
 *
 * Usage: node serve-static.js <dir> <port>
 */

'use strict';

const http = require('http');
const fs = require('fs');
const path = require('path');

const root = path.resolve(process.argv[2] || '.');
const port = parseInt(process.argv[3] || '8881', 10);

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.ttf': 'font/ttf',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.gif': 'image/gif',
  '.webp': 'image/webp',
  '.txt': 'text/plain; charset=utf-8',
  '.map': 'application/json; charset=utf-8',
};

function contentType(filePath) {
  return MIME[path.extname(filePath).toLowerCase()] || 'application/octet-stream';
}

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
  let filePath = path.normalize(path.join(root, urlPath));

  // Block path traversal outside the served root.
  if (filePath !== root && !filePath.startsWith(root + path.sep)) {
    res.writeHead(403, { 'Content-Type': 'text/plain' });
    res.end('Forbidden');
    return;
  }

  fs.stat(filePath, (err, stat) => {
    let target = filePath;
    if (!err && stat.isDirectory()) {
      target = path.join(filePath, 'index.html');
    } else if (err || !stat.isFile()) {
      // SPA fallback: unknown paths serve the app shell (matches Caddy try_files).
      target = path.join(root, 'index.html');
    }

    fs.readFile(target, (readErr, data) => {
      if (readErr) {
        res.writeHead(404, { 'Content-Type': 'text/plain' });
        res.end('Not found');
        return;
      }
      res.writeHead(200, { 'Content-Type': contentType(target) });
      res.end(data);
    });
  });
});

server.listen(port, '127.0.0.1', () => {
  console.log(`[serve-static] serving ${root} at http://127.0.0.1:${port}`);
});
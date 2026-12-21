/* Lore service worker (Phase 1 task 7, plan §6).
 *
 * Goal: make the app installable and usable offline as a PWA. The gate is
 * "PWA installs on the Android over private network" (plan §9.7); installation needs a
 * manifest + icons + a registered service worker in a secure context.
 *
 * Strategy (hand-rolled, no Workbox dependency to keep the build simple):
 *   - PRECACHE (versioned): the stable-name app-shell files we can list up
 *     front — index.html, the manifest, the self-hosted fonts and the icons.
 *     These have stable names, so they are safe to precache at install.
 *   - RUNTIME (versioned): everything else. Trunk emits HASHED names for the
 *     JS/WASM/CSS bundles (e.g. lore-web-<hash>.js, lore-web-<hash>_bg.wasm),
 *     so they cannot be listed in a precache manifest. Instead they are cached
 *     on first fetch (cache-first + cache-on-network). After the first online
 *     load the whole app is in cache and works offline.
 *
 * Cache versioning: bump VERSION on every deploy that changes app-shell files.
 * The activate handler deletes every cache that is not the current
 * PRECACHE/RUNTIME pair, so old hashed bundles do not accumulate forever.
 */

// lore-v2: Gemini-review fixes deploy (TopBar counts, Path=house icon, tab-bar
// padding, ProgressBar gap) changed the app shell + hashed bundles. Bumping the
// version makes any device holding the old SW install this one (skipWaiting)
// and purge the stale lore-v1-* caches on activate.
const VERSION = 'lore-v32';
const PRECACHE = `${VERSION}-precache`;
const RUNTIME = `${VERSION}-runtime`;

// Stable-name files precached at install. Hashed bundles are NOT here (they are
// runtime-cached). Keep this list in sync with what trunk copies to dist/.
const PRECACHE_URLS = [
  './',
  './index.html',
  './manifest.webmanifest',
  './fonts/nunito-latin.woff2',
  './fonts/nunito-latin-ext.woff2',
  './fonts/noto-sans-jp.woff2',
  './fonts/noto-sans-jp-kanji.woff2',
  './icons/icon-192.png',
  './icons/icon-512.png',
  './icons/icon-192-maskable.png',
  './icons/icon-512-maskable.png',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(PRECACHE)
      .then((cache) => cache.addAll(PRECACHE_URLS))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key !== PRECACHE && key !== RUNTIME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const { request } = event;

  // Only handle same-origin static GETs; NEVER cache or intercept API / health requests!
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith('/api/') || url.pathname === '/health' || url.pathname.startsWith('/lore/api/')) return;

  event.respondWith(
    caches.match(request).then((cached) => {
      if (cached) return cached;

      return fetch(request)
        .then((response) => {
          // Cache successful basic responses so the app works offline after
          // this first online load. Ignore opaque/cross-origin and errors.
          if (response && (response.status === 200 || response.status === 0) && response.type === 'basic') {
            const copy = response.clone();
            caches.open(RUNTIME).then((cache) => cache.put(request, copy));
          }
          return response;
        })
        .catch(() => {
          // Network failed and nothing cached: for navigations fall back to the
          // cached app shell so a deep link still boots the SPA offline.
          if (request.mode === 'navigate') {
            return caches.match('./');
          }
          return Response.error();
        });
    }),
  );
});
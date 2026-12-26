/* Lore service worker (Phase 1 task 7, plan §6).
 *
 * Goal: make the app installable and usable offline as a PWA. The gate is
 * "PWA installs on the Android over private network" (plan §9.7); installation needs a
 * manifest + icons + a registered service worker in a secure context.
 *
 * Strategy (hand-rolled, no Workbox dependency to keep the build simple):
 *   - PRECACHE (versioned): the app shell. Stable-name files are listed below.
 *     Trunk hashes the JS/WASM/CSS names, so install reads them out of the
 *     fresh index.html. The app then works offline after the first visit.
 *   - Navigations and wasm-bindgen snippets go to the network first, so a deploy arrives on the next
 *     load. The cached shell answers when the server cannot be reached.
 *   - RUNTIME (versioned): every other static file, cache-first on first use.
 *
 * Bump VERSION when a stable-name file changes. The activate handler deletes
 * obsolete Lore caches and leaves other applications on the origin alone.
 */

const VERSION = 'lore-v43';
const PRECACHE = `${VERSION}-precache`;
const RUNTIME = `${VERSION}-runtime`;

// Stable-name files precached at install, which also adds the hashed bundles.
// Keep this list in sync with what trunk copies to dist/.
const PRECACHE_URLS = [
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
      .then(async (cache) => {
        const page = await fetch('./', { cache: 'reload' });
        if (!page.ok) throw new Error('App shell unavailable');
        const html = await page.clone().text();
        const files = new Set(PRECACHE_URLS);
        for (const [name] of html.matchAll(/[\w./-]+-[0-9a-f]{15,16}(?:_bg)?\.(?:js|wasm|css)/g)) {
          files.add(name);
          if (!name.endsWith('.js')) continue;
          // The page does not list the small scripts that the main one imports.
          const code = await (await fetch(name)).text();
          for (const [path] of code.matchAll(/\.\/snippets\/[\w./-]+\.js/g)) files.add(path);
        }
        await cache.addAll([...files]);
        // Last, so a stored page always has the bundles it names.
        await cache.put('./', page);
      })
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
            .filter(key => /^lore-v\d+-(precache|runtime)$/.test(key) && key !== PRECACHE && key !== RUNTIME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const { request } = event;

  // Only handle same-origin static GETs; NEVER cache or intercept API / health requests!
  if (request.method !== 'GET' || request.headers.has('Authorization')) return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith('/api/') || url.pathname === '/health' || url.pathname.startsWith('/lore/api/')) return;

  // The page names the current bundles. Snippets change without a new name. A
  // stored copy of either could pair an old file with a new app.
  const cachedAsset = async key => (await caches.match(key,{cacheName:PRECACHE})) ||
    caches.match(key,{cacheName:RUNTIME});
  const page = request.mode === 'navigate';
  if (page || url.pathname.includes('/snippets/')) {
    const stored = () => cachedAsset(page ? './' : request);
    event.respondWith(
      fetch(request, { signal: AbortSignal.timeout(5000) })
        .then(async (fresh) => (fresh.ok ? fresh : (await stored()) || fresh))
        .catch(async () => (await stored()) || Response.error()),
    );
    return;
  }

  event.respondWith(
    cachedAsset(request).then((cached) => {
      if (cached) return cached;

      return fetch(request)
        .then((response) => {
          // Cache successful basic responses so the app works offline after
          // this first online load. Ignore opaque/cross-origin and errors.
          if (response && response.status === 200 && response.type === 'basic' &&
              !/\b(no-store|private)\b/i.test(response.headers.get('Cache-Control')||'')) {
            const copy = response.clone();
            caches.open(RUNTIME).then((cache) => cache.put(request, copy));
          }
          return response;
        })
        .catch(() => Response.error());
    }),
  );
});

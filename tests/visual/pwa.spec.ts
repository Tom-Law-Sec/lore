import { test, expect } from '@playwright/test';

// Phase 1 PWA installability checks (plan §6, §9.7). Verifies the criteria
// Chromium requires before it offers "Install app": a valid manifest with a
// 192px AND a 512px icon, a registered service worker, and a secure context.
// The physical install happens on an Android device (the gate); this proves the
// server-side + browser-side criteria are met. It runs against the local trunk
// server (127.0.0.1 is a secure context), same origin as the visual baselines.

test('upgrading Lore retires only its own previous caches', async ({page})=>{
  await page.goto('/manifest.webmanifest');
  await page.evaluate(async()=>{
    await caches.open('other-app');
    await caches.open('lore-v1-runtime');
  });
  await page.goto('/gallery');
  await page.evaluate(()=>navigator.serviceWorker.ready.then(()=>true));
  await expect.poll(()=>page.evaluate(()=>caches.keys())).not.toContain('lore-v1-runtime');
  expect(await page.evaluate(()=>caches.keys())).toContain('other-app');
});

test.describe('PWA installability', () => {
  test.beforeEach(async ({ page }) => {
    // Phase 2 task 3: mount the app via /gallery (the gallery moved off the
    // landing route; the PWA checks below are origin-level and route-agnostic).
    await page.goto('/gallery');
    await page.waitForSelector('.gallery', { timeout: 30_000 });
  });

  test('manifest is linked and satisfies Chromium install criteria', async ({ page }) => {
    const manifestHref = await page.getAttribute('link[rel="manifest"]', 'href');
    expect(manifestHref, 'manifest link present').toBeTruthy();

    const manifest = await page.evaluate(async (href) => {
      const res = await fetch(href);
      return res.json();
    }, manifestHref!);

    // name OR short_name, start_url, display != browser.
    expect(manifest.name || manifest.short_name, 'name/short_name').toBeTruthy();
    expect(manifest.start_url, 'start_url').toBeTruthy();
    expect(manifest.display, 'display not browser').not.toBe('browser');

    // Chromium needs a 192px and a 512px icon.
    const sizes = (manifest.icons ?? []).map((i: { sizes: string }) => i.sizes);
    expect(sizes, 'has 192px icon').toContain('192x192');
    expect(sizes, 'has 512px icon').toContain('512x512');
  });

  test('every manifest icon is fetchable', async ({ page }) => {
    const manifest = await page.evaluate(async () => {
      const res = await fetch('/manifest.webmanifest');
      return res.json();
    });

    for (const icon of manifest.icons as Array<{ src: string; sizes: string }>) {
      const status = await page.evaluate(async (src) => {
        const res = await fetch(src);
        return res.status;
      }, icon.src);
      expect(status, `icon ${icon.src} (${icon.sizes}) fetchable`).toBe(200);
    }
  });

  test('secure context and the service worker registers + takes control', async ({ page }) => {
    // A secure context is a hard requirement for SW + install.
    const isSecure = await page.evaluate(() => window.isSecureContext);
    expect(isSecure, 'secure context').toBe(true);

    expect(await page.evaluate(() => 'serviceWorker' in navigator), 'SW supported').toBe(true);

    // The inline registration script registers /sw.js; skipWaiting +
    // clients.claim make it active and controlling without a reload.
    await page.waitForFunction(
      () => navigator.serviceWorker.controller !== null,
      { timeout: 20_000 },
    );
  });

  test('one online visit is enough to open the app offline', async ({ page, context }) => {
    await page.evaluate(() => navigator.serviceWorker.ready);
    await context.setOffline(true);
    // A route that was never opened, so only the precached shell can answer.
    await page.goto('/study');
    await expect(page.getByTestId('study-page')).toBeVisible({ timeout: 30_000 });
    await context.setOffline(false);
  });
});

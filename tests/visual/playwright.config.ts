import { defineConfig } from '@playwright/test';

// Lore Phase 1 visual-regression harness (plan §7, §9.6).
//
// Determinism (plan §7 fix #5): the @playwright/test version is pinned exactly
// in package.json and the browser is the Playwright-managed chromium, so local
// runs and CI render identically. Rendering is pinned further here: a fixed
// 390x844 viewport, light colour scheme (tokens.css dark mode is a
// prefers-color-scheme media query, so it must be forced), device scale 1, and
// reduced motion so every animation freezes to a static pose (pip.css
// `animation:none` + the global style.css rule). Baselines are committed under
// tests/visual/baselines/.
export default defineConfig({
  testDir: '.',
  // Baselines live in tests/visual/baselines/ (plan §7), named by the
  // screenshot argument so the committed files are self-describing. Valid
  // tokens (playwright/lib/worker/workerProcessEntry.js): {arg} is the
  // screenshot name WITHOUT extension, {ext} the extension.
  snapshotPathTemplate: '{testDir}/baselines/{arg}{ext}',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://127.0.0.1:8881',
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 1,
    colorScheme: 'light',
    reducedMotion: 'reduce',
  },
  webServer: {
    // trunk serve builds + serves lore-web on 127.0.0.1:8881 (Trunk.toml).
    // Locally this reuses the running dev server; CI starts a fresh one.
    command: 'trunk serve',
    cwd: '../../lore-web',
    port: 8881,
    reuseExistingServer: true,
    timeout: 180_000,
  },
});
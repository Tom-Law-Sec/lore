import { test, expect } from '@playwright/test';

// Phase 1 visual-regression baselines (plan §7, §9.6): the app shell + the
// component gallery (every primitive + all 8 Pip states) at 390x844.
//
// Determinism is handled by playwright.config.ts (pinned viewport, light colour
// scheme, device scale 1, reduced motion). Here we additionally wait for the
// WASM app to mount and for all fonts to settle before capturing, so text
// metrics are final (zero-CLS rule, plan §2.2).

test.describe('component gallery', () => {
  test.beforeEach(async ({ page }) => {
    // Phase 2 task 3: the gallery moved off the landing route to /gallery
    // (plan §6.1, §8). The landing route / is now the Path entry.
    await page.goto('/gallery');
    // Wait for the Leptos WASM app to mount the gallery.
    await page.waitForSelector('.gallery', { timeout: 30_000 });
    // Wait for every font to finish loading so text metrics are final.
    await page.evaluate(() => document.fonts.ready);
    // Let the last layout pass settle.
    await page.waitForTimeout(250);
  });

  test('shell and gallery top', async ({ page }) => {
    // The real shell — TopBar + scrollable content + BottomTabBar — at 390x844
    // in its initial state. This is the "shell + gallery" baseline (plan §7).
    await expect(page).toHaveScreenshot('shell-and-gallery-top.png', {
      animations: 'disabled',
    });
  });

  test('gallery full inventory', async ({ page }) => {
    // The shell clips content to the viewport (.app-content is overflow-y:auto
    // inside a 100dvh .app-shell), so a fullPage shot would only capture 844px.
    // Relax the shell's height/overflow so the whole gallery lays out, then
    // capture fullPage. This is the visual proof that every primitive and all
    // 8 Pip states render (plan §9.6). The viewport baseline above covers the
    // real clipped shell.
    await page.addStyleTag({
      content: `
        .lore-app.app-shell {
          height: auto !important;
          min-height: 0 !important;
          overflow: visible !important;
        }
        .app-content {
          flex: none !important;
          height: auto !important;
          overflow: visible !important;
        }
      `,
    });
    await page.waitForTimeout(150); // let the relaxed layout settle
    await expect(page).toHaveScreenshot('gallery-full.png', {
      fullPage: true,
      animations: 'disabled',
    });
  });
});
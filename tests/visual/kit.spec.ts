import { test, expect } from '@playwright/test';
import { mockLoreApi, seedJapaneseCourse } from './helpers';

// Phase 6 + Free-form AI refinement & multi-provider settings verification.

test.describe('Phase 6 Course Kit, Free-Form Intake & AI Providers', () => {
  test('free-form topic flows through Pip refinement into custom Your kit', async ({ page }) => {
    await mockLoreApi(page);
    await seedJapaneseCourse(page);
    // Entry discoverability: request a new course from Me tab
    await page.goto('/me');
    await page.waitForSelector('[data-testid="me-new-course"]', { timeout: 30_000 });
    await page.getByTestId('me-new-course').click();

    // Step 1 of 5: Free-form Intake (anything!)
    await page.waitForSelector('[data-testid="new-course-page"]', { timeout: 10_000 });
    await page.evaluate(() => document.fonts.ready);
    await expect(page.getByTestId('new-course-build')).toBeDisabled();
    await page.getByTestId('topic-input').fill('Sourdough bread baking');
    await expect(page.getByTestId('new-course-build')).toBeEnabled();
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/demo-v2-intake.png' });

    await page.getByRole('button', { name: 'Just curious' }).click();
    await page.getByTestId('cadence-weekly').click();
    await page.getByTestId('spw-2').click();
    await page.getByTestId('length-120').click();
    await expect(page.getByTestId('schedule-split-preview')).toContainText('2×/week');
    await expect(page.getByTestId('schedule-split-preview')).toContainText('practical lab');
    await page.screenshot({ path: 'test-results/demo-v4-weekly-schedule.png' });
    await page.getByTestId('new-course-build').click();

    // Step 2 of 5: Real AI refinement (via mockLoreApi)
    await page.waitForSelector('[data-testid="refined-title"]', { timeout: 10_000 });
    await expect(page.getByTestId('refined-title')).toContainText('Sourdough bread baking');
    await page.getByTestId('refine-input').fill('focus on starter maintenance');
    await page.getByTestId('refine-apply').click();
    await expect(page.getByTestId('refined-summary')).toContainText('focus on starter maintenance');
    await page.waitForTimeout(120);
    await page.screenshot({ path: 'test-results/demo-v2-refine.png' });
    await page.getByTestId('refine-continue').click();

    // Step 3 of 5: Placement quiz (topic-matched)
    await page.waitForSelector('[data-testid="onboard-placement"]', { timeout: 10_000 });
    await page.getByTestId('placement-option-0').click();
    await page.getByTestId('placement-continue').click();

    // Step 4 of 5: Real async Unit 1 build -> ready
    await page.waitForSelector('[data-testid="onboard-building"]', { timeout: 10_000 });
    await expect(page.getByTestId('onboard-to-kit')).toBeEnabled({ timeout: 10_000 });
    await page.getByTestId('onboard-to-kit').click();

    // Step 5 of 5: Custom Your kit (NOT Wireshark!)
    await page.waitForSelector('[data-testid="your-kit-page"]', { timeout: 10_000 });
    await page.waitForTimeout(120);
    await page.screenshot({ path: 'test-results/demo-v2-kit-custom.png' });

    // Start course -> activates real generated course on Path & appears in TopBar switcher dropdown
    await page.getByTestId('kit-start-course').click();
    await page.waitForSelector('[data-testid="path-screen"]', { timeout: 10_000 });
    await page.getByTestId('course-switcher-btn').click();
    await expect(page.getByTestId('course-switcher-menu')).toBeVisible();
    await expect(page.getByTestId('course-option-jp-basics')).toBeVisible();
    await expect(page.getByTestId('course-switcher-new')).toBeVisible();
    await page.waitForTimeout(220);
    await page.screenshot({ path: 'test-results/demo-v3-course-switcher.png' });

    // Switch back to Japanese basics
    await page.getByTestId('course-option-jp-basics').click();
    await expect(page.getByTestId('path-screen')).toContainText('あいさつ · aisatsu');
  });

  test('AI providers page lists all 5 backends and persists selection', async ({ page }) => {
    await mockLoreApi(page);
    await page.goto('/me');
    await page.waitForSelector('[data-testid="me-ai-settings"]', { timeout: 30_000 });
    await page.getByTestId('me-ai-settings').click();

    await page.waitForSelector('[data-testid="ai-settings-page"]', { timeout: 10_000 });
    for (const id of ['local_llama', 'claude', 'chatgpt', 'gemini', 'antigravity']) {
      await expect(page.getByTestId(`provider-card-${id}`)).toBeVisible();
    }
    await page.getByTestId('provider-card-claude').click();
    await page.getByTestId('ai-save-btn').click();
    await expect(page.getByTestId('provider-active-claude')).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/demo-v2-ai-providers.png' });

    await page.reload();
    await page.waitForSelector('[data-testid="provider-active-claude"]', { timeout: 30_000 });
  });

  test('cloud storage settings & Me study check-in persist across reload', async ({ page }) => {
    await page.goto('/me');
    await page.waitForSelector('[data-testid="study-checkin-card"]', { timeout: 30_000 });
    await page.getByTestId('checkin-note').fill('Finished ownership lab');
    await page.getByTestId('checkin-completed').click();
    await expect(page.getByTestId('checkin-status')).toContainText('Completed');

    await page.getByTestId('me-storage-settings').click();
    await page.waitForSelector('[data-testid="storage-settings-page"]', { timeout: 10_000 });
    for (const id of ['nextcloud', 'google_drive', 'onedrive']) {
      await expect(page.getByTestId(`storage-card-${id}`)).toBeVisible();
    }
    await page.getByTestId('storage-enable-toggle').click();
    await page.getByTestId('storage-save-btn').click();
    await expect(page.getByTestId('storage-enabled-nextcloud')).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/demo-v4-storage.png' });

    await page.reload();
    await page.waitForSelector('[data-testid="storage-enabled-nextcloud"]', { timeout: 30_000 });
  });

  test('Your kit renders 5 Wireshark items and updates ticked counter', async ({ page }) => {
    await page.goto('/kit/wireshark');
    await page.waitForSelector('[data-testid="your-kit-page"]', { timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);

    await expect(page.getByTestId('kit-card')).toHaveCount(5);
    await expect(page.getByTestId('kit-counter')).toHaveText('1 of 5 ticked · you can change this later');
    await page.screenshot({ path: 'test-results/phase6-your-kit.png' });

    await page.getByRole('button', { name: 'Toggle Wireshark' }).click();
    await expect(page.getByTestId('kit-counter')).toHaveText('2 of 5 ticked · you can change this later');
  });
});

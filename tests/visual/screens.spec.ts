import { test, expect } from '@playwright/test';
import { finishPracticalStage, passTeachStage, seedJapaneseCourse } from './helpers';

// Phase 3 verification: winding Path (lore-01), Study (lore-06), Library (lore-07),
// Pip tutor, Me quests/stats, and localStorage persistence across reload.

test.describe('Phase 3 screens & persistence', () => {
  test('captures Path, Study, Library, Pip, and Me screens', async ({ page }) => {
    await seedJapaneseCourse(page);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/phase3-path.png' });

    await page.getByRole('button', { name: 'Study' }).click();
    await page.waitForSelector('.study-grid');
    await page.screenshot({ path: 'test-results/phase3-study.png' });

    await page.getByRole('button', { name: 'Library' }).click();
    await page.waitForSelector('.library-list');
    await expect(page.locator('.lib-card')).toHaveCount(4);
    await page.getByRole('button', { name: 'Free', exact: true }).click();
    await expect(page.locator('.lib-card')).toHaveCount(2);
    await page.getByRole('button', { name: 'All', exact: true }).click();
    await page.screenshot({ path: 'test-results/phase3-library.png' });

    await page.getByRole('button', { name: 'Pip', exact: true }).click();
    await page.waitForSelector('.pip-tutor');
    await page.screenshot({ path: 'test-results/phase3-pip.png' });

    await page.getByRole('button', { name: 'Me', exact: true }).click();
    await page.waitForSelector('.quest-list');
    await page.screenshot({ path: 'test-results/phase3-me.png' });
  });

  test('lesson completion persists streak and completed node across reload', async ({ page }) => {
    await page.goto('/kit/japanese');
    await page.waitForSelector('[data-testid="kit-start-course"]', { timeout: 30_000 });
    await page.evaluate(() => localStorage.clear());
    await seedJapaneseCourse(page);

    await expect(page.getByTestId('topbar-streak')).toHaveText('0');
    await page.locator('.path-start').click();
    await page.getByTestId('lesson-start').click();
    await page.waitForSelector('[data-testid="lesson-player"]');
    await passTeachStage(page);

    // Complete Lesson 1.1
    await page.locator('[data-option-index="0"]').click();
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();

    await page.locator('[data-option-index="1"]').click();
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();

    await page.locator('.ta-input').fill('konbanwa');
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();

    await page.locator('.ta-input').fill('konnichiwa');
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();

    for (const [l, r] of [
      [0, 2],
      [1, 0],
      [2, 1],
    ]) {
      await page.locator(`[data-left-index="${l}"]`).click();
      await page.locator(`[data-right-index="${r}"]`).click();
    }
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();
    await finishPracticalStage(page);

    await page.waitForSelector('[data-testid="lesson-complete"]');
    await page.getByTestId('complete-continue').click();
    await page.waitForSelector('.path');

    // Reload and verify persistence!
    await page.reload();
    await page.waitForSelector('.path', { timeout: 30_000 });
    await expect(page.getByTestId('topbar-streak')).toHaveText('1');
    await expect(page.locator('.node-done')).toHaveCount(1);
    await page.locator('.path-start').click();
    await expect(page.getByTestId('lesson-start')).toHaveAttribute('href', '/lesson/1.2');
  });
});

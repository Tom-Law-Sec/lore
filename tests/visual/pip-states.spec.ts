import { test, expect } from '@playwright/test';
import { seedJapaneseCourse } from './helpers';

// Phase 7 verification: all 8 Pip states, one-shot triggers, reduced motion,
// and explicit dark-mode toggle persisted via localStorage.

test.describe('Phase 7 Pip, motion & dark mode', () => {
  test('all 8 Pip states render with exact DOM parts and reduced motion', async ({ page }) => {
    await page.goto('/gallery');
    await page.waitForSelector('.gallery-pip-grid', { timeout: 30_000 });

    const states = [
      'st-idle',
      'st-listening',
      'st-reading',
      'st-thinking',
      'st-talking',
      'st-correct',
      'st-wrong',
      'st-complete',
    ];
    for (const st of states) {
      await expect(page.locator(`.gallery-pip-grid svg.pip.${st}`)).toHaveCount(1);
    }

    await expect(page.locator('.gallery-pip-grid svg.st-listening .waves')).toHaveCount(1);
    await expect(page.locator('.gallery-pip-grid svg.st-reading .page')).toHaveCount(1);
    await expect(page.locator('.gallery-pip-grid svg.st-thinking .d1')).toHaveCount(1);
    await expect(page.locator('.gallery-pip-grid svg.st-correct .spark')).toHaveCount(1);
    await expect(page.locator('.gallery-pip-grid svg.st-complete .wl')).toHaveCount(1);
    await expect(page.locator('.gallery-pip-grid svg.st-complete .wr')).toHaveCount(1);

    // Reduced motion disables animations while keeping still poses.
    const animName = await page
      .locator('.gallery-pip-grid svg.st-idle .body')
      .evaluate((el) => getComputedStyle(el).animationName);
    expect(animName).toBe('none');

    // Trigger demo applies .pip-once and switches Pip state class.
    await page.locator('.gallery-pip-demo').getByRole('button', { name: 'Correct' }).click();
    await expect(page.locator('.gallery-pip-demo svg.pip.st-correct.pip-once')).toHaveCount(1);
    await page.locator('.gallery-pip-demo').getByRole('button', { name: 'Wrong' }).click();
    await expect(page.locator('.gallery-pip-demo svg.pip.st-wrong.pip-once')).toHaveCount(1);
    await page.locator('.gallery-pip-demo').getByRole('button', { name: 'Celebrate' }).click();
    await expect(page.locator('.gallery-pip-demo svg.pip.st-complete.pip-once')).toHaveCount(1);
  });

  test('dark mode toggle updates html[data-theme] and persists across reload', async ({ page }) => {
    await seedJapaneseCourse(page);
    await page.goto('/me');
    await page.waitForSelector('[data-testid="theme-dark"]', { timeout: 30_000 });
    await page.getByTestId('theme-dark').click();
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');

    await page.getByRole('button', { name: 'Path', exact: true }).click();
    await page.waitForSelector('.path');
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/phase7-path-dark.png' });

    await page.reload();
    await page.waitForSelector('.path', { timeout: 30_000 });
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');

    // Clean up so subsequent specs start in light mode.
    await page.evaluate(() => localStorage.removeItem('lore.theme.v1'));
  });
});

import { test, expect } from '@playwright/test';
import { finishPracticalStage, passTeachStage, seedJapaneseCourse } from './helpers';

// Phase 2 gate test (LORE-BUILD.md §17, plan §8): a full lesson plays end-to-end.
// Covers:
//   1. Lesson 1.1 launched from `/` via START (multiple choice, type answer, match pairs)
//      including the Lesson Complete screen (50 XP, 100% accuracy).
//   2. Lesson 2.3 (mixed review — ALL 6 exercise types: multiple choice, tap-to-build,
//      match pairs, fill the blank, type answer, reorder lines) → 60 XP, 100%.
//   3. Wrong-answer feedback sheet (coral, "Not quite").

test.describe('lesson player (Phase 2 gate)', () => {
  test('plays lesson 1.1 from Path to Lesson Complete', async ({ page }) => {
    // The fanfare is the only sound built from sawtooth voices.
    await page.addInitScript(() => {
      const start = OscillatorNode.prototype.start;
      OscillatorNode.prototype.start = function (when?: number) {
        if (this.type === 'sawtooth') (window as any).fanfare = ((window as any).fanfare ?? 0) + 1;
        start.call(this, when);
      };
    });
    await seedJapaneseCourse(page);
    await page.locator('.path-start').click();
    await page.getByTestId('lesson-start').click();
    await page.waitForSelector('[data-testid="lesson-player"]');
    await passTeachStage(page);

    // 1.1-mc-1: hello (daytime) -> index 0 (こんにちは / konnichiwa)
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(100);
    await expect(page.getByTestId('lesson-check')).toBeDisabled();
    await expect(page.getByTestId('phrase-reading').first()).toHaveText('konnichiwa');
    await page.screenshot({ path: 'test-results/demo-lesson-basic-question.png' });
    await page.screenshot({ path: 'test-results/demo-v3-lesson-romaji.png' });
    await page.locator('[data-option-index="0"]').click();
    await expect(page.getByTestId('lesson-check')).toBeEnabled();
    await page.screenshot({ path: 'test-results/demo-lesson-selected.png' });
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await expect(page.getByTestId('feedback-sheet')).toContainText('Correct!');
    await page.screenshot({ path: 'test-results/phase2-lesson-feedback.png' });
    await page.getByTestId('feedback-continue').click();

    // 1.1-mc-2: morning greeting -> index 1 (おはよう)
    await page.locator('[data-option-index="1"]').click();
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 1.1-ta-1: good evening -> konbanwa
    await page.locator('.ta-input').fill('konbanwa');
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 1.1-ta-2: hello -> konnichiwa (mixed case + whitespace checks normalisation)
    await page.locator('.ta-input').fill('  Konnichiwa  ');
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 1.1-mp-1: pairs [(0,2), (1,0), (2,1)]
    for (const [l, r] of [
      [0, 2],
      [1, 0],
      [2, 1],
    ]) {
      await page.locator(`[data-left-index="${l}"]`).click();
      await page.locator(`[data-right-index="${r}"]`).click();
    }
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // Stage 3 practical task (+10 XP bonus)
    await finishPracticalStage(page);

    // Lesson complete screen
    await page.waitForSelector('[data-testid="lesson-complete"]');
    await expect(page.getByTestId('complete-xp')).toHaveText('60');
    await expect(page.getByTestId('complete-accuracy')).toHaveText('100%');
    await expect(page.getByTestId('complete-time')).toHaveText(/^\d+:\d{2}$/);
    expect(await page.evaluate(() => (window as any).fanfare)).toBeGreaterThan(5);
    await page.screenshot({ path: 'test-results/phase2-lesson-complete.png' });

    // Continue returns to Path
    await page.getByTestId('complete-continue').click();
    await page.waitForSelector('.path');
  });

  test('plays lesson 2.3 covering all 6 exercise types', async ({ page }) => {
    await page.goto('/lesson/2.3');
    await page.waitForSelector('[data-testid="lesson-player"]', { timeout: 30_000 });
    await passTeachStage(page);

    // 2.3-mc-1: good morning -> index 1 (おはよう)
    await page.locator('[data-option-index="1"]').click();
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 2.3-ttb-1: expected [0, 1]
    await page.locator('.wb-bank [data-tile-index="0"]').click();
    await page.locator('.wb-bank [data-tile-index="1"]').click();
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 2.3-mp-1: pairs [(0,0), (1,1), (2,2), (3,3)]
    for (const i of [0, 1, 2, 3]) {
      await page.locator(`[data-left-index="${i}"]`).click();
      await page.locator(`[data-right-index="${i}"]`).click();
    }
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 2.3-fb-1: fill blank -> arigatou
    await page.locator('.fb-input').fill('arigatou');
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 2.3-ta-1: type answer -> onegaishimasu
    await page.locator('.ta-input').fill('onegaishimasu');
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // 2.3-rl-1: reorder lines — expected [1, 0]. Starts scrambled as [1, 0] or [0, 1].
    const firstIdx = await page.locator('.rl-row').first().getAttribute('data-line-index');
    if (firstIdx !== '1') {
      await page.locator('.rl-row').nth(1).getByRole('button', { name: 'Move up' }).click();
    }
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'true');
    await page.getByTestId('feedback-continue').click();

    // Complete: 6/6 = 60 XP, 100%
    await page.waitForSelector('[data-testid="lesson-complete"]');
    await expect(page.getByTestId('complete-xp')).toHaveText('60');
    await expect(page.getByTestId('complete-accuracy')).toHaveText('100%');
  });

  test('wrong answer shows coral feedback sheet', async ({ page }) => {
    await page.goto('/lesson/1.1');
    await page.waitForSelector('[data-testid="lesson-player"]', { timeout: 30_000 });
    await passTeachStage(page);
    // Index 1 is wrong for 1.1-mc-1 (correct is 0).
    await page.locator('[data-option-index="1"]').click();
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct', 'false');
    await expect(page.getByTestId('feedback-sheet')).toContainText('Not quite');
    await page.screenshot({ path: 'test-results/demo-lesson-wrong.png' });
  });
});

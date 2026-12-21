import { test, expect } from '@playwright/test';
import { passTeachStage, seedJapaneseCourse } from './helpers';

test('quiz chimes on grading only and remembers mute across reloads', async ({page}) => {
  await page.addInitScript(() => {
    const start = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (when) {
      const notes = document.body.dataset.notes || '';
      document.body.dataset.notes = notes + Math.round(this.frequency.value) + ',';
      start.call(this, when);
    };
  });
  await seedJapaneseCourse(page);
  for (const [choice, notes] of [[0,'523,659,784,'],[1,'392,311,'],[0,null]] as const) {
    await page.goto('/lesson/1.1');
    await page.getByTestId('lesson-player').waitFor();
    await passTeachStage(page);
    const audio = page.getByRole('button',{name:'Quiz sounds'});
    await expect(audio).toHaveAttribute('aria-pressed',String(notes !== null));
    await page.locator('[data-option-index="'+choice+'"]').click();
    expect(await page.locator('body').getAttribute('data-notes')).toBeNull();
    await page.getByTestId('lesson-check').click();
    await expect(page.getByTestId('feedback-sheet')).toBeVisible();
    expect(await page.locator('body').getAttribute('data-notes')).toBe(notes);
    if (choice === 1) await audio.click();
  }
});

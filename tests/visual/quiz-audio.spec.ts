import { test, expect } from '@playwright/test';
import { finishPracticalStage, passTeachStage, seedJapaneseCourse } from './helpers';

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

test('mute survives a storage write failure through lesson completion and repeat reviews', async ({page}) => {
  await seedJapaneseCourse(page);
  await page.addInitScript(() => {
    const write = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === 'lore.quiz.muted') throw new DOMException('Storage full', 'QuotaExceededError');
      write.call(this, key, value);
    };
    const start = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (when) {
      if (this.type === 'sawtooth') document.body.dataset.fanfare = 'played';
      start.call(this, when);
    };
  });
  for (const added of [5, 0]) {
    await page.evaluate(() => localStorage.setItem('lore.checkpoints.v1', JSON.stringify({'1.1':[5,5,5]})));
    await page.goto('/lesson/1.1');
    await expect(page.getByTestId('practical-editor')).toBeVisible();
    const audio = page.getByRole('button', {name:'Quiz sounds'});
    await audio.click();
    await expect(audio).toHaveAttribute('aria-pressed','false');
    await finishPracticalStage(page);
    await expect(page.getByTestId('lesson-complete')).toBeVisible();
    await expect(page.locator('.complete-review-note')).toContainText(added ? '5 new cards ready' : 'No new cards');
    expect(await page.locator('body').getAttribute('data-fanfare')).toBeNull();
    await page.getByTestId('complete-continue').click();
    await expect(page.locator('.path')).toBeVisible();
  }
});

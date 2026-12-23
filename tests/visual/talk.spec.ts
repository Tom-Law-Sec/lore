import { test, expect } from '@playwright/test';
import { seedJapaneseCourse } from './helpers';

test.use({
  permissions: ['microphone'],
  launchOptions: { args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] },
});

const fits = (page) => page.locator('.lesson-main').evaluate(e => e.scrollHeight - e.clientHeight);

for (const [width, height] of [[390, 844], [360, 680]]) test(`language lessons fit ${width}x${height}, with speaking and a call`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  const sent: any[] = [];
  await page.route('**/api/speech', async route => {
    const body = route.request().postDataJSON();
    sent.push(body);
    if (body.free) return route.fulfill({ json: { heard: 'こんにちは' } });
    if (body.audio) return route.fulfill({ json: { heard: body.text, match: true } });
    await route.fulfill({ status: 503 });
  });
  await page.route('**/api/call', route => route.fulfill({ json: { say: 'こんにちは！お元気ですか。', meaning: 'Hello! How are you?' } }));
  await page.goto('/kit/japanese');
  await seedJapaneseCourse(page);
  await page.locator('.path a[href^="/lesson/"]').first().click();
  await expect(page.locator('.lesson-paged')).toBeVisible();

  const next = page.getByTestId('teach-start-quiz');
  let spoke = false, called = false;
  for (let i = 0; i < 60 && await next.isVisible(); i++) {
    expect(await fits(page), `page ${i} scrolls`).toBeLessThanOrEqual(1);
    await page.screenshot({ path: `test-results/talk-page-${i}.png` });
    const sayIt = page.getByRole('button', { name: 'Say it' });
    if (!spoke && await sayIt.count()) {
      await sayIt.click();
      const card = page.getByRole('dialog', { name: 'Say it' });
      await expect(card.locator('.talk-bars i')).toHaveCount(5);
      await page.screenshot({ path: 'test-results/talk-say.png' });
      await card.getByRole('button', { name: 'Tap to speak' }).click();
      await page.waitForTimeout(1500);
      await card.getByRole('button', { name: 'Done' }).click({ timeout: 3000 }).catch(() => {});
      await expect(card.getByText('Nice one!')).toBeVisible({ timeout: 15_000 });
      await expect(card).toHaveCount(0);
      spoke = true;
      continue;
    }
    const callPip = page.locator('[data-call]');
    if (!called && await callPip.count()) {
      await callPip.click();
      const call = page.getByRole('dialog', { name: 'Call with Pip' });
      await call.getByRole('button', { name: 'Start call' }).click();
      await expect(call.getByText('Hello! How are you?')).toBeVisible();
      await expect(call.getByText('Your turn')).toBeVisible();
      await page.waitForTimeout(1500);
      await call.getByRole('button', { name: 'Done' }).click({ timeout: 3000 }).catch(() => {});
      await expect(call.getByText('You: こんにちは')).toBeVisible({ timeout: 15_000 });
      await page.screenshot({ path: 'test-results/talk-call.png' });
      await call.getByRole('button', { name: 'Close' }).click();
      called = true;
    }
    await next.click();
    await page.waitForTimeout(80);
  }
  expect([spoke, called]).toEqual([true, true]);
  await expect(page.getByTestId('lesson-check')).toBeVisible();
  await page.screenshot({ path: 'test-results/talk-quiz.png' });
  expect(await fits(page), 'first question scrolls').toBeLessThanOrEqual(1);
  expect(sent.some(b => b.audio && !b.free)).toBe(true);
});

import { test, expect } from '@playwright/test';
import { seedJapaneseCourse } from './helpers';

// Native Android is stood in for here. It checks the app's half of the bridge.
test('the app sends widgets its data and applies a widget rating once', async ({ page }) => {
  await page.addInitScript(() => {
    const sent: any[] = [];
    const bridge: any = { postMessage: (m: string) => sent.push(JSON.parse(m)) };
    Object.assign(window, { LoreWidgets: bridge, sent });
  });
  await seedJapaneseCourse(page);
  await expect.poll(() => page.evaluate(() => (window as any).sent.filter((m: any) => m.type === 'snapshot').pop()?.courses[0]?.cards.length)).toBeGreaterThan(0);
  const card = await page.evaluate(() => (window as any).sent.filter((m: any) => m.type === 'snapshot').pop().courses[0].cards[0].id);
  const rate = () => page.evaluate(id => (window as any).LoreWidgets.onmessage({ data: JSON.stringify({
    type: 'open', path: '/study', course: '', reviews: [{ id: 'r1', card: id, rating: 3, ts: Math.floor(Date.now() / 1000) }],
  }) }), card);
  const reps = () => page.evaluate(id => JSON.parse(localStorage.getItem('lore.srs_deck.v1')!).find((c: any) => c.card_id === id).reps, card);
  await rate();
  await expect.poll(reps).toBe(1);
  await expect(page).toHaveURL(/\/study$/);
  await expect.poll(() => page.evaluate(() => (window as any).sent.some((m: any) => m.type === 'applied' && m.ids[0] === 'r1'))).toBe(true);
  await rate();
  await page.waitForTimeout(500);
  expect(await reps()).toBe(1);
});

import { test, expect } from '@playwright/test';
import { join } from 'node:path';
import { seedJapaneseCourse } from './helpers';

test('the widget bridge only publishes while connected and forgets late taps', async ({page})=>{
  await page.route('**/widget-fixture', r=>r.fulfill({contentType:'text/html', body:'<main></main>'}));
  await page.goto('/widget-fixture');
  await page.evaluate(()=>{
    const sent:any[]=[];
    const bridge={postMessage:(json:string)=>sent.push(JSON.parse(json))};
    Object.assign(window,{sent,LoreWidgets:bridge,taps:0});
    window.addEventListener('lore-widget',()=>{(window as any).taps++;});
    localStorage.setItem('lore.game_state.v1', JSON.stringify({daily_xp:12}));
  });
  await page.addScriptTag({path:join(__dirname,'../../lore-web/widgets.js')});
  const messages=()=>page.evaluate(()=>(window as any).sent.map((m:any)=>m.type));
  await page.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
  expect(await messages()).toEqual([]);
  await page.evaluate(()=>{
    const w=window as any;
    w.loreWidgetsReady();
    localStorage.setItem('lore.game_state.v1', JSON.stringify({daily_xp:24}));
    w.loreWidgetsLock();
    document.dispatchEvent(new Event('visibilitychange'));
    w.LoreWidgets.onmessage({data:JSON.stringify({type:'open',path:'/study'})});
    localStorage.setItem('lore.game_state.v1', JSON.stringify({daily_xp:36}));
  });
  await page.waitForTimeout(900); // longer than the 800 ms snapshot debounce
  expect(await messages()).toEqual(['ready','snapshot','lock']);
  await page.evaluate(()=>(window as any).loreWidgetsReady());
  expect(await messages()).toEqual(['ready','snapshot','lock','ready','snapshot']);
  expect(await page.evaluate(()=>(window as any).taps)).toBe(0);
  expect(await page.evaluate(()=>(window as any).sent.at(-1).xp)).toBe(36);
});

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

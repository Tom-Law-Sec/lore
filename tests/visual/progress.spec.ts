import { test, expect } from '@playwright/test';
import { mockLoreApi } from './helpers';

test('devices merge offline completions and retry a lost acknowledgement once',async ({browser,baseURL})=>{
  const web=await browser.newPage({baseURL,serviceWorkers:'block'});
  const phone=await browser.newPage({baseURL,viewport:{width:390,height:844},serviceWorkers:'block'});
  let revision=0, data:any;
  const receipts=new Set<string>();
  let drop=false, offline=false;
  try {
    for(const page of [web,phone]){
      await mockLoreApi(page);
      await page.route('**/api/progress',async route=>{
        if(page===phone&&offline)return route.abort();
        if(route.request().method()==='GET'){
          if(!data){
            const game=await page.evaluate(()=>JSON.parse(localStorage.getItem('lore.game_state.v1')!));
            data={game,active:'',watched:[],deck:[],clips:{},checkpoints:{}};
          }
          return route.fulfill({json:{revision,data}});
        }
        const body=route.request().postDataJSON();
        if(!receipts.has(body.mutation)){
          if(body.revision!==revision)return route.fulfill({status:409});
          receipts.add(body.mutation);
          data=body.data;
          revision++;
          if(drop){drop=false;return route.abort();}
        }
        return route.fulfill({status:204});
      });
      await page.goto('/me');
      await expect(page.getByTestId('sync-status')).toContainText('Progress synced');
    }
    const complete=async (page:typeof web,id:string)=>page.evaluate(id=>{
      const key='lore.game_state.v1';
      const game=JSON.parse(localStorage.getItem(key)!);
      game.completed_lessons.push(id);
      game.xp+=20;
      localStorage.setItem(key,JSON.stringify(game));
      localStorage.setItem('lore.study.attempts.v1', JSON.stringify({
        [id]:['example','Fractions',id==='online',70,Date.now()]
      }));
      dispatchEvent(new Event('online'));
    },id);
    offline=true;
    await complete(phone,'offline');
    await expect(phone.getByTestId('sync-status')).toContainText('retry');
    drop=true;
    await complete(web,'online');
    await expect(web.getByTestId('sync-status')).toContainText('retry');
    await web.evaluate(()=>dispatchEvent(new Event('online')));
    await expect(web.getByTestId('sync-status')).toContainText('Progress synced');
    offline=false;
    await phone.evaluate(()=>dispatchEvent(new Event('online')));
    await expect.poll(()=>data.game.xp).toBe(40);
    await web.evaluate(()=>dispatchEvent(new Event('focus')));
    await expect.poll(()=>web.evaluate(()=>JSON.parse(localStorage.getItem('lore.game_state.v1')!).completed_lessons))
      .toEqual(['offline','online']);
    expect(data.game.xp).toBe(40);
    expect(Object.keys(data.study).sort()).toEqual(['offline','online']);
    await expect.poll(()=>web.evaluate(()=>Object.keys(JSON.parse(localStorage.getItem('lore.study.attempts.v1')!)).sort()))
      .toEqual(['offline','online']);
  } finally {await web.close();await phone.close();}
});

test('damaged local progress is set aside and the server copy survives', async ({ page }) => {
  await mockLoreApi(page);
  let revision = 1;
  let data: any;
  await page.route('**/api/progress', async route => {
    if (route.request().method() === 'GET') {
      if (!data) return route.fulfill({ status: 503 });
      return route.fulfill({ json: { revision, data } });
    }
    data = route.request().postDataJSON().data;
    revision++;
    return route.fulfill({ status: 204 });
  });
  await page.goto('/me');
  await page.waitForFunction(() => localStorage.getItem('lore.game_state.v1'));
  const game = await page.evaluate(() => JSON.parse(localStorage.getItem('lore.game_state.v1')!));
  const card = { card_id: 'lesson-x-1', front: 'q', back: 'a', hint: null, unit_id: '1', source_id: 'lesson',
    memory: null, scheduled_days: 0, due_ts: 1, last_review_ts: null, reps: 0, lapses: 0 };
  data = { game: { ...game, xp: 500, gems: 40 }, active: '', watched: [], deck: [card, { ...card, card_id: 'lesson-y-1' }], clips: {}, checkpoints: {} };
  const sync = async () => {
    await page.evaluate(() => dispatchEvent(new Event('online')));
    await expect(page.getByTestId('sync-status')).toContainText('Progress synced');
  };
  await sync();
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('lore.game_state.v1')!).xp)).toBe(500);

  // One device opens a chest and deletes a course. Both changes must reach the server.
  const saves = data.game.streak_freezes;
  await page.evaluate(() => {
    const g = JSON.parse(localStorage.getItem('lore.game_state.v1')!);
    g.claimed_chests.push('chest-1');
    g.streak_freezes += 1;
    localStorage.setItem('lore.game_state.v1', JSON.stringify(g));
    const deck = JSON.parse(localStorage.getItem('lore.srs_deck.v1')!);
    localStorage.setItem('lore.srs_deck.v1', JSON.stringify(deck.filter((c: any) => c.card_id !== 'lesson-y-1')));
  });
  await sync();
  await expect.poll(() => data.deck.map((c: any) => c.card_id)).toEqual(['lesson-x-1']);
  expect(data.game.streak_freezes).toBe(saves + 1);

  await page.evaluate(() => localStorage.setItem('lore.game_state.v1', '{"xp":'));
  await page.reload();
  await sync();
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('lore.game_state.v1')!).xp)).toBe(500);
  expect(data.game.xp).toBe(500);
  expect(data.deck).toHaveLength(1);
  expect(await page.evaluate(() => localStorage.getItem('lore.game_state.v1.damaged'))).toBe('{"xp":');
});

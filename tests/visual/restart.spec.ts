import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';

test('a configured restart clears only this course, once per browser', async ({page})=>{
  const js=readFileSync('../../lore-web/courses.js','utf8');
  await page.route('**/restart-test',r=>r.fulfill({contentType:'text/html',body:'<meta name="lore-restart-course" content="rust" data-revision="1"><body></body>'}));
  await page.goto('/restart-test');
  await page.evaluate(()=>{
    localStorage.setItem('lore.courses.v1',JSON.stringify({courses:[{id:'rust',units:[{lessons:[{id:'rust-1.1',teach_cards:[{video:{id:'intro'}}]}]}]}]}));
    localStorage.setItem('lore.game_state.v1',JSON.stringify({completed_lessons:['rust-1.1','other'],claimed_chests:['chest-rust-1','chest-next-1'],xp:75}));
    localStorage.setItem('lore.srs_deck.v1',JSON.stringify([{card_id:'lesson-rust-1.1-ex'},{card_id:'other'}]));
    localStorage.setItem('lore.watched_videos.v1','["intro","other"]');
  });
  await page.addScriptTag({content:js});
  const read=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('lore.game_state.v1')!));
  expect(await read()).toEqual({completed_lessons:['other'],claimed_chests:['chest-next-1'],xp:75});
  expect(await page.evaluate(()=>localStorage.getItem('lore.srs_deck.v1'))).toBe('[{"card_id":"other"}]');
  expect(await page.evaluate(()=>localStorage.getItem('lore.watched_videos.v1'))).toBe('["other"]');
  await page.evaluate(()=>localStorage.setItem('lore.game_state.v1','{"completed_lessons":["rust-1.1"]}'));
  await page.reload();
  await page.addScriptTag({content:js});
  expect((await read()).completed_lessons).toEqual(['rust-1.1']);
});

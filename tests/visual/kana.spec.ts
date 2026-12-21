import {test, expect} from '@playwright/test';
import {mockLoreApi} from './helpers';
test('Kana drill stays on one row, plays recorded sounds and offers writing support',async({page})=>{
  await mockLoreApi(page);
  await page.goto('/study');
  const requests:string[]=[];
  page.on('request',req=>{if(req.url().includes('/kana/') || req.url().includes('/api/speech')) requests.push(req.url());});
  await page.evaluate(()=>{
    document.body.insertAdjacentHTML('beforeend','<div class="voice-tools" data-mode="example" data-course="Japanese" data-level="Beginner" data-intro="true" data-text="かきくけこ"></div>');
  });
  const drill=page.locator('.sound-drill').last();
  await expect(drill).toBeVisible();
  await drill.getByPlaceholder('Kana or romaji').fill('かきこけこ');
  await drill.getByText('Check writing').click();
  await expect(drill).toContainText('Sound 3 is く (ku)');
  await drill.getByPlaceholder('Kana or romaji').fill('ka ki ku ke ko');
  await drill.getByText('Check writing').click();
  await expect(drill).toContainText('That matches');
  await drill.getByText('Trace a character').click();
  await expect(drill.locator('canvas')).toBeVisible();
  await drill.getByText('く · ku').click();
  await expect(page.locator('.voice-tools').last()).not.toContainText('Audio could not play');
  const audio=await page.request.get('/kana/ku.wav');
  expect((await audio.body()).subarray(0,4).toString()).toBe('RIFF');
  await expect.poll(()=>requests.some(r=>r.endsWith('/kana/ku.wav'))).toBeTruthy();
  expect(requests.some(r=>r.includes('/api/speech'))).toBeFalsy();
  await expect(page.locator('.practice-dialogue')).toHaveCount(0);
});

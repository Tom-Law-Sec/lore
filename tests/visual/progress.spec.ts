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
  } finally {await web.close();await phone.close();}
});

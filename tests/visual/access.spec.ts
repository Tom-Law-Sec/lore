import {test, expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

// Test the session client in isolation, including two tabs sharing one device.
const script = readFileSync(join(__dirname, '../../lore-web/access.js'), 'utf8');
const slot = 'lore.session.v1';
const original = 'a'.repeat(64);
const paired = 'b'.repeat(64);
const fixture = '<button data-lock-server>Disconnect</button><script src="/access.js"></script>'+
  '<script>window.loreBoot(()=>document.body.dataset.ready="yes")</script>';

test.beforeEach(async ({context, baseURL})=>{
  await context.route('**/*', route=>{
    const path = new URL(route.request().url()).pathname;
    if(path==='/access.js')return route.fulfill({contentType:'text/javascript',body:script});
    if(path==='/api/session')return route.fulfill({json:{session:paired}});
    if(path==='/api/logout')return route.fulfill({status:204});
    if(path.startsWith('/api/'))return route.fulfill({status:route.request().headers().authorization?200:401});
    return route.fulfill({contentType:'text/html',body:fixture});
  });
  await context.addInitScript(({slot,original,host})=>{
    if(!localStorage.getItem('seed')){
      localStorage.setItem(slot, JSON.stringify({host, token:original}));
      localStorage.setItem('seed','1');
    }
  },{slot,original,host:new URL(baseURL!).origin});
});

test('disconnect locks other tabs even without an API round trip',async({page,context})=>{
  const second=await context.newPage();
  for(const tab of [page,second]){
    await tab.goto('/');
    await expect(tab.locator('body')).toHaveAttribute('data-ready','yes');
  }
  await page.getByText('Disconnect').click();
  await expect(second.getByRole('dialog')).toBeVisible();
});

test('a late 401 cannot erase a newly paired session',async({page})=>{
  let release!:()=>void;
  const delayed=new Promise<void>(resolve=>{release=resolve;});
  await page.route('**/api/slow',async route=>{
    await delayed;
    await route.fulfill({status:401});
  });
  await page.goto('/');
  await expect(page.locator('body')).toHaveAttribute('data-ready','yes');
  const sent=page.waitForRequest('**/api/slow');
  const finished=page.evaluate(()=>fetch('/api/slow').then(r=>r.status));
  await sent;
  await page.evaluate(({slot,paired})=>{
    localStorage.setItem(slot,JSON.stringify({host:location.origin,token:paired}));
  },{slot,paired});
  release();
  expect(await finished).toBe(401);
  expect(await page.evaluate(slot=>!!localStorage.getItem(slot),slot)).toBe(true);
});

test('failed logout stays locked on offline reload',async({page})=>{
  await page.goto('/');
  await expect(page.locator('body')).toHaveAttribute('data-ready','yes');
  await page.route('**/api/**',route=>route.abort());
  await page.getByText('Disconnect').click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(page.locator('body')).not.toHaveAttribute('data-ready','yes');
});

test('disconnect still removes the session when storage is full',async({page})=>{
  await page.goto('/');
  await expect(page.locator('body')).toHaveAttribute('data-ready','yes');
  await page.evaluate(slot=>{
    const set=Storage.prototype.setItem;
    Storage.prototype.setItem=function(key,value){
      if(localStorage.getItem(slot))throw new DOMException('Full','QuotaExceededError');
      set.call(this,key,value);
    };
  },slot);
  await page.getByText('Disconnect').click();
  await expect(page.getByRole('dialog')).toBeVisible();
  expect(await page.evaluate(slot=>localStorage.getItem(slot),slot)).toBeNull();
});

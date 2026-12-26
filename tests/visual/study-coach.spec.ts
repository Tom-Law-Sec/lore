import {test, expect} from '@playwright/test';
import {mockLoreApi} from './helpers';

test('practice from notes keeps working, requires approval and records only the first try',async({page})=>{
  await mockLoreApi(page);
  const sent:any[]=[];
  await page.route('**/api/ai/study',route=>{
    const data=route.request().postDataJSON();sent.push(data);
    return route.fulfill({json:{explanation:'Halves are equal parts.',question:'What is half of 8?',
      route:['Find equal parts','Count the objects in each part'],
      verdict:data.action==='check'?(data.response==='4'?'correct':'retry'):'',
      quote:'two equal parts'}});
  });
  await page.goto('/study');
  await page.locator('.study-ask-input').fill('Fractions');
  await page.locator('.study-ask-input').press('Enter');
  const box=page.locator('dialog.studio');
  const press=(name:string)=>box.getByRole('button',{name,exact:true}).click();
  await expect(box.getByLabel('Topic or skill')).toHaveValue('Fractions');
  await box.getByText('Use my own study material').click();
  await box.getByLabel('Study file').setInputFiles({name:'notes.md',mimeType:'text/markdown',buffer:Buffer.from('Divide into two equal parts.')});
  await expect(box.getByLabel('Preview and edit the excerpt')).toHaveValue('Divide into two equal parts.');
  expect(sent).toHaveLength(0);
  await press('Plan my session');
  await expect(box.getByText('What is half of 8?')).toHaveCount(0);
  await press('Start practice');
  expect(sent[0].source).toEqual('Divide into two equal parts.');
  await box.getByLabel('Your answer or working').fill('2');
  await press('Hint');
  await expect(box.getByLabel('Your answer or working')).toHaveValue('2');
  await press('Check answer');
  await expect(box.getByText('Show solution')).toBeVisible();
  await box.getByLabel('Your answer or working').fill('4');
  await press('Check answer');
  await expect(box.getByRole('button',{name:'Continue'})).toBeVisible();
  await press('Finish');
  await expect(box.getByText('0 of 1 correct on the first attempt.')).toBeVisible();
  await press('Review another topic');
  await press('Needs work');
  await expect(box.getByText('0 of 1 correct · Review')).toBeVisible();
  const attempts=await page.evaluate(()=>localStorage.getItem('lore.study.attempts.v1')!);
  expect(Object.values(JSON.parse(attempts))).toHaveLength(1);
  expect(attempts).not.toContain('two equal parts');
  expect(await box.evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
});

test('pasted working survives a model error and a new session can be started',async({page})=>{
  await mockLoreApi(page);
  await page.route('**/api/ai/study',route=>route.fulfill({status:503,json:{error:'No teacher'}}));
  await page.goto('/study');
  await page.locator('[data-study-start]').click();
  const box=page.locator('dialog.studio');
  await box.getByRole('button',{name:'Check my work'}).click();
  await box.getByLabel('Question or problem').fill('What is half of ten?');
  await box.getByLabel('Your working').fill('Ten divided by two');
  await box.getByRole('button',{name:'Check working'}).click();
  await expect(box.getByText('No teacher')).toBeVisible();
  await expect(box.getByLabel('Your working')).toHaveValue('Ten divided by two');
  await box.getByText('Close',{exact:true}).click();
  await page.locator('[data-study-start]').click();
  await expect(box.getByLabel('Your working')).toHaveValue('Ten divided by two');
});

test('dictation is ungraded and only inserted into the existing Pip draft',async({page})=>{
  await mockLoreApi(page);
  let asked=false;
  await page.route('**/api/ai/tutor',route=>{asked=true;return route.abort()});
  await page.goto('/pip');
  const field=page.getByTestId('pip-tab-input');
  await field.fill('Please');
  await page.evaluate(()=>{
    const w=window as any;
    w.loreVoice.pcm=async()=>'voice';
    w.loreVoice.request=async(payload:any)=>({heard:payload.free?'explain this':'graded'});
    Object.defineProperty(navigator,'mediaDevices',{value:{getUserMedia:async()=>({getTracks:()=>[]})}});
    w.MediaRecorder=class{
      state='inactive';onstop=()=>{};
      start(){this.state='recording'}
      stop(){this.state='inactive';this.onstop()}
    };
  });
  const control=page.locator('[data-mic-for=tutor]');
  await control.getByText('Dictate').click();
  await control.getByText('Finish').click();
  await expect(field).toHaveValue('Please explain this');
  expect(asked).toBe(false);
});

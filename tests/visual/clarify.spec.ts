import {test, expect, type Page} from '@playwright/test';
import {mockLoreApi, passTeachStage} from './helpers';

type Turn = {
  message:string, current_context:string, history:[string,string][],
  is_active_quiz:boolean, want_diagram:boolean
};

async function setup(page:Page, lesson='1.1') {
  const turns:Turn[]=[];
  await mockLoreApi(page);
  page.on('request', request=>{
    if(request.method()==='POST' && request.url().endsWith('/api/ai/tutor')){
      turns.push(request.postDataJSON());
    }
  });
  await page.goto('/lesson/'+lesson);
  await page.getByTestId('lesson-player').waitFor();
  return {
    turns, drawer:page.getByTestId('pip-help-drawer'),
    ask:page.getByTestId('pip-drawer-send'),
    input:page.getByTestId('pip-drawer-input'),
    open:()=>page.getByTestId('lesson-tap-pip').first().click(),
    close:()=>page.getByTestId('pip-drawer-close').click(),
  };
}

test('a practice check keeps the solution behind confirmation and the conversation on this task',async({page})=>{
  const {turns,drawer,ask,input,open,close}=await setup(page);
  await open();
  await drawer.getByText('Check my working',{exact:true}).click();
  await expect(ask).toBeDisabled();
  await input.fill('My exercise is 8 / 2.\nI split the eight into pairs.');
  await ask.click();
  const solution=drawer.getByText('Request worked solution');
  await solution.click();
  await drawer.getByText('Keep trying').click();
  await expect(solution).toBeVisible();
  expect(turns).toHaveLength(1);
  await solution.click();
  await drawer.getByText('Yes, show me').click();
  await expect(drawer.locator('.pip-msg-bot')).toHaveCount(2);
  expect(turns[1].history[0][0]).toContain('I split the eight');
  expect(turns[1].message).toContain('worked solution');
  await close();
  await passTeachStage(page);
  await open();
  await expect(drawer.locator('.pip-msg-bot')).toHaveCount(0);
  await expect(solution).toHaveCount(0);
  await drawer.getByText('Hint',{exact:true}).click();
  await ask.click();
  await expect(drawer.locator('.pip-msg-bot')).toHaveCount(1);
  expect(turns[2]).toMatchObject({history:[],is_active_quiz:true});
  expect(turns[2].message).toContain('one small hint');
});

test('asking about a typed exercise preserves the original and only shares it on request',async({page})=>{
  await page.setViewportSize({width:360,height:640});
  const {turns,drawer,ask,input,open,close}=await setup(page,'2.3');
  await passTeachStage(page);
  const next=async()=>{
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();
  };
  await page.locator('[data-option-index="1"]').click();
  await next();
  for(const i of [0,1])await page.locator('.wb-bank [data-tile-index="'+i+'"]').click();
  await next();
  for(const i of [0,1,2,3]){
    await page.locator('[data-left-index="'+i+'"]').click();
    await page.locator('[data-right-index="'+i+'"]').click();
  }
  await next();
  const answer=page.locator('.fb-input');
  await answer.fill('arigat');
  await open();
  await drawer.getByText('Clarify',{exact:true}).click();
  await ask.click();
  await expect(drawer.locator('.pip-msg-bot')).toHaveCount(1);
  expect(JSON.stringify(turns[0])).not.toContain('arigat');
  expect(turns[0].message).toContain('Restate');
  await drawer.getByText('Check my working',{exact:true}).click();
  await drawer.getByText('Use my draft for review').click();
  await expect(input).toHaveValue('arigat');
  expect(turns).toHaveLength(1);
  await input.fill('arigat — I am unsure about the ending.');
  await ask.click();
  await expect(drawer.locator('.pip-msg-bot')).toHaveCount(2);
  expect(turns[1].message).toContain('I am unsure');
  expect(turns[1].is_active_quiz).toBe(true);
  expect(turns[1].history).toHaveLength(1);
  await expect(drawer.getByText('Request worked solution')).toHaveCount(0);
  await input.fill('One more thing');
  await close();
  await expect(answer).toHaveValue('arigat');
  await open();
  await expect(input).toHaveValue('One more thing');
  expect(await drawer.evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
  await close();
  await answer.fill('arigatou');
  await page.getByTestId('lesson-check').click();
  await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct','true');
});

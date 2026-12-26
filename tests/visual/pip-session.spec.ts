import {test, expect, type Page} from '@playwright/test';
import {mockLoreApi} from './helpers';

function reply(question: string) {
  return {
    headline: 'Pip', explanation: 'Worked through ' + question,
    guiding_question: 'What next?', refused_direct_answer: false,
    guardrail_notice: '', grounded_in_completed: [], diagram: null,
  };
}

async function ask(page: Page, message: string) {
  await page.getByTestId('pip-tab-input').fill(message);
  await page.getByTestId('pip-tab-send').click();
}

test.beforeEach(async ({page}) => {
  await mockLoreApi(page);
  await page.goto('/pip');
  await expect(page.getByTestId('pip-tab-input')).toBeVisible();
});

test('Stop aborts only the waiting reply and preserves the newer draft', async ({page}) => {
  let release!: () => void;
  const hold = new Promise<void>(resolve => {release = resolve;});
  await page.route('**/api/ai/tutor', async route => {
    const {message} = route.request().postDataJSON();
    if (message === 'First') await hold;
    await route.fulfill({json:reply(message)});
  });
  const field = page.getByTestId('pip-tab-input');
  const sent = page.waitForRequest('**/api/ai/tutor');
  await ask(page, 'First');
  const first = await sent;
  await field.fill('Second');
  const aborted = page.waitForEvent('requestfailed', req => req === first);
  await page.getByRole('button', {name:'Stop',exact:true}).click();
  await aborted;
  await expect(field).toHaveValue('Second');
  await expect(page.locator('.pip-unsent')).toContainText('First');
  await page.getByTestId('pip-tab-send').click();
  release();
  await expect(page.getByTestId('pip-tab-reply')).toContainText('Worked through Second');
  await page.getByRole('button', {name:'Restore draft'}).click();
  await expect(field).toHaveValue('First');
});

test('a failed question can be swapped with a newer draft and recovered after reload', async ({page}) => {
  let fail!: () => void;
  const hold = new Promise<void>(resolve => {fail = resolve;});
  await page.route('**/api/ai/tutor',async route=>{
    await hold;
    await route.fulfill({status:503,json:{error:'No provider'}});
  });
  await ask(page,'Explain the first step');
  const field=page.getByTestId('pip-tab-input');
  await field.fill('Keep this');
  fail();
  await expect(page.getByTestId('pip-tab-error')).toBeVisible();
  await page.reload();
  await expect(field).toHaveValue('Keep this');
  await page.getByRole('button',{name:'Restore draft'}).click();
  await expect(field).toHaveValue('Explain the first step');
  await expect(page.locator('.pip-unsent')).toContainText('Keep this');
});

test('chat context is bounded, separate, reopenable and removable',async ({page})=>{
  const histories: string[][][]=[];
  await page.route('**/api/ai/tutor',async route=>{
    const {message, history}=route.request().postDataJSON();
    histories.push(history);
    await route.fulfill({json:reply(message)});
  });
  const answer=page.getByTestId('pip-tab-reply');
  for(let i=0;i<10;i++){
    await ask(page,'Step '+i);
    await expect(answer).toContainText('Worked through Step '+i);
  }
  expect(histories[9]).toHaveLength(8);
  expect(histories[9][0][0]).toContain('Step 0');
  expect(histories[9][7][0]).toBe('Step 8');
  await page.getByRole('button',{name:'New chat'}).click();
  await ask(page,'Other question');
  await expect(answer).toContainText('Other question');
  expect(histories[10]).toEqual([]);
  await page.reload();
  const picker=page.getByLabel('Recent chats for this course on this device');
  await picker.selectOption({label:'Step 0'});
  await expect(answer).toContainText('Worked through Step 9');
  await page.getByText('Recent questions on this device').click();
  await page.getByRole('button',{name:'Clear conversation'}).click();
  await expect(answer).toHaveCount(0);
  await picker.selectOption({label:'Other question'});
  await expect(answer).toContainText('Other question');
  await expect(picker.locator('option')).toHaveCount(1);
});

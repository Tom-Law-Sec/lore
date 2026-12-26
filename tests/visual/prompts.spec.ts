import {test, expect} from '@playwright/test';
import {mockLoreApi} from './helpers';

test('filter and fill a prompt safely, keeping existing draft text without sending',async ({page})=>{
  await mockLoreApi(page);
  let requests=0;
  page.on('request',req=>{if(req.url().endsWith('/api/ai/tutor'))requests++;});
  await page.setViewportSize({width:360,height:680});
  await page.goto('/pip');
  const field=page.getByTestId('pip-tab-input');
  await field.fill('Keep this first');
  await page.locator('[data-pip-prompts]').click();
  const dialog=page.locator('.prompt-dialog');
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Filter prompts').selectOption({label:'Practice'});
  await expect(dialog.getByText('Printable study guide')).toHaveCount(0);
  await dialog.getByLabel('Search prompts').fill('step by step');
  await expect(dialog.locator('.prompt-row')).toHaveCount(0);
  await dialog.getByLabel('Search prompts').fill('step');
  await dialog.getByRole('button',{name:/Solve one step/}).click();
  await expect(dialog.getByText('Add to draft')).toBeDisabled();
  await dialog.getByLabel('Problem').fill('Read <img src=x> literally\nQuestion two');
  await dialog.getByLabel('My working so far').fill('A < B');
  await expect(dialog.locator('.prompt-preview img')).toHaveCount(0);
  await expect(dialog.locator('.prompt-preview')).toContainText('Read <img src=x> literally');
  expect(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
  await dialog.getByText('Add to draft').click();
  await expect(dialog).toHaveCount(0);
  await expect(field).toHaveValue(/^Keep this first\n\nHere is the problem\nRead <img src=x> literally\nQuestion two/);
  await page.locator('[data-pip-prompts]').click();
  await expect(dialog.locator('.prompt-row').first()).toContainText('Solve one step');
  await dialog.getByLabel('Sort prompts').selectOption({label:'Most used'});
  await expect(dialog.locator('.prompt-row').first()).toContainText('Solve one step');
  await dialog.getByLabel('Sort prompts').selectOption({label:'A–Z'});
  await expect(dialog.locator('.prompt-row').first()).toContainText('Build a revision plan');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  expect(requests).toBe(0);
});

test('template links share only a known slug, never the filled prompt',async ({page})=>{
  await mockLoreApi(page);
  await page.addInitScript(()=>{
    Object.defineProperty(navigator,'clipboard',{value:{
      writeText:async(value:string)=>{document.body.dataset.copied=value;},
    }});
  });
  await page.goto('/pip?prompt=handoff&text=ignored#private');
  const dialog=page.locator('.prompt-dialog');
  await expect(dialog).toBeVisible();
  const goal=dialog.getByLabel('Next learning goal');
  await expect(goal).toHaveValue('');
  await goal.fill('Something personal');
  await dialog.getByText('Copy prompt',{exact:true}).click();
  await expect(page.locator('body')).toHaveAttribute('data-copied',/Something personal/);
  await dialog.getByText('Copy link',{exact:true}).click();
  const link=new URL('/pip?prompt=handoff',page.url()).href;
  await expect(page.locator('body')).toHaveAttribute('data-copied',link);
  await page.goto(link);
  await expect(goal).toHaveValue('');
  await page.goto('/pip?prompt=unknown');
  await expect(page.locator('[data-pip-prompts]')).toBeVisible();
  await expect(dialog).toHaveCount(0);
});

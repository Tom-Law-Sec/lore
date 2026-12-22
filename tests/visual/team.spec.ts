import {test,expect} from '@playwright/test';
import {mockLoreApi} from './helpers';

test('teaching team persists selected subscription lead and limited review scopes',async({page})=>{
  await mockLoreApi(page);
  let settings={lead:'',reviewers:[],scopes:[],brief:'',subject:''};
  await page.route('**/api/ai/team',async route=>{
    if(route.request().method()==='PUT'){
      settings=route.request().postDataJSON();
      return route.fulfill({status:204});
    }
    return route.fulfill({json:{settings,report:'',codex:true,agy:true}});
  });
  await page.goto('/settings/ai');
  const team=page.getByTestId('teaching-team');
  await team.getByLabel('Lead teacher').selectOption('codex');
  await expect(team.getByRole('checkbox',{name:'ChatGPT · Codex'})).toBeDisabled();
  await team.getByLabel('Local model').check();
  await team.getByRole('checkbox',{name:'Google Antigravity'}).check();
  await team.getByLabel('Language practice').check();
  await team.getByRole('button',{name:'Save teaching team'}).click();
  await expect(team.getByRole('status').last()).toContainText('Team saved');
  expect(settings).toMatchObject({lead:'codex',reviewers:['agy','local_llama'],scopes:['dialogue']});
  await page.reload();
  await expect(team.getByLabel('Lead teacher')).toHaveValue('codex');
  await expect(team.getByLabel('Language practice')).toBeChecked();
  await expect(team.getByLabel('Ask Pip')).not.toBeChecked();
  expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test('existing course can find and filter paid resources without a rebuild',async({page})=>{
  await mockLoreApi(page);
  const c={id:'materials',topic:'Algebra',title:'Algebra',level:'Beginner',units:[],library_items:[],kit_items:[]};
  await page.addInitScript(c=>localStorage.setItem('lore.courses.v1',JSON.stringify({courses:[c],active_course_id:c.id})),c);
  await page.route('**/api/courses',r=>r.fulfill({json:[c]}));
  await page.route('**/api/courses/materials/materials',r=>r.fulfill({json:[
    {title:'Algebra book',kind:'Books',cost:'PAID',level:'All',desc:'Worked examples',url:'https://example.org/book'},
    {title:'Learn algebra',kind:'Practice',cost:'CHECK ACCESS',level:'All',desc:'Exercises',url:'https://example.org/test'}
  ]}));
  await page.goto('/library');
  await page.getByTestId('more-materials').click();
  await expect(page.getByText('Added 2 more resources.')).toBeVisible();
  await page.getByRole('button',{name:'Paid',exact:true}).click();
  await expect(page.locator('.lib-title')).toHaveText('Algebra book');
  await page.getByRole('button',{name:'Check access',exact:true}).click();
  await expect(page.locator('.lib-title')).toHaveText('Learn algebra');
});

test('subscription prompts use provider pages and keep one-time codes out of storage',async({page})=>{
  await mockLoreApi(page);
  await page.route('**/api/ai/team',r=>r.fulfill({json:{settings:{lead:'',reviewers:[],scopes:[]},codex:true,agy:true}}));
  const signed=new Set<string>();
  await page.route('**/api/ai/accounts/*',r=>{
    const id=r.request().url().split('/').pop()!;
    const {action,code}=r.request().postDataJSON();
    if(action==='status')return r.fulfill({json:{enabled:true,connected:signed.has(id),dedicated:true}});
    if(action==='start')return r.fulfill({json:id==='codex'?
      {phase:'waiting',device:'ABCD-12345',url:'https://auth.openai.com/codex/device'}:
      {phase:'waiting',url:'https://accounts.google.com/test'}});
    if(action==='finish'&&code==='mocktest')signed.add(id);
    return r.fulfill({json:{phase:signed.has(id)?'connected':'cancelled'}});
  });
  await page.goto('/settings/ai');
  const team=page.getByTestId('teaching-team');
  await team.getByText('Sign in with ChatGPT',{exact:true}).click();
  await expect(team.getByText('ABCD-12345')).toBeVisible();
  await expect(team.getByText('Continue with OpenAI ↗')).toHaveAttribute('href','https://auth.openai.com/codex/device');
  await team.getByText('Cancel',{exact:true}).click();
  await team.getByText('Sign in with Antigravity',{exact:true}).click();
  await team.getByLabel('One-time authorization code').fill('mocktest');
  await team.getByText('Finish sign-in').click();
  await team.getByText('Use as lead').click();
  await expect(team.getByLabel('Lead teacher')).toHaveValue('agy');
  expect(await page.evaluate(()=>JSON.stringify(localStorage))).not.toMatch(/mocktest|ABCD-12345/);
});

test('an ended session asks for the key and each sign-in problem names its fix',async({page})=>{
  await mockLoreApi(page);
  let unlocked=false;
  await page.route('**/api/ai/team',r=>unlocked
    ?r.fulfill({json:{settings:{lead:'',reviewers:[],scopes:[]},codex:true,agy:false}})
    :r.fulfill({status:401}));
  await page.route('**/api/ai/accounts/*',r=>r.fulfill({json:{connected:false,dedicated:false,enabled:false,
    installed:r.request().url().endsWith('codex')}}));
  await page.route('**/api/session',r=>{unlocked=true;return r.fulfill({json:{session:'a'.repeat(64)}});});
  await page.goto('/settings/ai');
  const team=page.getByTestId('teaching-team');
  await expect(team).toContainText('Your Lore session has ended',{timeout:30_000});
  const prompt=page.locator('dialog.pair-server');
  await expect(prompt).toBeVisible();
  await prompt.getByLabel('Server access key').fill('b'.repeat(64));
  await prompt.getByRole('button',{name:'Connect'}).click();
  await expect(team).toContainText('switched off on your Lore server',{timeout:30_000});
  await expect(team).toContainText('accounts/enabled');
  await expect(team).toContainText('Antigravity command is not installed');
  await team.getByText('Claude · API credits or manual handoff').click();
  await expect(team.getByText('How plan credits work')).toHaveAttribute('href',/platform\.claude\.com/);
});

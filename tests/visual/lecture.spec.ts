import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { mockLoreApi } from './helpers';

async function openLecture(page:import('@playwright/test').Page) {
  await mockLoreApi(page);
  const d = JSON.parse(readFileSync('../../lore-api/lessons/rust-1.json','utf8'))[0].lessons[1];
  const lesson = {
    id:'lesson1', objective:d.practice, title:d.name,
    teach_cards:[
      {title:d.name, explanation:d.intro},
      {title:'Read the program', explanation:d.trace, example_code_or_phrase:d.code},
      {title:'What the program prints', explanation:d.result_note, example_code_or_phrase:d.output},
      {title:d.change, explanation:d.why}
    ].map(c=>({...c,key_points:[]})),
    exercises:[{type:'multiple-choice',id:'q',prompt:{text:d.question},options:[{text:'Start'},{text:'Finish'}],correct:0, explanation:d.intro}],
    practical:{title:d.name,instructions:d.practice,filename:'main.rs',starter_code:d.code,success_hint:d.why,required_tokens:[]}
  };
  const course = {id:'lecture-test', title:'Rust',topic:'Rust Programming Language',level:'Beginner',
    kit_items:[],library_items:[],units:[{id:'one',title:'Rust',title_ja:'Demo',colour:'#FFB020',status:'ready',summary:d.intro,lessons:[lesson]}]};
  await page.addInitScript(c=>{
    localStorage.setItem('lore.ai_setup_done.v1','true');
    localStorage.setItem('lore.courses.v1', JSON.stringify({courses:[c],active_course_id:c.id}));
  },course);
  await page.route('**/api/courses',r=>r.fulfill({json:[course]}));
  await page.route('**/api/review/practical',r=>r.fulfill({json:{feedback:'Ran successfully'}}));
  await page.goto('/lesson/lesson1');
}

test('Rust lecture connects a changed program to its output and sandbox', async ({page}) => {
  await openLecture(page);
  await expect(page.locator('.teach-stage')).toHaveCount(4);
  const output = page.locator('.lab-screen pre');
  await expect(output).toHaveText('Start\nFinish');
  await page.getByRole('button',{name:'Swap the lines'}).click();
  await expect(output).toHaveText('Finish\nStart');
  await page.locator('.edit-program summary').click();
  const request = page.waitForRequest('**/api/review/practical');
  await page.getByRole('button',{name:/Run code/}).click();
  expect((await request).postDataJSON()).toMatchObject({run_only:true,answer:await page.locator('.teach-example-pre').first().textContent()});
  await expect(page.locator('.lab-result')).toHaveText('Ran successfully');
  await page.locator('.lab-input').fill('fn main() {}');
  await page.getByRole('button',{name:'Original',exact:true}).click();
  await expect(output).toHaveText('Start\nFinish');
  await expect(page.locator('.lab-input')).toHaveValue('fn main() {}');
  expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test('saved examples and mistake retries preserve course progress',async({page})=>{
  await openLecture(page);
  await page.getByTestId('save-section').nth(1).click();
  await expect(page.getByTestId('save-section').nth(1)).toHaveAttribute('aria-pressed','true');
  await page.getByTestId('teach-start-quiz').click();
  await page.locator('[data-option-index="1"]').click();
  await page.getByTestId('lesson-check').click();
  await expect(page.getByTestId('feedback-sheet')).toHaveAttribute('data-correct','false');
  await page.getByTestId('feedback-continue').click();
  await page.locator('.practical-instructions').waitFor();
  await page.goto('/study');
  const focus=page.getByTestId('study-focus');
  await expect(focus).toContainText('Resume practical');
  await page.getByTestId('study-saves').locator('summary').first().click();
  await page.locator('.saved-note summary').click();
  await expect(page.locator('.saved-note pre')).toContainText('fn main');
  await page.locator('.saved-note button.save-section').click();
  await expect(focus).toContainText('Saved explanations (0)');
  await page.getByTestId('retry-missed').click();
  await expect(page.locator('.practice-topic')).toContainText('Practice 1 / 1');
  await page.locator('[data-option-index]').filter({hasText:'Start'}).click();
  await page.getByTestId('lesson-check').click();
  await page.getByTestId('feedback-continue').click();
  await expect(page.getByTestId('practice-result')).toContainText('1 of 1 correct');
  await page.getByText('Back to Study').click();
  await expect(focus).toContainText('Resume practical');
  await expect(page.getByTestId('retry-missed')).toHaveCount(0);
  const state=await page.evaluate(()=>JSON.parse(localStorage.getItem('lore.game_state.v1')!));
  expect(state.xp).toBe(0);
  expect(state.completed_lessons).toEqual([]);
  await page.getByText('Resume practical').click();
  await expect(page.locator('.practical-instructions')).toBeVisible();
});

test('Study quiz draws only from completed lessons in the current course',async({page})=>{
  await openLecture(page);
  await page.getByTestId('teach-start-quiz').waitFor();
  await page.evaluate(()=>{
    const key='lore.game_state.v1';
    const game=JSON.parse(localStorage.getItem(key)!);
    game.completed_lessons=['lesson1'];
    localStorage.setItem(key,JSON.stringify(game));
  });
  await page.goto('/study');
  await page.locator('.study-tile').filter({hasText:'Quiz'}).click();
  await expect(page.locator('.practice-topic')).toContainText('What order do instructions run in?');
  await expect(page.locator('[data-option-index]')).toHaveCount(2);
  await expect(page.getByTestId('teach-start-quiz')).toHaveCount(0);
});

import {test, expect} from '@playwright/test';
import {mockLoreApi} from './helpers';

test('Edit, cancel, and delete a disposable server course',async({page})=>{
  await mockLoreApi(page);
  const fixture={id:'fixture',title:'Rust practice',level:'Beginner',topic:'Rust',
    units:[{id:'one',title:'First steps',title_ja:'',colour:'#147369',status:'ready',lessons:[]}]};
  let removed=false;
  await page.route('**/api/courses',route=>route.fulfill({json:removed?[]:[fixture]}));
  await page.route('**/api/courses/fixture',route=>{
    if(route.request().method()==='DELETE'){
      removed=true;
      return route.fulfill({status:204});
    }
    const change=route.request().postDataJSON();
    fixture.title=change.title;
    fixture.units[0].title=change.units[0];
    return route.fulfill({json:fixture});
  });
  await page.goto('/');
  const open=async()=>{
    await page.getByTestId('course-switcher-btn').click();
    await page.getByTestId('manage-courses').click();
    await expect(page.getByRole('dialog')).toBeVisible();
  };
  await open();
  const dialog=page.getByRole('dialog');
  await expect(dialog.getByText('Add course')).toHaveAttribute('href','/new-course');
  await dialog.getByText('Edit',{exact:true}).click();
  await dialog.getByLabel('Course name').fill('Learning Rust');
  await dialog.getByLabel('Unit 1').fill('Ownership');
  await Promise.all([page.waitForEvent('load'), dialog.getByText('Save changes').click()]);
  await open();
  await expect(dialog.getByText('Learning Rust')).toBeVisible();
  await dialog.getByText('Delete',{exact:true}).click();
  await dialog.getByText('Cancel').click();
  expect(removed).toBeFalsy();
  await dialog.getByText('Delete',{exact:true}).click();
  await Promise.all([page.waitForEvent('load'),dialog.getByText('Delete course',{exact:true}).click()]);
  expect(removed).toBeTruthy();
  await expect.poll(()=>page.evaluate(()=>localStorage.getItem('lore.courses.v1'))).not.toContain('Learning Rust');
});

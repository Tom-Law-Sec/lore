import { test, expect } from '@playwright/test';
import { seedJapaneseCourse } from './helpers';

// Phase 4 + v3 feedback verification:
// - FSRS flashcards with phonetic romaji reading (NOT English on the front)
// - Audio recap removed from Study
// - Completed lessons unlock topic chips in Study & Flashcards
// - Mind map SVG, printable cheat sheet, and Study prompt routing

test.describe('Phase 4 Study & FSRS', () => {
  test('flashcards flip, show romaji + citation, schedule Good, and persist due count', async ({ page }) => {
    await page.goto('/kit/japanese');
    await page.waitForSelector('[data-testid="kit-start-course"]', { timeout: 30_000 });
    await page.evaluate(() => localStorage.clear());
    await seedJapaneseCourse(page);
    await page.goto('/study/flashcards');
    await page.waitForSelector('[data-testid="fc-due-count"]', { timeout: 30_000 });

    await expect(page.getByTestId('fc-due-count')).toHaveText('10 due');
    // Romaji of the Japanese front is a reading aid, not the English answer.
    await expect(page.getByTestId('fc-reading')).toHaveText('konnichiwa');
    await page.getByTestId('fc-source-toggle').click();
    await expect(page.getByTestId('fc-source-box')).toBeVisible();

    await page.getByTestId('fc-flip').click();
    await expect(page.getByTestId('fc-answer')).toBeVisible();
    await expect(page.getByTestId('fc-reading')).toHaveText('konnichiwa');
    await page.screenshot({ path: 'test-results/phase4-flashcards.png' });

    await page.getByTestId('fc-rate-good').click();
    await expect(page.getByTestId('fc-due-count')).toHaveText('9 due');

    // Reload and confirm FSRS update persisted
    await page.reload();
    await page.waitForSelector('[data-testid="fc-due-count"]', { timeout: 30_000 });
    await expect(page.getByTestId('fc-due-count')).toHaveText('9 due');
  });

  test('Study removes audio recap and unlocks completed lesson topics in flashcards', async ({ page }) => {
    await seedJapaneseCourse(page);
    await page.goto('/study');
    await page.waitForSelector('[data-testid="study-page"]', { timeout: 30_000 });
    await expect(page.getByTestId('study-page')).not.toContainText('Audio recap');
    await page.screenshot({ path: 'test-results/demo-v3-study.png' });

    // Seed completed Lesson 1.1 by mutating the persisted GameState JSON
    await page.evaluate(() => {
      const raw = localStorage.getItem('lore.game_state.v1');
      if (raw) {
        const state = JSON.parse(raw);
        if (!state.completed_lessons.includes('1.1')) {
          state.completed_lessons.push('1.1');
        }
        localStorage.setItem('lore.game_state.v1', JSON.stringify(state));
      }
    });
    await page.reload();
    await page.waitForSelector('[data-testid="study-unlocked-lesson"]', { timeout: 30_000 });
    await expect(page.getByTestId('study-unlocked-lesson')).toContainText('Basic greetings');

    await page.goto('/study/flashcards');
    await page.waitForSelector('[data-testid="fc-topic-1.1"]', { timeout: 30_000 });
    await page.getByTestId('fc-topic-1.1').click();
    await page.waitForTimeout(100);
    await page.screenshot({ path: 'test-results/demo-v3-flashcards-topics.png' });
  });

  test('mind map and cheat sheet render sourced items', async ({ page }) => {
    await seedJapaneseCourse(page);
    await page.goto('/study/mindmap');
    await page.waitForSelector('[data-testid="study-mindmap"]', { timeout: 30_000 });
    await expect(page.locator('.mm-node')).toHaveCount(9);
    await expect(page.getByTestId('mm-source-box')).toBeVisible();
    await page.screenshot({ path: 'test-results/phase4-mindmap.png' });

    await page.goto('/study/cheatsheet');
    await page.waitForSelector('[data-testid="study-cheatsheet"]', { timeout: 30_000 });
    await expect(page.getByTestId('cheat-row')).toHaveCount(10);
  });

  test('another course gets its own cheat sheet and never the Japanese one', async ({ page }) => {
    const card = { title: 'Owning a value', explanation: 'One owner at a time.', example_code_or_phrase: 'let a = b;', key_points: ['A move ends the old name'] };
    const course = { id: 'rust-x', topic: 'Rust', title: 'Rust', level: 'Beginner', library_items: [], kit_items: [],
      units: [{ id: '1', title: 'Moves', title_ja: '', colour: '#FFB020', status: 'ready', summary: '',
        lessons: [{ id: 'rust-x-1.1', title: 'Moves', objective: '', teach_cards: [card], exercises: [], practical: null }] }] };
    await page.addInitScript(c => localStorage.setItem('lore.courses.v1', JSON.stringify({ courses: [c], active_course_id: c.id })), course);
    await page.goto('/study/cheatsheet');
    await expect(page.getByTestId('study-cheatsheet')).toContainText('Finish a lesson', { timeout: 30_000 });
    await expect(page.getByTestId('cheat-row')).toHaveCount(0);
    await page.evaluate(() => {
      const game = JSON.parse(localStorage.getItem('lore.game_state.v1')!);
      game.completed_lessons.push('rust-x-1.1');
      localStorage.setItem('lore.game_state.v1', JSON.stringify(game));
    });
    await page.reload();
    await expect(page.getByTestId('cheat-row')).toHaveCount(1, { timeout: 30_000 });
    await expect(page.getByTestId('cheat-row')).toContainText('A move ends the old name');
    await page.goto('/study');
    await expect(page.getByText('Cheat sheet')).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText('Mind map')).toHaveCount(0);
  });

  test('Study prompt router dispatches cheat sheet request', async ({ page }) => {
    await page.goto('/study');
    await page.waitForSelector('.study-ask-input', { timeout: 30_000 });
    await page.locator('.study-ask-input').fill('Make me a printable cheat sheet');
    await page.locator('.study-ask-btn').click();
    await page.waitForSelector('[data-testid="study-cheatsheet"]', { timeout: 10_000 });
  });

  test('Video clips show timestamped window, YouTube link, notes & watched state', async ({ page }) => {
    await seedJapaneseCourse(page);
    await page.goto('/study/videos');
    await page.waitForSelector('[data-testid="video-clips-page"]', { timeout: 30_000 });
    await expect(page.getByTestId('video-card').first()).toBeVisible();
    const youtubeHref = await page.locator('[data-testid^="video-youtube-"]').first().getAttribute('href');
    expect(youtubeHref).toContain('youtu.be/');
    expect(youtubeHref).toContain('?t=');
    await page.locator('[data-testid^="video-watch-"]').first().click();
    await expect(page.locator('[data-testid^="video-watch-"]').first()).toContainText('WATCHED');
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: 'test-results/demo-v4-video-clips.png' });

    await page.reload();
    await page.waitForSelector('[data-testid="video-clips-page"]', { timeout: 30_000 });
    await expect(page.locator('[data-testid^="video-watch-"]').first()).toContainText('WATCHED');
  });
});

test('NewPipe starts at the clip time and keeps YouTube separate',async({page})=>{
  await page.route('**/vendor/dash.all.min.js',route=>route.fulfill({contentType:'text/javascript',body:`
    function MediaPlayer(){
      return {create:()=>({on(){},reset(){window.didReset=true;},
        initialize(video,url,auto,start){video.dataset.startAt=start;video.dataset.source=url;}})};
    }
    MediaPlayer.events={ERROR:'error'};
    window.dashjs={MediaPlayer};
  `}));
  await page.goto('/study');
  await page.evaluate(()=>{
    document.body.insertAdjacentHTML('beforeend','<article class="video-card"><div><video data-start="62" class="lore-newpipe" data-manifest="/api/newpipe/abcdefghijk/clip.mpd"></video></div><a href="https://youtu.be/abcdefghijk">YouTube</a></article>');
  });
  const video=page.locator('video.lore-newpipe');
  await expect(video).toHaveAttribute('data-start-at','62');
  await expect(video).toHaveAttribute('data-source','/api/newpipe/abcdefghijk/clip.mpd');
  await expect(page.locator('.video-card a')).toHaveAttribute('href','https://youtu.be/abcdefghijk?t=62');
  await video.evaluate(v=>{
    Object.defineProperty(v,'readyState',{value:4});
    Object.defineProperty(v,'currentTime',{value:96.5});
    v.dispatchEvent(new Event('timeupdate'));
  });
  await expect(page.locator('.video-card a')).toHaveAttribute('href','https://youtu.be/abcdefghijk?t=96');
  await video.evaluate(v=>v.remove());
  await expect(page.locator('.player-resume')).toHaveCount(0);
});

test('NewPipe only seeks, resumes and replays within the assigned clip', async ({page})=>{
  await page.route('**/vendor/dash.all.min.js',route=>route.fulfill({contentType:'text/javascript',body:`
    function MediaPlayer(){
      return {create:()=>({on(){},reset(){},
        initialize(video,url,auto,start){
          video.dataset.startAt=start;
          Object.defineProperty(video,'readyState',{value:4});
          Object.defineProperty(video,'currentTime',{value:start,writable:true});
          video.pause=()=>video.dataset.paused='yes';
          video.play=async()=>video.dispatchEvent(new Event('play'));
        }})};
    }
    MediaPlayer.events={ERROR:'error'};
    window.dashjs={MediaPlayer};
  `}));
  await page.goto('/study');
  await page.evaluate(()=>{
    localStorage.setItem('lore.watch.abcdefghijk.62','999');
    document.body.insertAdjacentHTML('beforeend','<article class="video-card"><div><video controls data-start="62" data-end="82" class="lore-newpipe" data-manifest="/api/newpipe/abcdefghijk/clip.mpd"></video></div></article>');
  });
  const video=page.locator('video.lore-newpipe');
  await expect(video).toHaveAttribute('data-start-at','62');
  await expect(video).toHaveJSProperty('controls',false);
  const slider=page.getByRole('slider',{name:'Clip position'});
  await expect(slider).toHaveAttribute('max','20');
  await slider.fill('10');
  await expect(video).toHaveJSProperty('currentTime',72);
  await video.evaluate((v:HTMLVideoElement)=>{
    v.currentTime=12;
    v.dispatchEvent(new Event('seeking'));
  });
  await expect(video).toHaveJSProperty('currentTime',62);
  await video.evaluate((v:HTMLVideoElement)=>{
    v.currentTime=82;
    v.dispatchEvent(new Event('timeupdate'));
  });
  await expect(video).toHaveAttribute('data-paused','yes');
  await expect(video).toHaveJSProperty('currentTime',62);
  expect(await page.evaluate(()=>localStorage.getItem('lore.watch.abcdefghijk.62'))).toBeNull();
  await page.getByRole('button',{name:'Replay',exact:true}).click();
  await expect(slider).toHaveValue('0');
  await video.evaluate(v=>v.remove());
  await expect(slider).toHaveCount(0);
});

test('a failed NewPipe clip plays in a full-screen box, bounded to the clip', async ({page})=>{
  await page.route('**/vendor/dash.all.min.js',route=>route.fulfill({contentType:'text/javascript',body:`
    function MediaPlayer(){
      let fail;
      return {create:()=>({on(e,f){fail=f;},reset(){},initialize(){setTimeout(fail,0);}})};
    }
    MediaPlayer.events={ERROR:'error'};
    window.dashjs={MediaPlayer};
  `}));
  await page.route('https://www.youtube-nocookie.com/**',route=>route.fulfill({contentType:'text/html',body:'clip'}));
  await page.goto('/study');
  await page.evaluate(()=>{
    document.body.insertAdjacentHTML('beforeend','<article class="video-card"><div><video data-start="62" data-end="95" class="lore-newpipe" data-manifest="/api/newpipe/abcdefghijk/clip.mpd"></video></div></article>');
  });
  await page.getByRole('button',{name:'Play clip here'}).click();
  await expect(page.locator('.clip-box iframe')).toHaveAttribute('src',/embed\/abcdefghijk\?.*start=62&end=95$/);
  await page.getByRole('button',{name:'Close clip'}).click();
  await expect(page.locator('.clip-box')).toHaveCount(0);
});

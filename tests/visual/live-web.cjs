// Explicit opt-in integration check against a self-hosted Lore + local Qwen.
// Never saves provider settings, creates a course or sends prompts to a cloud API.
const { chromium, expect } = require('@playwright/test');
const base = process.argv[2];
if (!base) throw new Error('Provide the URL of the self-hosted Lore instance');
(async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ baseURL: base, viewport: {width: 1440, height: 940} });
    if (base!=='http://127.0.0.1:8880') throw Error('Run only on the local test instance.');
    const key = require('fs').readFileSync(process.env.LORE_KEY_FILE,'utf8').trim();
    const pair = await page.request.post('/api/session',{maxRedirects:0,headers:{Authorization:'Bearer '+key}});
    if (!pair.ok()) throw Error('Pairing failed');
    const {session}=await pair.json();
    const headers={Authorization:'Bearer '+session};
    await page.addInitScript(({host,token})=>{
      if(location.origin===host)sessionStorage.setItem('lore.session.v1',JSON.stringify({host,token}));
    },{host:base,token:session});
    const settings = await (await page.request.get('/api/ai/providers',{headers,maxRedirects:0})).json();
    const local = settings.providers.find(p => p.kind === 'local_llama');
    expect(settings.active).toBe('local_llama');
    expect(new URL(local.base_url).hostname).toBe('127.0.0.1');
    expect(local.model).toMatch(/^qwen/i);
    await page.goto('/settings/ai');
    await expect(page.locator('input').filter({visible:true}).first()).toBeVisible();
    await expect.poll(() => page.locator('input').evaluateAll(ns =>
      ns.filter(i=>i.type!=='password').map(i=>i.value))).toContain(local.model);
    await page.goto('/pip');
    for (const [q, pattern] of [
      ['What is pi in maths?', /circumference|diameter|3[.]14/i],
      ['What was the British Empire?', /britain|british|colon/i],
      ['Draw a concept flow diagram of a Rust String moving from one variable to another.', /owner|move|rust/i],
    ]) {
      const result = page.waitForResponse(r => r.url().endsWith('/api/ai/tutor'), {timeout: 370000});
      await page.getByTestId('pip-tab-input').fill(q);
      await page.getByTestId('pip-tab-send').click();
      const response = await result;
      expect(response.status()).toBe(200);
      const data = await response.json();
      expect(data.explanation).toMatch(pattern);
      expect(data.explanation.trim()).not.toMatch(/^[{[]/);
      await expect(page.getByTestId('pip-tab-reply')).toContainText(pattern);
      if (q.includes('Rust')) await expect(page.getByTestId('visual-diagram')).toBeVisible();
      console.log('Tutor OK', q, data.diagram?.kind || 'text');
    }
    await page.goto('/labs');
    await page.getByTestId('lab-term-input').fill('printf "lore-%s" 42');
    await page.getByTestId('lab-term-run').click();
    await expect(page.getByTestId('lab-term-output')).toContainText('lore-42');
    console.log('Web terminal OK');
    for(const n of [41,42]) {
      const response=await page.request.post('/api/review/practical',{headers,maxRedirects:0,timeout:380000,data:{
        answer:'fn main(){println!("'+n+'");}',
        task:{title:'Print a number',filename:'main.rs',instructions:'Print 42 on one line.',
          expected_stdout:'42',starter_code:'',success_hint:''}
      }});
      expect(response.status()).toBe(200);
      const review=await response.json();
      expect(review.passed).toBe(n===42);
      expect(review.feedback).toContain(String(n));
      console.log('Practical OK', n, review.passed);
    }
  } finally { await browser.close(); }
})().catch(err=>{console.error(err.message); process.exitCode=1;});

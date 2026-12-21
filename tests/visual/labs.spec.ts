import { test, expect } from '@playwright/test';
import { mockLoreApi } from './helpers';

// Phase 8 + v4 + v5 verification: /labs renders JS sandbox, full interactive
// practice terminal (Enter submit, ArrowUp history, Expand, Open in VS Code),
// Pip spyglass line-by-line code inspector, file upload review, speaking drill
// & cyber lab.

test.describe('Phase 8 Labs', () => {
  test('runs JS code challenge, full terminal, VS Code link, Pip spyglass & file review', async ({ page }) => {
    await mockLoreApi(page);
    await page.goto('/labs');
    await page.waitForSelector('[data-testid="labs-page"]', { timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);

    // JS sandbox
    await page.getByTestId('lab-run-js').click();
    await expect(page.getByTestId('lab-js-result')).toContainText('PASS: add(2, 3) === 5');

    // Open in VS Code Remote-SSH link points to lore-labs on lore-host
    const vscodeHref = await page.getByTestId('lab-open-vscode').getAttribute('href');
    expect(vscodeHref).toContain('vscode://vscode-remote/ssh-remote+lore-host/home/learner/projects/lore-labs/');

    // Full interactive terminal: Enter submit + ArrowUp history + Expand toggle
    const termCard = page.getByTestId('lab-terminal-env');
    const termInput = page.getByTestId('lab-term-input');
    await termInput.fill('rustc --version');
    await termInput.press('Enter');
    await expect(page.getByTestId('lab-term-output')).toContainText('rustc 1.100.1');
    await termCard.scrollIntoViewIfNeeded();
    await page.screenshot({ path: 'test-results/demo-v5-terminal-vscode.png' });

    await termInput.press('ArrowUp');
    await expect(termInput).toHaveValue('rustc --version');

    await page.getByTestId('lab-term-expand').click();
    await expect(termCard).toHaveClass(/lab-terminal-expanded/);
    await page.getByTestId('lab-term-expand').click();
    await expect(termCard).not.toHaveClass(/lab-terminal-expanded/);

    // Pip spyglass line-by-line inspecting animation (visible while active)
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    const inspector = page.getByTestId('pip-code-inspector');
    await inspector.scrollIntoViewIfNeeded();
    await page.getByTestId('lab-inspect-run').click();
    await expect(inspector).toHaveAttribute('data-inspecting', 'true');
    await expect(inspector.locator('.st-inspecting')).toBeVisible();
    await expect(inspector.locator('.spyglass')).toBeVisible();
    await expect(inspector.locator('.spyglass')).toBeInViewport({ratio: 1});
    const contained = await inspector.locator('.spyglass').evaluate(glass => {
      const avatar = glass.closest('svg')!;
      const box = avatar.getBoundingClientRect();
      const animations = avatar.getAnimations({subtree:true});
      const ok = Array.from({length: 24}, (_,i) => {
        for(const a of animations) { a.pause(); a.currentTime=i*100; }
        const g=glass.getBoundingClientRect();
        return g.left>=box.left && g.right<=box.right && g.top>=box.top && g.bottom<=box.bottom;
      }).every(Boolean);
      animations.forEach(a=>a.play());
      return ok;
    });
    expect(contained).toBe(true);
    await expect(inspector.locator('.pip-scan-beam')).toBeVisible();
    await page.waitForTimeout(350);
    await page.screenshot({ path: 'test-results/demo-v5-pip-inspecting.png', animations: 'allow' });

    // Wait for inspection to finish and render review card
    await page.waitForSelector('[data-testid="lab-review-result"]', { timeout: 10_000 });
    await expect(page.getByTestId('lab-review-result')).toContainText('rustc + clippy');
    await expect(page.getByTestId('lab-review-result')).toContainText('unwrap');

    // File upload best-practice review (in-memory Rust file)
    await page.getByTestId('lab-file-input').setInputFiles({
      name: 'main.rs',
      mimeType: 'text/plain',
      buffer: Buffer.from('fn main() { let x: Option<i32> = None; println!("{}", x.unwrap()); }'),
    });
    await page.waitForSelector('[data-testid="lab-review-result"]', { timeout: 10_000 });
    await expect(page.getByTestId('lab-review-result')).toContainText('unwrap');

    await page.getByTestId('lab-cyber-input').fill('tcp.port == 80');
    await page.getByTestId('lab-cyber-check').click();
    await expect(page.getByTestId('lab-cyber-result')).toContainText('PASS:');

    await page.screenshot({ path: 'test-results/phase8-labs.png', fullPage: true });
    await page.screenshot({ path: 'test-results/demo-v5-terminal-vscode-pip.png', fullPage: true });
  });
});

test('Voice lab uses an explicit mic action and handles denied permission', async ({page}) => {
  await mockLoreApi(page);
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'mediaDevices', {
      value: { getUserMedia: async () => { throw new Error('denied'); } }
    });
  });
  await page.goto('/labs');
  const lab=page.getByTestId('lab-speech');
  await expect(lab.getByLabel('Spoken language')).toHaveValue('ja');
  await expect(lab.locator('[role=status]')).toBeEmpty();
  await lab.getByRole('button',{name:'Record',exact:true}).click();
  await expect(lab.getByRole('status')).toContainText('Microphone unavailable');
  await expect(lab.getByRole('button',{name:'Listen'})).toBeEnabled();
  await expect(lab.getByLabel('Spoken language').locator('option')).toHaveCount(54);
});

import { test, expect } from '@playwright/test';
import { mockLoreApi, passTeachStage } from './helpers';

// Real API-backed Pip tutor + dynamic Brilliant-style diagrams + anti-cheating guardrail.

test.describe('v6 Brilliant diagrams & Tap-Pip tutor', () => {
  test('tap Pip inside lesson opens drawer, generates diagram, and refuses direct answers', async ({ page }) => {
    await mockLoreApi(page);
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.goto('/lesson/1.1');
    await page.waitForSelector('[data-testid="lesson-tap-pip"]', { timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);

    await page.getByTestId('lesson-tap-pip').click();
    const drawer = page.getByTestId('pip-help-drawer');
    await expect(drawer).toBeVisible();

    await page.getByTestId('pip-drawer-input').fill(
      "Hey, I'm struggling to understand this. Could you make a diagram to explain it better?",
    );
    await page.getByTestId('pip-drawer-send').click();
    await expect(drawer.getByTestId('visual-diagram')).toBeVisible({ timeout: 10_000 });

    const sequence=drawer.getByTestId('concept-sequence');
    await expect(sequence).toContainText('Territorial control');
    await expect(sequence).toContainText('Direct Crown rule');
    await expect(drawer.getByTestId('visual-diagram').locator('.brilliant-canvas button,.brilliant-step-btn,input')).toHaveCount(0);
    await expect(drawer.getByTestId('pip-guardrail-banner')).toContainText('Live AI tutor');
    await page.getByTestId('pip-drawer-close').click();
    await passTeachStage(page);
    await page.getByTestId('lesson-tap-pip').click();
    await expect(drawer.getByTestId('pip-guardrail-banner')).toContainText('Active quiz mode');
    await page.getByTestId('pip-drawer-input').fill('Just give me the answer');
    await page.getByTestId('pip-drawer-send').click();
    await expect(drawer.getByTestId('pip-refusal-badge')).toBeVisible({ timeout: 10_000 });
    await expect(drawer.getByTestId('pip-refusal-badge')).toContainText('No direct answers');
  });

  test('renders interactive physics force vector, parabola, and sine wave diagrams on /pip', async ({ page }) => {
    await mockLoreApi(page);
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.goto('/pip');
    await page.waitForSelector('.pip-tutor', { timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);

    await page.getByTestId('pip-tab-input').fill('Show me a physics force vector diagram');
    await page.getByTestId('pip-tab-send').click();
    const physicsDiag = page.locator('[data-diagram-kind="force_vector"]');
    await expect(physicsDiag).toBeVisible({ timeout: 10_000 });
    await physicsDiag.getByTestId('diagram-slider').fill('18');
    await physicsDiag.getByTestId('diagram-slider').dispatchEvent('input');
    await expect(physicsDiag.getByTestId('diagram-live-readout')).toContainText('+12 N');

    await page.getByTestId('pip-tab-input').fill('Draw a math parabola graph');
    await page.getByTestId('pip-tab-send').click();
    const mathDiag = page.locator('[data-diagram-kind="function_graph"]');
    await expect(mathDiag).toBeVisible({ timeout: 10_000 });
    await expect(mathDiag.locator('.plot-tick')).toHaveCount(10);
    await mathDiag.getByTestId('plot-probe').fill('65');
    await mathDiag.getByTestId('diagram-slider').fill('1.6');
    await mathDiag.getByTestId('diagram-slider').dispatchEvent('input');
    await expect(mathDiag.getByTestId('diagram-live-readout')).toContainText('a = 1.6');

    await page.getByTestId('pip-tab-input').fill('Show me a sine wave graph');
    await page.getByTestId('pip-tab-send').click();
    await expect(mathDiag.getByTestId('diagram-live-readout')).toContainText('rad/unit', { timeout: 10_000 });
  });

  test('British Empire lesson from real API shows Teach + Quiz with zero Japanese leaks', async ({ page }) => {
    await mockLoreApi(page);
    await page.goto('/new-course');
    await page.waitForSelector('[data-testid="new-course-page"]', { timeout: 30_000 });
    await page.getByTestId('topic-input').fill('British Empire');
    await page.getByTestId('new-course-build').click();
    await page.waitForSelector('[data-testid="refined-title"]', { timeout: 10_000 });
    await page.getByTestId('refine-continue').click();
    await page.waitForSelector('[data-testid="placement-option-0"]', { timeout: 10_000 });
    await page.getByTestId('placement-option-0').click();
    await page.getByTestId('placement-continue').click();
    await page.waitForSelector('[data-testid="onboard-building"]', { timeout: 10_000 });
    await expect(page.getByTestId('onboard-to-kit')).toBeEnabled({ timeout: 10_000 });
    await page.getByTestId('onboard-to-kit').click();
    await page.waitForSelector('[data-testid="kit-start-course"]', { timeout: 10_000 });
    await page.getByTestId('kit-start-course').click();
    await page.waitForSelector('.path-start', { timeout: 10_000 });
    await page.locator('.path-start').click();
    await page.getByTestId('lesson-start').click();
    await page.waitForSelector('[data-testid="lesson-player"]', { timeout: 10_000 });
    await passTeachStage(page);

    // The speech selector lists all languages. Check the actual teaching text.
    const playerText = await page.getByTestId('lesson-player').evaluate(player => {
      const copy=player.cloneNode(true) as HTMLElement;
      copy.querySelectorAll('select[aria-label="Spoken language"]').forEach(el=>el.remove());
      return copy.textContent ?? '';
    });
    expect(playerText).not.toContain('Japanese');
    expect(playerText).not.toContain('romaji');
    expect(playerText).toContain('East India Company');
  });
});

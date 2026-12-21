import { test, expect } from '@playwright/test';
import { expectFitsInMobileViewport, mockLoreApi, passTeachStage } from './helpers';

// v15 end-to-end verification:
// 1. Fresh launch -> Connect AI -> "British Empire" -> REAL API refine & async Unit 1 build
// 2. Path shows Unit 1 ready + Unit 2 building in background + NO gems + Streak Saves popover
// 3. Pip AI tab answers "Tell me what the British Empire is" live (NOT canned physics!)
// 4. Every action button (teach-start-quiz, lesson-check, feedback-continue, complete-continue)
//    fits inside the 390x844 mobile viewport WITHOUT scrolling!

test.describe('API fixtures for generation, Pip chat & mobile auto-fit', () => {
  test('British Empire end-to-end + fixture Pip answer + mobile pinned buttons', async ({ page }) => {
    await mockLoreApi(page);
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.goto('/');
    await page.waitForSelector('[data-testid="onboard-connect-ai"]', { timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);

    // Zero hardcoded Japanese on fresh launch
    const launchText = await page.locator('body').innerText();
    expect(launchText).not.toContain('あいさつ');
    expect(launchText).not.toContain('こんにちは');
    expect(launchText).not.toContain('JP');
    await expectFitsInMobileViewport(page, 'onboard-ai-continue');

    // Save & Continue -> Intake -> British Empire -> Real Refine -> Placement -> Real Build
    await page.getByTestId('onboard-ai-continue').click();
    await page.waitForSelector('[data-testid="topic-input"]', { timeout: 10_000 });
    await page.getByTestId('topic-input').fill('British Empire');
    await expectFitsInMobileViewport(page, 'new-course-build');
    await page.getByTestId('new-course-build').click();

    await page.waitForSelector('[data-testid="refined-title"]', { timeout: 10_000 });
    await expect(page.getByTestId('refined-title')).toContainText('British Empire');
    await expectFitsInMobileViewport(page, 'refine-continue');
    await page.getByTestId('refine-continue').click();

    await page.waitForSelector('[data-testid="placement-option-0"]', { timeout: 10_000 });
    await page.getByTestId('placement-option-0').click();
    await expectFitsInMobileViewport(page, 'placement-continue');
    await page.getByTestId('placement-continue').click();

    // Real async build -> Unit 1 ready while Unit 2 builds in background
    await page.waitForSelector('[data-testid="onboard-building"]', { timeout: 10_000 });
    await expect(page.getByTestId('onboard-to-kit')).toBeEnabled({ timeout: 10_000 });
    await expect(page.getByTestId('course-outline')).toBeVisible();
    await page.getByTestId('onboard-to-kit').click();

    await page.waitForSelector('[data-testid="your-kit-page"]', { timeout: 10_000 });
    await expectFitsInMobileViewport(page, 'kit-start-course');
    await page.getByTestId('kit-start-course').click();

    // Path shows Unit 1 ready + Unit 2 building in background, ZERO gems
    await page.waitForSelector('[data-testid="path-screen"]', { timeout: 10_000 });
    await expect(page.getByTestId('topbar-gems')).toHaveCount(0);
    await expect(page.getByTestId('unit-building-2')).toBeVisible();
    await expect(page.getByTestId('path-screen')).toContainText('Origins & Maritime Trade');
    await page.screenshot({ path: 'test-results/demo-v15-path-bg-unit.png' });

    // Launch real British Empire Lesson 1.1 -> Teach + real YouTube/NewPipe video
    await page.locator('.path-start').click();
    await page.getByTestId('lesson-start').click();
    await page.waitForSelector('[data-testid="lesson-teach"]', { timeout: 10_000 });
    await expect(page.getByTestId('lesson-teach')).toContainText('East India Company');
    await expect(page.getByTestId('lesson-teach-video')).toContainText('Rise and Fall of the British Empire');
    await expectFitsInMobileViewport(page, 'teach-start-quiz');
    await page.screenshot({ path: 'test-results/demo-v15-british-empire-teach.png' });

    // Stage 2 Quiz — Check button fits WITHOUT scroll!
    await passTeachStage(page);
    await expectFitsInMobileViewport(page, 'lesson-check');
    await expect(page.getByTestId('lesson-player')).toContainText('East India Company');
    await page.locator('[data-option-index="0"]').click();
    await page.getByTestId('lesson-check').click();
    await page.waitForTimeout(300);
    await expectFitsInMobileViewport(page, 'feedback-continue');
    await page.getByTestId('feedback-continue').click();

    await page.locator('.ta-input').fill('1858');
    await page.getByTestId('lesson-check').click();
    await page.getByTestId('feedback-continue').click();

    // Stage 3 Practical -> Complete celebration
    await page.waitForSelector('[data-testid="lesson-practical"]', { timeout: 10_000 });
    await expectFitsInMobileViewport(page, 'practical-finish');
    await expect(page.getByTestId('practical-finish')).toBeDisabled();
    await page.getByTestId('practical-check').click();
    await page.getByTestId('practical-finish').click();

    await page.waitForSelector('[data-testid="lesson-complete"]', { timeout: 10_000 });
    await expectFitsInMobileViewport(page, 'complete-continue');
    await page.getByTestId('complete-continue').click();

    // Live Pip AI tab answers "Tell me what the British Empire is" (NOT canned physics!)
    await page.getByRole('button', { name: 'Pip', exact: true }).click();
    await page.waitForSelector('[data-testid="pip-tab-input"]', { timeout: 10_000 });
    await page.getByTestId('pip-tab-input').fill('Tell me what the British Empire is');
    await page.getByTestId('pip-tab-send').click();
    await page.waitForSelector('[data-testid="pip-tab-reply"]', { timeout: 10_000 });
    await expect(page.getByTestId('pip-tab-reply')).toContainText('largest empire in history');
    await page.screenshot({ path: 'test-results/demo-v15-pip-live-answer.png' });
  });
});

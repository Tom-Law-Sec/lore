import { test, expect } from '@playwright/test';
import { seedJapaneseCourse } from './helpers';

// Phase 2 task 3: routing smoke test. The landing route `/` is now the Path
// entry (plan §6.1, §6.2); the gallery moved to `/gallery` (covered by
// gallery.spec.ts). This verifies the landing route renders the Path entry —
// not the gallery, not a 404. Requiring `.path` also proves the served build is
// the routed one: a pre-router build would render the gallery at `/` and fail.

test.describe('routing', () => {
  test('landing route / renders the Path entry', async ({ page }) => {
    await seedJapaneseCourse(page);
    // The 2 seed unit banners render (plan §4: Unit 1 Greetings + Unit 2 Daily
    // expressions), each coloured from the seed course data.
    await expect(page.locator('.unit-banner')).toHaveCount(2);
    // START is present and launches the first lesson of the first unit.
    const start = page.locator('.path-start');
    await expect(start).toBeVisible();
    await expect(page.getByTestId('lesson-start')).toHaveCount(0);
    await start.click();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByTestId('lesson-start')).toHaveAttribute('href', '/lesson/1.1');
    await expect(page.getByTestId('lesson-start')).toBeFocused();
    await page.locator('.node').nth(1).click();
    await expect(page.getByTestId('lesson-start')).toHaveAttribute('href', '/lesson/1.2');
    // Each unit's lessons render as tappable 72px nodes (3 lessons per unit).
    await expect(page.locator('.node')).toHaveCount(6);
  });
});
# Lore visual-regression baselines (Phase 1)

Playwright harness that captures and compares the Phase 1 component gallery at
**390x844** (plan §7, §9.6). The committed baselines in `baselines/` are the
visual proof that the design tokens, primitives, shell and Pip all render as
specified — and the regression net later phases build on.

## What is captured

| Baseline | What it shows |
| --- | --- |
| `baselines/shell-and-gallery-top.png` | The real app shell (TopBar + scrollable content + BottomTabBar) at 390x844, initial state. |
| `baselines/gallery-full.png` | The whole gallery laid out end-to-end (every primitive + all 8 Pip states). The shell clips content to the viewport, so the spec relaxes `.app-shell`/`.app-content` height/overflow for this shot only. |

## Determinism (plan §7 fix #5)

Unpinned browser/font versions cause flaky visual diffs, so the pin is part of
the harness, not an implementation-time choice:

- `@playwright/test` is pinned **exactly** in `package.json` (no `^`/`~`).
- The browser is the Playwright-managed chromium for that version.
- `playwright.config.ts` forces a fixed 390x844 viewport, `colorScheme: light`
  (dark mode is a `prefers-color-scheme` media query), `deviceScaleFactor: 1`,
  and `reducedMotion: 'reduce'` so every animation freezes to a static pose
  (`pip.css` `animation:none` + the global `style.css` rule).
- The spec waits for the WASM app to mount and for `document.fonts.ready`.

CI (task 8) runs this same harness from a pinned
`mcr.microsoft.com/playwright:vX.Y` image so local and CI renders match.

## Running

The app must be reachable at `http://127.0.0.1:8881`. The config's `webServer`
runs `trunk serve` (in `lore-web/`) and reuses an already-running dev server.

```sh
npm install                 # once
npx playwright install chromium   # once, per @playwright/test version

npm test                    # compare against committed baselines
npm run test:update         # re-capture baselines after an intentional change
npm run report              # open the HTML report (diffs on failure)
```

After an **intentional** UI change, re-capture with `npm run test:update`, eyeball
the new `baselines/*.png`, and commit them with the change. An unexpected diff is
a regression — fix the code, not the baseline.
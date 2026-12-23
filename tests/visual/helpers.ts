import { Page, expect } from '@playwright/test';

/**
 * Verify a button/footer sits fully inside the 390x844 mobile viewport WITHOUT scrolling.
 */
export async function expectFitsInMobileViewport(page: Page, testId: string) {
  const el = page.getByTestId(testId);
  await expect(el).toBeVisible();
  const box = await el.boundingBox();
  expect(box, `boundingBox for ${testId}`).not.toBeNull();
  expect(box!.y + box!.height, `${testId} bottom must fit inside 844px viewport without scroll`).toBeLessThanOrEqual(844);
}

/**
 * Intercept `/api/*` in Playwright tests so frontend specs exercise the REAL `fetch`
 * wire protocol against realistic server JSON (British Empire, C++, Pip AI tutor,
 * background unit generation, and real rootless `bwrap` terminal responses).
 */
export async function mockLoreApi(page: Page) {
  const britishEmpireCourse = {
    id: 'british-empire',
    title: 'The British Empire',
    topic: 'British Empire',
    level: 'Beginner',
    library_items: [
      {
        title: 'British Empire — Wikipedia',
        desc: 'Primary chronological overview of imperial expansion and decolonisation.',
        cost: 'FREE',
        kind: 'Website',
        level: 'All',
        url: 'https://en.wikipedia.org/wiki/British_Empire',
      },
      {
        title: 'BBC History — Empire Archive',
        desc: 'Concise thematic articles on trade, migration, and independence.',
        cost: 'FREE',
        kind: 'Website',
        level: 'Beginner',
        url: 'https://www.bbc.co.uk/history',
      },
    ],
    kit_items: [
      {
        id: 'kit-british-empire-notes',
        course_id: 'british-empire',
        name: 'British Empire study notebook',
        subtitle: 'Everything else runs directly inside Lore.',
        vendor_domain: 'built-in',
        status_note: 'Built in — no extra downloads needed',
        category: 'needed_free',
        status: 'approved',
        supported_platforms: [],
        download_url: null,
        expected_sha256: null,
        mobile_fallback_note: null,
      },
    ],
    units: [
      {
        id: '1',
        title: 'Origins & Maritime Trade',
        title_ja: '1600–1763',
        colour: '#FFB020',
        status: 'ready',
        summary: 'Chartered trading companies and early Atlantic settlements.',
        lessons: [
          {
            id: 'british-empire-1.1',
            title: 'The East India Company',
            objective: 'Explain how chartered trade expanded into territorial rule',
            teach_cards: [
              {
                title: 'How Trade Turned Into Empire',
                explanation:
                  'Founded by royal charter in 1600, the East India Company started as a merchant monopoly trading spices, textiles, and tea across Asia before gradually taking administrative control of Bengal after 1757.',
                example_code_or_phrase: '1600 Royal Charter → 1757 Battle of Plassey → 1858 British Raj',
                key_points: [
                  'Chartered in 1600 under Elizabeth I',
                  'Built fortified coastal trading posts (factories)',
                  'Transferred to direct British Crown rule in 1858',
                ],
                video: {
                  id: 'vid-OEdkLp0jalk',
                  course_id: 'british-empire',
                  lesson_id: 'british-empire-1.1',
                  title: 'The Rise and Fall of the British Empire: Every Year Mapped',
                  creator: 'YouTube History',
                  video_id: 'OEdkLp0jalk',
                  start_secs: 0,
                  end_secs: 300,
                  full_duration_label: 'Video explainer',
                  why_relevant: 'Visual map showing how British trade networks expanded across centuries.',
                  notes: ['Watch how coastal trading posts precede inland territorial control.'],
                },
              },
            ],
            exercises: [
              {
                type: 'multiple-choice',
                id: 'be-1.1-mc',
                prompt: { text: 'When did the East India Company receive its royal charter?', sub: null, pronunciation: null },
                options: [
                  { text: '1600', pronunciation: null },
                  { text: '1776', pronunciation: null },
                  { text: '1858', pronunciation: null },
                  { text: '1947', pronunciation: null },
                ],
                correct: 0,
                explanation: 'Queen Elizabeth I granted the royal charter in 1600.',
              },
              {
                type: 'type-answer',
                id: 'be-1.1-ta',
                prompt: { text: 'In what year did direct British Crown rule (the Raj) begin in India?', sub: null, pronunciation: null },
                accept: ['1858'],
                explanation: 'The Government of India Act 1858 transferred power from the Company to the Crown.',
              },
            ],
            practical: {
              title: 'Build the timeline',
              instructions: 'Include both milestone years (1600 and 1858) in your short timeline note.',
              filename: 'timeline.txt',
              starter_code: 'Charter: 1600\nDirect Crown Rule (Raj): 1858',
              required_tokens: ['1600', '1858'],
              success_hint: '1600 royal charter preceded direct Crown rule in 1858.',
            },
          },
        ],
      },
      {
        id: '2',
        title: 'Decolonisation & Commonwealth',
        title_ja: '1945–1997',
        colour: '#14B8A6',
        status: 'building',
        summary: 'Independence movements after World War II and the modern Commonwealth.',
        lessons: [
          {
            id: 'british-empire-2.1',
            title: 'Indian Independence (1947)',
            objective: 'Analyse post-war independence negotiations',
            teach_cards: [],
            exercises: [],
            practical: null,
          },
        ],
      },
    ],
  };

  let generatedCourses: Record<string, unknown>[] = [];
  let lastTopic = 'British Empire';
  const aiState = {
    active: 'local_llama',
    providers: [
      { kind: 'local_llama', base_url: 'http://127.0.0.1:8780/v1', model: 'qwen-4-35b-a3b', key_configured: true, key_hint: '••••test' },
      { kind: 'claude', base_url: 'https://api.anthropic.com', model: 'claude-sonnet-4-5', key_configured: false, key_hint: null },
      { kind: 'chatgpt', base_url: 'https://api.openai.com/v1', model: 'gpt-4.1', key_configured: false, key_hint: null },
      { kind: 'gemini', base_url: 'https://generativelanguage.googleapis.com', model: 'gemini-2.5-pro', key_configured: false, key_hint: null },
      { kind: 'antigravity', base_url: 'http://127.0.0.1:8090/v1', model: 'gemini-2.5-pro', key_configured: false, key_hint: null },
    ],
  };

  await page.route('**/api/**', async (route) => {
    const req = route.request();
    const url = new URL(req.url());
    const p = url.pathname;
    const method = req.method();

    if (p === '/api/ai/providers') {
      if (method === 'PUT') {
        const body = JSON.parse(req.postData() || '{}');
        if (body.active) aiState.active = body.active;
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(aiState),
      });
    }

    if (p === '/api/ai/test') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ ok: true, provider: 'Local', detail: 'Connected to mock LLM' }),
      });
    }

    if (p === '/api/ai/refine') {
      const body = JSON.parse(req.postData() || '{}');
      lastTopic = body.raw_topic || 'British Empire';
      const notes = (body.refinement_notes || []).join(', ');
      const slug = lastTopic.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'custom';
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          course_slug: slug,
          refined_title: lastTopic,
          summary: `Real structured course on ${lastTopic}${notes ? ` (${notes})` : ''}.`,
          clarifying_question: `What part of ${lastTopic} matters most to you first?`,
          focus_chips: ['Origins', 'Key turning points', 'Primary sources', 'Modern legacy'],
          suggested_sources: ['Wikipedia', 'BBC History', 'OpenStax'],
          diagnostic_question: `Which statement best introduces ${lastTopic}?`,
          diagnostic_options: ['Starting from scratch', 'Know the headline dates', 'Ready for deep analysis'],
          provider_used: 'Local',
        }),
      });
    }

    if (p === '/api/ai/tutor') {
      const body = JSON.parse(req.postData() || '{}');
      const msg = String(body.message || '').toLowerCase();
      const cheating = Boolean(body.is_active_quiz) && (msg.includes('give me the answer') || msg.includes('just tell me'));
      const wantDiag = Boolean(body.want_diagram) || msg.includes('diagram') || msg.includes('parabola') || msg.includes('force') || msg.includes('sine');
      if (cheating) {
        return route.fulfill({
          status: 200,
          contentType: 'application/json',
          body: JSON.stringify({
            refused_direct_answer: true,
            headline: 'No spoilers — here is a clue',
            explanation: 'Focus on the timeline: the merchant charter came long before direct Crown administration.',
            guiding_question: 'Which event happened first: the 1600 charter or the 1858 transfer?',
            guardrail_notice: 'Active quiz guard: Pip guides without giving direct answers.',
            grounded_in_completed: ['Unit 1'],
            diagram: null,
          }),
        });
      }
      const diagram = wantDiag
        ? msg.includes('force')
          ? {
              title: 'Free-Body Force Balance',
              subtitle: 'Slide applied push F',
              domain: 'Physics',
              kind: 'force_vector',
              formula: 'F_net = F - f',
              slider_label: 'Applied push',
              slider_min: 0,
              slider_max: 20,
              slider_step: 1,
              slider_default: 12,
              slider_unit: 'N',
              graph_spec: null,
              vectors: [],
              bars: [],
              nodes: [],
              steps: [{ title: 'Balance', caption: 'Net force equals push minus friction.' }],
              takeaway: 'Unbalanced forces accelerate mass.',
            }
          : msg.includes('sine')
            ? {
                title: 'Sine Wave Explorer',
                subtitle: 'Change frequency',
                domain: 'Math',
                kind: 'function_graph',
                formula: 'y = sin(fx)',
                slider_label: 'Frequency',
                slider_min: 0.5,
                slider_max: 3.0,
                slider_step: 0.1,
                slider_default: 1.0,
                slider_unit: ' Hz',
                graph_spec: { x_label: 't', y_label: 'y', x_min: -3.14, x_max: 3.14, y_min: -2, y_max: 2, curve: { curve: 'sine', amplitude: 1.2, frequency: 1.0, phase: 0 } },
                vectors: [],
                bars: [],
                nodes: [],
                steps: [{ title: 'Frequency', caption: 'Higher f packs more cycles.' }],
                takeaway: 'f controls cycles per unit.',
              }
            : msg.includes('parabola')
              ? {
                  title: 'Parabola Explorer',
                  subtitle: 'Change curvature a',
                  domain: 'Math',
                  kind: 'function_graph',
                  formula: 'y = a x^2 - 1',
                  slider_label: 'Curvature a',
                  slider_min: -2.0,
                  slider_max: 2.0,
                  slider_step: 0.2,
                  slider_default: 1.0,
                  slider_unit: '',
                  graph_spec: { x_label: 'x', y_label: 'y', x_min: -3, x_max: 3, y_min: -3, y_max: 5, curve: { curve: 'quadratic', a: 1.0, b: 0.0, c: -1.0 } },
                  vectors: [],
                  bars: [],
                  nodes: [],
                  steps: [{ title: 'Curvature', caption: 'Larger a narrows the curve.' }],
                  takeaway: 'Sign of a flips the parabola.',
                }
              : {
                  title: 'Concept Flow',
                  subtitle: 'Trade to rule',
                  domain: 'History',
                  kind: 'concept_flow',
                  formula: null,
                  slider_label: null,
                  slider_min: 0,
                  slider_max: 1,
                  slider_step: 1,
                  slider_default: 0,
                  slider_unit: '',
                  graph_spec: null,
                  vectors: [],
                  bars: [],
                  nodes: [
                    { label: '1600 Charter', detail: 'Merchant monopoly' },
                    { label: '1757 Plassey', detail: 'Territorial control' },
                    { label: '1858 Raj', detail: 'Direct Crown rule' },
                  ],
                  steps: [
                    { title: 'Trade', caption: 'Founded as a trading company.' },
                    { title: 'Rule', caption: 'Shifted to administering territory.' },
                  ],
                  takeaway: 'Trade led to political rule.',
                }
        : null;
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          refused_direct_answer: false,
          headline: msg.includes('british empire') ? 'The British Empire Explained' : 'Pip Explains',
          explanation: msg.includes('british empire')
            ? 'The British Empire was the largest empire in history, spanning territories across North America, India, Africa, Australia, and the Caribbean between the 16th and 20th centuries.'
            : `Here is a direct explanation for: ${body.message}`,
          guiding_question: 'Which aspect would you like to explore next?',
          guardrail_notice: 'Answered live by Local',
          grounded_in_completed: body.completed_lessons || [],
          diagram,
        }),
      });
    }

    if (p === '/api/courses' && method === 'GET') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(generatedCourses),
      });
    }

    if (p === '/api/courses/generate' && method === 'POST') {
      generatedCourses = [britishEmpireCourse];
      return route.fulfill({
        status: 202,
        contentType: 'application/json',
        body: JSON.stringify({ job_id: 'job-be-1', course_id: 'british-empire' }),
      });
    }

    if (p.startsWith('/api/courses/jobs/')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          id: 'job-be-1',
          course_id: 'british-empire',
          stage: 'unit1_ready',
          detail: 'Unit 1 ready! Remaining units are building in the background.',
          progress_pct: 100,
          status: 'unit1_ready',
          error: null,
          course: britishEmpireCourse,
        }),
      });
    }

    if (p === '/api/courses/british-empire') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(britishEmpireCourse),
      });
    }

    if (p === '/api/terminal/exec') {
      const body = JSON.parse(req.postData() || '{}');
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          exit_code: 0,
          stdout: body.command === 'rustc --version' ? 'rustc 1.100.1 (20ddd0171 2026-11-25)' : `ran: ${body.command}`,
          stderr: '',
          duration_ms: 14,
        }),
      });
    }

    if (p === '/api/review/practical') {
      const body = route.request().postDataJSON();
      return route.fulfill({ json: { passed: !!body.answer && !body.run_only, feedback: 'Reviewed fixture' } });
    }
    if (p === '/api/review/submission') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          filename: 'main.rs',
          detected_format: '.rs (Programming)',
          inspector_tool: 'rustc + clippy',
          vetted_plugin: true,
          score_pct: 75,
          passed: true,
          strengths: ['Valid Rust entrypoint found'],
          best_practice_notes: ['Avoid .unwrap() in production code; prefer ? or match.'],
          next_steps: ['Replace unwrap() with explicit handling'],
          compiler_tool: 'rustc',
          compiler_passed: true,
          compiler_output: '',
        }),
      });
    }

    if (p === '/api/labs/workspace') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          host_path: '/home/learner/projects/lore-labs/test',
          vscode_ssh_uri: 'vscode://vscode-remote/ssh-remote+lore-host/home/learner/projects/lore-labs/test',
          files: ['main.rs'],
        }),
      });
    }

    if (p.startsWith('/api/storage/')) {
      return route.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' });
    }

    return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error":"not mocked"}' });
  });
}

/**
 * Enroll the Japanese seed course cleanly through `/kit/japanese` -> Start course.
 */
export async function seedJapaneseCourse(page: Page) {
  await page.goto('/kit/japanese');
  await page.waitForSelector('[data-testid="kit-start-course"]', { timeout: 30_000 });
  await page.evaluate(() => localStorage.setItem('lore.ai_setup_done.v1', 'true'));
  await page.getByTestId('kit-start-course').click();
  await page.waitForSelector('.path', { timeout: 30_000 });
}

/**
 * Advance through Stage 1 (Teach cards) of a lesson until Stage 2 (Quiz) is active.
 */
export async function passTeachStage(page: Page) {
  const btn = page.getByTestId('teach-start-quiz');
  for (let i = 0; i < 60; i++) {
    if (await btn.isVisible().catch(() => false)) {
      await btn.click();
      await page.waitForTimeout(80);
    } else {
      break;
    }
  }
}

/**
 * Finish Stage 3 (Hands-on Practical task) when a lesson includes one.
 */
export async function finishPracticalStage(page: Page) {
  const finish = page.getByTestId('practical-finish');
  if (await finish.isVisible().catch(() => false)) {
    await page.route('**/api/review/practical', async route => {
      const body = route.request().postDataJSON();
      expect(body.answer).toBe('こんにちは');
      await route.fulfill({ json: { passed: true, feedback: 'Correct greeting' } });
    });
    await page.getByTestId('practical-editor').fill('こんにちは');
    await page.getByTestId('practical-check').click();
    await finish.click();
  }
}

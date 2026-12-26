// Templates run entirely on this device. Only ASK sends the edited question.
(() => {
  const templates = [
    ['starting-point', 'Find my starting point', 'Learn', ['Topic', 'What I can already do'],
      ([topic, level]) => `I want to learn ${topic}. So far I can do this\n${level}\n\nGive me one small diagnostic task. Wait for my attempt, identify the earliest missing skill, then teach that skill with one worked example and let me try a similar task.`],
    ['step-by-step', 'Solve one step at a time', 'Practice', ['Problem', 'My working so far'],
      ([problem, work]) => `Here is the problem\n${problem}\n\nMy working so far\n${work}\n\nFind my first doubtful step. Ask a single question to help me fix it, then wait. Give a smaller clue if I struggle. Let me carry out the remaining steps myself.`],
    ['compare-methods', 'Compare two methods', 'Learn', ['Task', 'Two methods to compare'],
      ([task, methods]) => `For this task\n${task}\n\nCompare these approaches\n${methods}\n\nWork through the same tiny example with both. Explain one trade-off and a case where each works well. Give me a new case and ask me to choose a method and justify it.`],
    ['exam-practice', 'Practice exam and marking rubric', 'Exam prep', ['Subject and level', 'Topics or learning outcomes'],
      ([level, topics]) => `Set an original 15-minute practice exam for ${level} covering\n${topics}\n\nWrite three questions worth ten marks in total, progressing from recall to application. Show marks and a brief marking rubric without revealing solutions. Wait for my answers, then mark each criterion, explain lost marks and give me one targeted retry. Label any assumptions about the syllabus.`],
    ['study-guide', 'Printable study guide', 'Review', ['Topic', 'My notes or syllabus'],
      ([topic, notes]) => `Make a compact, printable study guide for ${topic}. Use these notes as your source\n${notes}\n\nDefine the key terms in plain language, work through one example and identify a common mix-up. Finish with three closed-book questions and a separate answer key. Flag anything these notes leave uncertain.`],
    ['handoff', 'Continue with another tutor', 'Review', ['Next learning goal'],
      ([goal]) => `Prepare a self-contained handoff for another tutor. My next goal is ${goal}. Use our work in this chat to summarise what I demonstrated, where I needed help, an unresolved question and the next small practice task. Distinguish my answers from the explanations you gave. Leave out personal details.`],
    ['debug-code', 'Trace a program', 'Practice', ['Programming language and code', 'What I expected'],
      ([code, expected]) => `Help me trace this program\n${code}\n\nI expected\n${expected}\n\nChoose a small input and show how the values change as each instruction runs. Pause before the first surprising result and ask me to predict it. Explain what you inferred and whether you actually ran anything.`],
    ['language-drill', 'Read, write and speak', 'Practice', ['Language and level', 'Phrase or situation'],
      ([language, phrase]) => `Teach me one usable phrase in ${language} for this situation\n${phrase}\n\nGive the phrase, a phonetic reading and the meaning separately. Explain the smallest useful pattern. Ask me to read it aloud, then write one variation. Wait for my attempt before correcting it. Judge pronunciation only if you have audio.`],
    ['teach-back', 'Check my explanation', 'Review', ['Concept', 'My explanation'],
      ([topic, explanation]) => `I am explaining ${topic} in my own words\n${explanation}\n\nPoint out one thing I explained accurately and one gap or misleading detail. Show why the distinction matters using a concrete example. Ask me to revise the explanation before you offer a model answer.`],
    ['revision-plan', 'Build a revision plan', 'Exam prep', ['Exam date and available study time', 'Topics and weak spots'],
      ([schedule, topics]) => `Plan revision around my available time\n${schedule}\n\nThese are the topics and weak spots\n${topics}\n\nSchedule short recall sessions and spaced retries. Put the hardest topics early, reserve time for a timed check, and give each session a specific test of success. Ask for missing dates before scheduling.`],
  ].map(([slug, title, topic, fields, build]) => ({slug, title, topic, fields, build}));

  const usageKey = 'lore.prompt-use.v1';
  function usage() {
    try { return JSON.parse(localStorage.getItem(usageKey)) || {}; }
    catch { return {}; }
  }
  function remember(slug) {
    try {
      const log = usage();
      log[slug] = {last:Date.now(), count:(Number(log[slug]?.count)||0)+1};
      localStorage.setItem(usageKey, JSON.stringify(log));
    } catch { /* Clipboard and drafts also work without storage. */ }
  }
  function add(parent, tag, text, cls) {
    const el = document.createElement(tag);
    if (text) el.textContent = text;
    if (cls) el.className = cls;
    parent.append(el);
    return el;
  }
  function button(parent, text, click, cls = 'chip') {
    const el = add(parent, 'button', text, cls);
    el.type = 'button';
    el.onclick = click;
    return el;
  }
  function select(parent, label, options) {
    const el = add(parent, 'select');
    el.setAttribute('aria-label', label);
    for (const option of options) add(el, 'option', option);
    return el;
  }

  function openLibrary(trigger, linked) {
    if (document.querySelector('.prompt-dialog')) return;
    const dialog = add(document.body, 'dialog', '', 'prompt-dialog');
    dialog.setAttribute('aria-labelledby', 'pip-prompt-heading');
    const header = add(dialog, 'header');
    const heading = add(header, 'h2', 'Prompt library');
    heading.id = 'pip-prompt-heading';
    button(header, 'Close', () => dialog.close());
    const browse = add(dialog, 'div', '', 'prompt-browse');
    const search = add(browse, 'input');
    search.type = 'search';
    search.placeholder = 'Search prompts';
    search.setAttribute('aria-label', 'Search prompts');
    const filters = add(browse, 'div', '', 'prompt-filters');
    const category = select(filters, 'Filter prompts', ['All topics', ...new Set(templates.map(t=>t.topic))]);
    const order = select(filters, 'Sort prompts', ['Recently used','Most used','A–Z']);
    const list = add(browse, 'ul');
    const editor = add(dialog, 'div', '', 'prompt-editor');
    const drafts = new Map();
    const watch = new MutationObserver(() => {
      if (!trigger.isConnected) dialog.close();
    });
    dialog.onclose = () => { watch.disconnect(); dialog.remove(); };
    watch.observe(document.body, {subtree:true, childList:true});

    function render() {
      const q = search.value.toLowerCase().trim();
      const items = templates.filter(t =>
        (!category.selectedIndex || t.topic === category.value) &&
        [t.title, t.topic, ...t.fields].join(' ').toLowerCase().includes(q));
      const log = usage();
      const key = order.selectedIndex === 1 ? 'count' : 'last';
      items.sort((a,b) => order.selectedIndex === 2 ? a.title.localeCompare(b.title) :
        (log[b.slug]?.[key]||0) - (log[a.slug]?.[key]||0));
      list.replaceChildren();
      for (const item of items) {
        const row = button(add(list, 'li'), item.title, () => edit(item), 'prompt-row');
        add(row, 'span', item.topic);
      }
      if (!items.length) add(list, 'li', 'No matching prompts. Try another topic or search.');
    }

    function edit(item) {
      heading.textContent = item.title;
      browse.hidden = true;
      editor.hidden = false;
      editor.replaceChildren();
      button(editor, 'All prompts', () => {
        heading.textContent = 'Prompt library';
        editor.hidden = true;
        browse.hidden = false;
        render();
        search.focus();
      });
      const values = drafts.get(item.slug) || item.fields.map(()=>'');
      drafts.set(item.slug, values);
      const inputs = item.fields.map((label, i) => {
        const field = add(add(editor, 'label', label), 'textarea');
        field.rows = 2;
        field.maxLength = 5000;
        field.value = values[i];
        field.oninput = () => { values[i] = field.value; update(); };
        return field;
      });
      add(editor, 'h3', 'Preview');
      const preview = add(editor, 'p', '', 'prompt-preview');
      const actions = add(editor, 'div', '', 'prompt-actions');
      const status = add(editor, 'p');
      status.setAttribute('role','status');
      const fallback = add(editor, 'textarea');
      fallback.setAttribute('aria-label','Copy manually');
      fallback.hidden = true;
      async function copy(text, label) {
        try {
          await navigator.clipboard.writeText(text);
          if (label === 'Prompt') remember(item.slug);
          status.textContent = label + ' copied.';
          fallback.hidden = true;
        } catch {
          status.textContent = 'Select and copy the text below.';
          fallback.value = text;
          fallback.readOnly = true;
          fallback.hidden = false;
          fallback.focus();
          fallback.select();
        }
      }
      const insert = button(actions, 'Add to draft', () => {
        const field = document.querySelector('.pip-tutor [data-testid="pip-tab-input"]');
        if (!field) return;
        const combined = (field.value ? field.value + '\n\n' : '') + preview.textContent;
        if (field.maxLength > 0 && combined.length > field.maxLength) {
          status.textContent = 'This would exceed the draft limit. Shorten the prompt or copy it separately.';
          return;
        }
        field.value = combined;
        field.dispatchEvent(new Event('input',{bubbles:true}));
        field.dispatchEvent(new Event('change',{bubbles:true}));
        remember(item.slug);
        dialog.close();
        field.focus();
        field.setSelectionRange(combined.length, combined.length);
      }, 'btn btn-amber');
      const copyPrompt = button(actions, 'Copy prompt', () => copy(preview.textContent, 'Prompt'));
      button(actions, 'Copy link', () => {
        const local = location.hostname === 'tauri.localhost' || location.protocol === 'tauri:';
        const path = '/pip?prompt=' + item.slug;
        copy(local ? path : location.origin + path, 'Template link');
      });
      add(editor, 'p', 'Links open the blank template. Your entries stay out of the link.');
      function update() {
        const parts = values.map(v => v.trim());
        preview.textContent = item.build(parts.map((v,i)=>v || '['+item.fields[i]+']'));
        insert.disabled = copyPrompt.disabled = parts.some(v=>!v);
        status.textContent = '';
        fallback.hidden = true;
      }
      update();
      dialog.scrollTop = 0;
      inputs[0].focus();
    }
    search.oninput = category.onchange = order.onchange = render;
    editor.hidden = true;
    render();
    dialog.showModal();
    if (linked) edit(linked);
    else search.focus();
  }

  document.addEventListener('click', event => {
    const trigger = event.target.closest('[data-pip-prompts]');
    if (trigger) openLibrary(trigger);
  });
  // Only an exact built-in slug may open an empty template. Links never send.
  const slug = new URLSearchParams(location.search).get('prompt');
  const linked = templates.find(item => item.slug === slug);
  if (linked && location.pathname === '/pip') {
    const wait = new MutationObserver(() => {
      if (location.pathname !== '/pip') return wait.disconnect();
      const trigger = document.querySelector('.pip-tutor [data-pip-prompts]');
      if (!trigger || document.querySelector('.pair-server[open]')) return;
      wait.disconnect();
      openLibrary(trigger, linked);
    });
    wait.observe(document, {subtree:true, childList:true});
  }
})();

(() => {
  window.loreEndpoint=path=>{
    const base=localStorage.getItem('lore.server_url.v1')||'';
    return base.replace(/\/+$/,'')+path;
  };
  const names={codex:'ChatGPT · Codex',agy:'Google Antigravity',local_llama:'Local model',
    claude:'Claude API',chatgpt:'OpenAI API',gemini:'Gemini API',antigravity:'Antigravity gateway'};
  const uses={outline:'Course plans',lessons:'Lessons',tutor:'Ask Pip',practical:'Practical feedback',dialogue:'Language practice'};
  function add(parent,tag,text,cls){
    const el=document.createElement(tag);
    if(cls)el.className=cls;
    if(text)el.textContent=text;
    parent.append(el);
    return el;
  }
  function button(parent,text,action){
    const b=add(parent,'button',text);
    b.type='button';
    b.onclick=action;
    return b;
  }
  function account(root,endpoint,id,choose){
    const card=add(root,'section','','account-card');
    const label=id==='codex'?'ChatGPT':'Antigravity';
    add(card,'strong',names[id]);
    const status=add(card,'p','Checking sign-in…');
    status.setAttribute('role','status');
    const actions=add(card,'div','','account-actions');
    const url=endpoint.replace(/\/team$/,'/accounts/'+id);
    const call=async(action,session,code)=>{
      const r=await fetch(url,{method:'POST',cache:'no-store',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({action,session,code}),signal:AbortSignal.timeout(18000)});
      if(!r.ok)throw Error({401:'Your Lore session has ended. Enter your server access key to continue.',
        403:'This address is not the one your server was set up for. Open Lore at its LORE_ORIGIN address.',
        409:'Another sign-in is in progress. Cancel it or wait ten minutes.'}[r.status]
        ||'The server could not complete this (HTTP '+r.status+'). Try again.');
      return r.json();
    };
    function fail(e){
      actions.replaceChildren();
      status.textContent=e.message;
      button(actions,'Refresh',()=>load());
    }
    function copy(text,title){
      button(actions,title,async e=>{
        try{await navigator.clipboard.writeText(text);e.target.textContent='Copied';}
        catch{const box=add(actions,'textarea');box.readOnly=true;box.value=text;box.select();}
      }).className='quiet';
    }
    async function start(){
      const session=Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
      let ended=false,phase='',timer,revision=0;
      const cancel=()=>{
        ended=true;clearTimeout(timer);
        actions.replaceChildren();
        call('cancel',session).catch(()=>{}).finally(()=>{if(card.isConnected)load();});
      };
      async function step(action,code){
        if(ended)return;
        if(!card.isConnected){cancel();return;}
        try{
          const request=++revision;
          const answer=await call(action,session,code);
          if(ended||request!==revision)return;
          if(answer.phase==='connected'){ended=true;await load();return;}
          if(answer.phase==='failed')throw Error('Sign-in expired or failed. Check your account permissions and try again.');
          if(phase!==answer.phase){
            phase=answer.phase;
            actions.replaceChildren();
            status.textContent=phase==='checking'?'Confirming your account…':'Preparing secure sign-in…';
            if(phase==='waiting'){
              status.textContent=id==='codex'
                ?'Enter this one-time code on OpenAI’s page. Enable device code authorization in ChatGPT security settings if prompted. Keep this page open.'
                :'Sign in with Google, then paste the one-time authorization code here to finish in the official Antigravity app.';
              if(answer.device){
                add(actions,'code',answer.device);
                copy(answer.device,'Copy code');
              }
              const link=add(actions,'a',id==='agy'?'Continue with Google ↗':'Continue with OpenAI ↗');
              const target=new URL(answer.url);
              if(target.origin!==(id==='agy'?'https://accounts.google.com':'https://auth.openai.com'))throw Error('Unexpected sign-in address.');
              link.href=target.href;link.target='_blank';link.rel='noopener noreferrer';
              copy(answer.url,'Copy link');
              if(id==='agy'){
                const box=add(actions,'input');
                box.type='password';box.autocomplete='off';box.placeholder='One-time authorization code';
                box.setAttribute('aria-label',box.placeholder);
                const finish=button(actions,'Finish sign-in',()=>{
                  const value=box.value.trim();
                  if(!/^[!-~]{8,2048}$/.test(value)){status.textContent='Paste only the authorization code from Google.';return;}
                  clearTimeout(timer);box.value='';finish.disabled=true;step('finish',value);
                });
              }
            }
            button(actions,'Cancel',cancel).className='quiet';
          }
          if(id==='codex'||phase!=='waiting')setTimeout(()=>step('poll'),1800);
          else timer=setTimeout(()=>{if(!ended&&phase==='waiting')step('poll');},10000);
        }catch(e){
          if(!ended){ended=true;call('cancel',session).catch(()=>{});fail(e);}
        }
      }
      actions.replaceChildren();
      status.textContent='Starting sign-in…';
      step('start');
    }
    async function load(){
      actions.replaceChildren();
      try{
        const state=await call('status');
        status.textContent=state.connected?(state.dedicated?'Signed in for Lore':'Signed in on this server'):'Signed out';
        if(state.connected){
          button(actions,'Use as lead',()=>choose(id));
          button(actions,'Test',async e=>{
            e.target.disabled=true;
            try{
              const r=await fetch(endpoint+'/test',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({provider:id})});
              const answer=await r.json();
              status.textContent=answer.ok?'Connected · Test passed':answer.error||'No confirmation received.';
            }catch{status.textContent='Connection test failed.';}
            e.target.disabled=false;
          }).className='quiet';
        }
        if(state.enabled){
          button(actions,state.connected?'Sign in with another account':'Sign in with '+label,start);
          if(state.connected&&state.dedicated)button(actions,'Sign out',async()=>{
            if(!confirm('Sign out of '+label+' for all devices on this Lore server? Change the teaching team if this provider is selected.'))return;
            actions.replaceChildren();
            try{await call('disconnect');await load();}catch(e){fail(e);}
          }).className='quiet';
        }else if(!state.installed){
          status.textContent='The official '+(id==='codex'?'Codex':'Antigravity')+' command is not installed on your Lore server. Install it there under the account that runs Lore, then select Refresh.';
          const guide=add(actions,'a','Install guide ↗');
          guide.href=id==='codex'?'https://developers.openai.com/codex/cli':'https://antigravity.google/docs/cli/headless/';
          guide.target='_blank';guide.rel='noopener noreferrer';
          button(actions,'Refresh',()=>load()).className='quiet';
        }else if(!state.connected){
          status.textContent='Signing in from this page is switched off on your Lore server. Run this there once, then select Refresh.';
          const command='mkdir -p ~/.local/share/lore/accounts && touch ~/.local/share/lore/accounts/enabled';
          add(actions,'code',command);
          copy(command,'Copy command');
          button(actions,'Refresh',()=>load()).className='quiet';
        }
      }catch(e){fail(e);}
    }
    load();
  }

  async function mount(root){
    root.dataset.mounted='true';
    root.className='teaching-team';
    const endpoint=root.dataset.teamUrl;
    const title=add(root,'h2','Teaching team');
    const info=add(root,'p','One lead writes the answer. Optional reviewers suggest improvements before the lead responds.');
    let data,code=0;
    try{
      const response=await fetch(endpoint,{cache:'no-store'});
      code=response.status;
      if(!response.ok)throw Error();
      data=await response.json();
      if(!data.settings)throw Error();
    }catch{
      info.textContent=code===401?'Your Lore session has ended. Enter your server access key, then select Retry.'
        :code?'Your Lore server answered but could not load team settings (HTTP '+code+'). It may need an update.'
        :'Could not reach your Lore server. Check that this device is on your private network.';
      button(root,'Retry',()=>{root.replaceChildren();mount(root);});
      return;
    }
    const s=data.settings;
    const summary=add(root,'p','','team-summary');
    const accounts=add(root,'div','','account-list');
    add(accounts,'h3','Subscription accounts');
    add(accounts,'p','Sign in on a private Lore server you trust. Everyone using this server shares the selected accounts and their plan limits. Tests use a short prompt.');
    for(const id of ['codex','agy']){
      account(accounts,endpoint,id,value=>{
        lead.value=value;refresh();lead.focus();
        status.textContent='Select Save teaching team to apply this choice.';
      });
    }
    const leadLabel=add(root,'label','Lead teacher');
    const lead=add(leadLabel,'select');
    for(const id of ['','codex','agy']){
      const opt=add(lead,'option',names[id]||'Active individual provider');
      opt.value=id;
      opt.disabled=!!id&&!data[id];
    }
    lead.value=s.lead;
    function choices(title,options,selected){
      const group=add(root,'fieldset');
      add(group,'legend',title);
      const grid=add(group,'div','','team-grid');
      return Object.entries(options).map(([id,name])=>{
        const label=add(grid,'label');
        const input=add(label,'input');
        input.type='checkbox';
        input.checked=selected.includes(id);
        input.value=id;
        add(label,'span',name);
        return input;
      });
    }
    const reviewers=choices('Reviewers · choose up to three',names,s.reviewers);
    const scopes=choices('Ask for help with',uses,s.scopes);
    const selected=inputs=>inputs.filter(i=>i.checked&&!i.disabled).map(i=>i.value);
    function refresh(){
      for(const input of reviewers){
        input.disabled=lead.value===input.value||data[input.value]===false;
        if(input.disabled)input.checked=false;
      }
    }
    lead.onchange=refresh;
    refresh();
    const manual=add(accounts,'details');
    add(manual,'summary','Claude · API credits or manual handoff');
    add(manual,'p','Anthropic does not let other apps sign in with a Claude plan. Max, Ultra and Team plans include monthly API credits instead. Claim them on claude.ai under Settings, Billing, create an API key in the Claude Console, then add it below under Individual providers, Claude.');
    const credits=add(manual,'a','How plan credits work ↗');
    credits.href='https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers';
    credits.target='_blank';credits.rel='noopener noreferrer';
    add(manual,'p','Without a key, copy a brief to Claude, then paste its advice below. Lore stores it for the matching subject on this server. Clear the advice and save to remove it.');
    const topic=add(manual,'input');
    topic.placeholder='Subject, e.g. Rust';
    topic.setAttribute('aria-label','Review subject');
    topic.value=s.subject||'';
    const request=add(manual,'textarea');
    request.readOnly=true;
    request.setAttribute('aria-label','Prompt for Claude');
    const update=()=>{request.value='Help me teach '+(topic.value.trim()||'[subject]')+'. Suggest the first prerequisites, a small worked example, a misconception to check and a fair practice activity. Give concise advice for the teacher.';};
    topic.oninput=update;update();
    button(manual,'Copy brief',async e=>{
      try{await navigator.clipboard.writeText(request.value);e.target.textContent='Copied';}
      catch{request.focus();request.select();}
    });
    const link=add(manual,'a','Sign in at Claude ↗');
    link.href='https://claude.ai/new';link.target='_blank';link.rel='noopener noreferrer';
    const notes=add(manual,'textarea');
    notes.setAttribute('aria-label','Claude teaching advice');
    notes.placeholder='Paste teaching advice here';
    notes.value=s.brief;
    add(root,'p','Selected models receive relevant lesson or learner text, including submitted code for practical reviews. Voice recordings stay on your Lore server. APIs may incur charges. Configure keys below. The active lead is skipped as a reviewer.');
    const save=button(root,'Save teaching team',async()=>{
      const config={lead:lead.value,reviewers:selected(reviewers),scopes:selected(scopes),brief:notes.value.trim(),subject:topic.value.trim()};
      if(config.reviewers.length>3){status.textContent='Choose up to three reviewers.';return;}
      if(config.reviewers.length&&!config.scopes.length){status.textContent='Choose when to request reviews.';return;}
      if(config.brief&&!config.subject){status.textContent='Enter the subject for the pasted advice.';return;}
      save.disabled=true;
      try{
        const r=await fetch(endpoint,{method:'PUT',headers:{'Content-Type':'application/json'},body:JSON.stringify(config)});
        if(!r.ok)throw Error();
        status.textContent='Team saved. New requests use these settings.';
        show(config);
      }catch{status.textContent='Could not save. Check the connection and keep pasted advice under 6 KB.';}
      save.disabled=false;
    });
    const status=add(root,'p',data.report?'Last review · '+data.report:'');
    status.setAttribute('role','status');
    function show(t){summary.textContent=(names[t.lead]||'Active provider')+' leads · '+(t.reviewers.map(id=>names[id]).join(', ')||'Solo');}
    show(s);
  }
  const scan=()=>document.querySelectorAll('[data-team-url]:not([data-mounted])').forEach(mount);
  new MutationObserver(scan).observe(document.documentElement,{childList:true,subtree:true});
  scan();
})();

// An ungraded study session. Source text stays in memory unless explicitly saved here.
(()=>{
  const attemptsKey='lore.study.attempts.v1';
  const sessions=new Map();
  function read(key,fallback){
    try{return JSON.parse(localStorage.getItem(key))??fallback}catch{return fallback}
  }
  function write(key,value){
    try{localStorage.setItem(key,JSON.stringify(value));return true}catch{return false}
  }
  function node(parent,tag,text='',cls=''){
    const el=document.createElement(tag);el.className=cls;el.textContent=text;parent.append(el);return el;
  }
  function button(parent,text,fn,cls=''){
    const b=node(parent,'button',text,cls);b.type='button';b.onclick=fn;return b;
  }
  function input(parent,title,val='',rows=0,max=350){
    const l=node(parent,'label',title);
    const n=node(l,rows?'textarea':'input');n.value=val;n.maxLength=max;
    if(rows)n.rows=rows;
    return n;
  }
  const fresh=()=>({topic:'',source:'',level:'New to this',deadline:'',mode:'Learn',entries:[],route:[],draft:'',ask:'',question:'',confidence:50,save:false,step:0});
  function open(launch,requested=''){
    if(document.querySelector('dialog.studio'))return;
    const {courseId:id,title}=launch.dataset, key='lore.study.session.v1.'+id;
    let s=sessions.get(id)||read(key,null)||fresh(),req=null,timer;
    if(requested&&requested!==s.topic){
      if((s.question||s.source||s.draft||s.topic)&&!confirm('Start this topic instead of the current practice session?'))return;
      s=fresh();
      s.topic=requested.slice(0,350);
      if(/\bexam\b/i.test(requested))s.mode='Exam prep';
      localStorage.removeItem(key);
    }
    const modal=node(document.body,'dialog','','studio');
    modal.setAttribute('aria-label','Quick study');
    const bar=node(modal,'header','','studio-bar');
    const heading=node(bar,'strong','Quick study');
    const clock=node(bar,'small');
    button(bar,'Close',()=>modal.close());
    const body=node(modal,'div','','studio-body');
    const note=node(modal,'div','','studio-status');note.setAttribute('role','status');
    function persist(){
      sessions.set(id,s);
      if(s.save&&!write(key,s))note.textContent='Device storage is full. This session is only in memory.';
    }
    function stop(){
      req?.abort();req=null;
    }
    modal.onclose=()=>{stop();clearInterval(timer);persist();modal.remove()};
    const observe=new MutationObserver(()=>{if(!launch.isConnected||launch.dataset.courseId!==id||document.querySelector('.pair-server[open]')){
      if(modal.open)modal.close();observe.disconnect();
    }});
    observe.observe(document.body,{childList:true,subtree:true,attributes:true,attributeFilter:['data-course-id','open']});
    modal.addEventListener('close',()=>observe.disconnect());
    modal.showModal();
    function clear(title){
      clearInterval(timer);clock.textContent='';heading.textContent=title;
      body.replaceChildren();body.scrollTop=0;note.textContent='';
    }
    function attempts(){
      return Object.values(read(attemptsKey,{})).filter(a=>a[0]===id).sort((a,b)=>a[4]-b[4]);
    }
    function progress(){
      clear('Practice history');
      const list=attempts();
      node(body,'h2',title);
      if(!list.length)node(body,'p','Check your first answer to start tracking practice.');
      else{
        const recent=list.slice(-25);
        node(body,'p','Replay up to 25 recent checks. Filled dots show correct first attempts. Open dots show topics worth another try.');
        const strip=node(body,'ol','','studio-trace');
        const detail=node(body,'p','','studio-detail');
        const draw=i=>{
          const [,topic,ok,confidence,t]=recent[i];
          Array.from(strip.children).forEach((li,n)=>li.classList.toggle('future',n>i));
          detail.textContent=new Date(t).toLocaleDateString()+' · '+topic+' · '+(ok?'Correct':'Review')+' · '+confidence+'% confident';
        };
        recent.forEach(([,topic,ok],i)=>{
          const li=node(strip,'li');const b=button(li,ok?'●':'○',()=>draw(i),ok?'hit':'miss');
          b.setAttribute('aria-label',(i+1)+' · '+topic+(ok?' correct':' review'));
        });
        draw(recent.length-1);
        const tools=node(body,'div','','studio-row');
        button(tools,'Replay',()=>{
          clearInterval(timer);let i=0;draw(i);
          if(recent.length>1)timer=setInterval(()=>{draw(++i);if(i===recent.length-1)clearInterval(timer)},650);
        });
        const filter=button(tools,'Needs work',()=>{needs=!needs;filter.setAttribute('aria-pressed',String(needs));refresh()});
        let needs=false;
        const topics=node(body,'div','','studio-topics');
        function refresh(){
          topics.replaceChildren();
          const rows=Array.from(new Set(list.map(a=>a[1]))).map(topic=>{
            const checks=list.filter(a=>a[1]===topic),last=checks.at(-1),correct=checks.filter(a=>a[2]).length;
            return {topic,correct,total:checks.length,weak:!last[2]||last[3]<60,score:correct/checks.length};
          }).sort((a,b)=>Number(b.weak)-Number(a.weak)||a.score-b.score);
          for(const row of rows.filter(r=>!needs||r.weak)){
            const card=node(topics,'article');
            node(card,'strong',row.topic);
            const m=node(card,'progress');m.max=row.total;m.value=row.correct;m.setAttribute('aria-label','Correct first attempts');
            node(card,'small',row.correct+' of '+row.total+' correct'+(row.weak?' · Review':''));
            button(card,'Practise',()=>{if(reset()){s.topic=row.topic;setup()}});
          }
          if(!topics.childElementCount)node(topics,'p','No weak topics in recent checks.');
        }
        refresh();
      }
      button(body,'Back to study',render);
    }
    function reset(){
      if((s.question||s.source||s.draft||s.topic)&&!confirm('Replace this study session? Export any notes you want to keep first.'))return false;
      stop();s=fresh();sessions.delete(id);localStorage.removeItem(key);return true;
    }
    function saveOption(parent){
      const label=node(parent,'label','','studio-save');
      const box=node(label,'input');box.type='checkbox';box.checked=s.save;
      label.append('Keep this session and its notes on this device');
      box.onchange=()=>{s.save=box.checked;if(!s.save)localStorage.removeItem(key);persist()};
    }
    function setup(){
      clear('Quick study');
      node(body,'small',title,'studio-kicker');
      node(body,'h2','What would you like to work on?');
      const modes=node(body,'div','','studio-row');
      for(const mode of ['Learn','Check my work','Exam prep']){
        const b=button(modes,mode,()=>{s.mode=mode;setup()});b.setAttribute('aria-pressed',String(s.mode===mode));
      }
      const mark=s.mode==='Check my work';
      const topic=input(body,mark?'Question or problem':'Topic or skill',s.topic,mark?3:0);
      topic.placeholder=mark?'Paste the original question here':'For example, how Rust loops work';
      topic.oninput=()=>{s.topic=topic.value};
      if(mark){
        const work=input(body,'Your working',s.draft,4,5000);
        work.oninput=()=>{s.draft=work.value};
        dictate(work,'working');
      }else{
        const row=node(body,'div','','studio-row');
        const level=node(node(row,'label','Starting point'),'select');
        for(const v of ['New to this','Know the basics','Ready to apply'])level.add(new Option(v,v,false,v===s.level));
        level.onchange=()=>{s.level=level.value};
        if(s.mode==='Exam prep'){
          const date=input(row,'Exam date',s.deadline);date.type='date';date.value=s.deadline;
          date.onchange=()=>{s.deadline=date.value};
        }
      }
      const details=node(body,'details');
      details.open=!!s.source;
      node(details,'summary','Use my own study material');
      node(details,'p','Paste your notes or choose a file from this device or a connected drive. PDFs go to your Lore server for text extraction. Other supported files open on this device.');
      const upload=node(details,'input');upload.type='file';upload.accept=window.loreStudyAccept+',.pdf';
      upload.setAttribute('aria-label','Study file');
      const source=input(details,'Preview and edit the excerpt',s.source,6,30000);
      const count=node(details,'small');
      source.oninput=()=>{s.source=source.value;count.textContent=s.source.length.toLocaleString()+' / 10,000 characters for Pip';};
      source.oninput();
      upload.onchange=async()=>{
        const file=upload.files[0];if(!file)return;
        if(s.source&&!confirm('Replace the current excerpt with text from this file?')){upload.value='';return}
        const op=req=new AbortController();
        upload.disabled=start.disabled=source.disabled=true;
        note.textContent='Opening file…';
        try{
          let text;
          if(/\.pdf$/i.test(file.name)){
            if(file.size>8*1024*1024)throw Error('Choose a PDF under 8 MiB.');
            const r=await fetch(window.loreEndpoint('/api/study/pdf'),{method:'POST',headers:{'Content-Type':'application/pdf'},body:file,signal:op.signal});
            const data=await r.json().catch(()=>({}));
            if(!r.ok||!data.text)throw Error(data.error||'PDF extraction unavailable. Paste an excerpt instead.');
            text=data.text+(data.truncated?'\n[Preview shortened]':'');
          }else text=await window.loreStudyFile(file);
          if(!upload.isConnected||op.signal.aborted)return;
          source.value=text.slice(0,10000).replace(/[\ud800-\udbff]$/,'');source.oninput();
          note.textContent=text.length>10000?'Only the first 10,000 characters are selected. Review the excerpt before sending.':'Review the text before sending.';
        }catch(e){if(!op.signal.aborted)note.textContent=e.message}
        finally{if(req===op)req=null;upload.disabled=start.disabled=source.disabled=false;upload.value=''}
      };
      saveOption(body);
      node(body,'small','Starting sends your topic, selected text and answers to your configured teacher. Topic and first-attempt results sync with your Lore server. Practice does not affect course grades.');
      const tools=node(body,'div','','studio-row');
      const start=button(tools,mark?'Check working':'Plan my session',()=>{
        if(!s.topic.trim()){topic.focus();note.textContent='Add a topic or question first.';return}
        if(s.source.length>10000){details.open=true;source.focus();note.textContent='Shorten the excerpt to 10,000 characters.';return}
        if(mark&&!s.draft.trim()){note.textContent='Add your working so Pip can check it.';return}
        run(mark?'check':'start');
      },'studio-primary');
      button(tools,'Practice history',progress);
      if(s.topic||s.source)button(tools,'Clear',()=>{if(reset())setup()});
    }
    function dictate(field,name){
      field.dataset.dictation=name;
      const area=node(body,'div');area.dataset.micFor=name;
    }
    function record(ok){
      const data=read(attemptsKey,{});
      const uid=Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
      data[uid]=[id,s.topic,ok,s.confidence,Date.now()];
      if(!write(attemptsKey,Object.fromEntries(Object.entries(data).sort(([,a],[,b])=>b[4]-a[4]).slice(0,200))))return false;
      window.loreProgressChanged?.(attemptsKey);return true;
    }
    function exportNotes(){
      const text=['# '+s.topic,s.level,s.deadline?'Exam date '+s.deadline:'',...s.route.map((x,i)=>(i+1)+'. '+x),
        ...s.entries.flatMap(e=>['## '+e.label,e.question,e.response,e.explanation,e.quote?'Excerpt · '+e.quote:'',e.verdict]),
        'Next question',s.question,s.draft].filter(Boolean).join('\n\n');
      const url=URL.createObjectURL(new Blob([text],{type:'text/plain;charset=utf-8'}));
      const link=node(body,'a');link.download='lore-study.txt';link.href=url;link.click();link.remove();setTimeout(()=>URL.revokeObjectURL(url),5000);
    }
    const labels={start:'First step',next:'Next step',hint:'Hint',explain:'Another example',reveal:'Worked solution',check:'Feedback',clarify:'Clarification'};
    function answer(parent,e){
      const card=node(parent,'article','','studio-reply');
      node(card,'small',e.label+(e.verdict?' · '+({correct:'Correct',partial:'Partly right',retry:'Try again',uncertain:'Needs more information'})[e.verdict]:''),'studio-kicker');
      node(card,'p',e.explanation);
      if(e.quote)node(card,'blockquote',e.quote);
      if(e.explanation.length<=500){
        const voice=node(card,'div','', 'voice-tools');
        voice.dataset.text=e.explanation;voice.dataset.course=title;
      }
    }
    function render(){
      if(!s.question){setup();return}
      clear('Practice with Pip');
      const current=s.entries.filter(e=>e.step===s.step);
      const latest=current.at(-1),checked=current.findLast(e=>e.verdict),revealed=current.some(e=>e.action==='reveal');
      const done=checked?.verdict==='correct'||revealed;
      const checkedAll=s.entries.filter(e=>e.first);
      const header=node(body,'details');
      node(header,'summary',s.topic+' · '+checkedAll.filter(e=>e.verdict==='correct').length+' of '+checkedAll.length+' first tries correct');
      if(s.deadline){
        const days=Math.ceil((Date.parse(s.deadline+'T23:59:59')-Date.now())/86400000);
        node(header,'small',days>0?days+' days to your exam':'Exam date · '+s.deadline);
      }
      for(const line of s.route)node(header,'p',line);
      if(s.source)node(header,'blockquote',s.source);
      saveOption(header);
      const controls=node(header,'div','','studio-row');
      button(controls,'Save as text',exportNotes);button(controls,'Practice history',progress);
      button(controls,'New session',()=>{if(reset())setup()});
      if(s.step===1&&!s.approved){
        node(body,'h2','Here’s the plan');
        const plan=node(body,'ol','','studio-plan');
        for(const skill of s.route)node(plan,'li',skill);
        button(body,'Start practice',()=>{s.approved=true;s.started=Date.now();persist();render()},'studio-primary');
        button(body,'Edit topic',()=>{s.entries=[];s.step=0;s.question='';setup()});
        return;
      }
      const elapsed=()=>{
        const t=Math.max(0,Math.floor((Date.now()-s.started)/1000));
        clock.textContent=String(Math.floor(t/60)).padStart(2,'0')+':'+String(t%60).padStart(2,'0');
      };
      if(s.mode==='Exam prep'&&s.started){elapsed();timer=setInterval(elapsed,1000)}
      if(s.entries.length>1){
        const history=node(body,'details');node(history,'summary','Earlier steps and feedback');
        for(const e of s.entries.slice(0,-1)){
          if(e.question)node(history,'strong',e.question);
          if(e.response)node(history,'p','You · '+e.response);
          answer(history,e);
        }
      }
      if(latest&&['next','start'].includes(latest.action))answer(body,latest);
      node(body,'h2',s.question);
      if(latest&&!['next','start'].includes(latest.action))answer(body,latest);
      if(!done){
        const draft=input(body,'Your answer or working',s.draft,4,5000);
        draft.oninput=()=>{s.draft=draft.value;persist()};
        dictate(draft,'answer');
        const range=node(body,'label','','studio-range');
        const show=node(range,'span');
        const c=node(range,'input');c.type='range';c.min=0;c.max=100;c.step=10;c.value=s.confidence;
        c.oninput=()=>{s.confidence=Number(c.value);show.textContent='Confidence · '+c.value+'%'};c.oninput();
        const tools=node(body,'div','','studio-row');
        button(tools,'Check answer',()=>{if(!s.draft.trim()){note.textContent='Try a first step before checking.';draft.focus();return}run('check')},'studio-primary');
        button(tools,'Hint',()=>run('hint'));
        button(tools,'Explain differently',()=>run('explain'));
        const help=node(body,'details');
        node(help,'summary','Ask Pip about this question');
        const q=input(help,'What is unclear?',s.ask,2,1000);
        q.oninput=()=>{s.ask=q.value};
        button(help,'Ask Pip',()=>{if(s.ask.trim())run('clarify');else q.focus()});
        if(checked){
          const reveal=button(body,'Show solution',()=>{
            reveal.hidden=true;
            node(body,'p','See the complete solution? You can practise a similar question afterwards.');
            button(body,'Yes, explain it',()=>run('reveal'));
            button(body,'Keep trying',render);
          });
        }
      }else{
        if(s.draft)node(body,'p','Your working · '+s.draft);
        button(body,revealed?'Try a similar question':'Continue',()=>run('next'),'studio-primary');
        button(body,'Finish',finish);
      }
    }
    function finish(){
      clear('Practice summary');
      const first=s.entries.filter(e=>e.first);
      node(body,'h2',s.topic);
      node(body,'p',first.filter(e=>e.verdict==='correct').length+' of '+first.length+' correct on the first attempt.');
      for(const e of first.filter(e=>e.verdict!=='correct'||e.confidence<60)){
        const review=node(body,'details');node(review,'summary','Review · '+e.question);answer(review,e);
      }
      button(body,'Save as text',exportNotes);
      button(body,'Review another topic',progress);
      button(body,'Done',()=>modal.close(),'studio-primary');
    }
    async function run(action){
      if(req)return;
      const op=req=new AbortController();
      const response=action==='clarify'?s.ask:action==='check'?s.draft:'';
      const recap=[s.route.join(' → '),...s.entries.slice(-4).map(e=>
        [e.question,e.verdict,e.confidence+'% confident',e.explanation.slice(0,350)].join(' '))].join('\n').slice(-2600);
      const data={action,topic:s.topic,source:s.source,question:s.question||(action==='check'?s.topic:''),response,recap,
        level:[s.level,s.mode,s.deadline].join(' ')};
      if(s.mode==='Check my work'&&!s.started)s.started=Date.now();
      persist();body.inert=true;
      note.textContent='Pip is thinking… ';
      button(note,'Stop',()=>{stop();body.inert=false;note.textContent='Stopped. Your work is still here.'});
      const limit=setTimeout(()=>op.abort(),300000);
      try{
        const r=await fetch(window.loreEndpoint('/api/ai/study'),{method:'POST',headers:{'Content-Type':'application/json'},
          signal:op.signal,body:JSON.stringify(data)});
        const result=await r.json().catch(()=>({}));
        if(req!==op||!modal.open)return;
        if(!r.ok||!result.explanation)throw Error(result.error||'Study unavailable. Check your Lore server version and teacher settings.');
        if(action==='check'&&!s.question)s.question=s.topic;
        if(action==='start'||action==='next'){
          if(action==='start')s.route=result.route;
          s.step++;s.question=result.question;s.draft='';s.confidence=50;s.ask='';
        }
        if(action==='clarify')s.ask='';
        const first=action==='check'&&result.verdict!=='uncertain'&&!s.entries.some(e=>e.step===s.step&&e.first);
        const saved=!first||record(result.verdict==='correct');
        s.entries.push({step:s.step,action,question:s.question,response,label:labels[action],first,confidence:s.confidence,
          explanation:result.explanation,verdict:result.verdict,quote:result.quote});
        s.entries=s.entries.slice(-60);
        render();persist();
        if(!saved)note.textContent='Progress could not be saved. Check device storage.';
      }catch(e){
        if(req===op){
          if(!s.entries.length&&action==='check')s.question='';
          note.textContent=op.signal.aborted?'Pip timed out. Your writing has been kept.':e.message;
        }
      }finally{clearTimeout(limit);if(req===op){req=null;body.inert=false}}
    }
    const query=document.querySelector('.study-ask-input')?.value.trim();
    if(!s.question&&!s.topic)s.topic=query?.slice(0,350)||'';
    render();
  }
  document.addEventListener('click',e=>{
    const trigger=e.target.closest('[data-study-start]');if(trigger)open(trigger);
  });
  // Keep the familiar Study prompt. Established flashcard, quiz and checkpoint
  // requests continue through the existing router.
  document.addEventListener('submit',e=>{
    if(!e.target.matches('.study-ask'))return;
    const q=e.target.querySelector('input').value.trim();
    const launch=document.querySelector('[data-study-start]');
    if(!launch||!q||/\b(flashcards?|cards?|reviews?|checkpoints?|unit|maps?|audio|recap|sheet|printable|quizzes|quiz|questions?|missed|mistakes?|wrong)\b/i.test(q))return;
    e.preventDefault();e.stopPropagation();open(launch,q);
  },true);
})();

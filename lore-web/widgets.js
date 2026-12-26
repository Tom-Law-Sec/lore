// Android home screen widgets. The app owns the data: this sends a small summary
// to native code, and brings widget taps and ratings back into the app.
(()=>{
  const bridge=window.LoreWidgets;
  if(!bridge)return;
  const read=(key,fallback)=>{try{return JSON.parse(localStorage.getItem(key))??fallback;}catch{return fallback;}};
  const text=(value,max=160)=>String(value??'').slice(0,max);
  // The built-in Japanese course names its cards without the course id.
  const owns=(c,k)=>k.card_id.startsWith('lesson-'+c.id+'-')||k.card_id.startsWith('starter-'+c.id+'-')||
    (c.id==='jp-basics'&&!/^(lesson|starter)-/.test(k.card_id));
  function course(c,done,deck) {
    const lessons=c.units.flatMap(u=>u.lessons.map(l=>({id:l.id,title:l.title,unit:u.title,exercises:l.exercises||[]})));
    const next=lessons.find(l=>!done.has(l.id));
    // Questions only come from lessons already reached, so nothing is spoiled.
    const seen=lessons.filter(l=>done.has(l.id)||l===next);
    const questions=seen.flatMap(l=>l.exercises).map(e=>e.MultipleChoice||(e.type==='multiple-choice'?e:null)).filter(Boolean)
      .filter(q=>q.options.length<=4).slice(-20)
      .map(q=>({q:text(q.prompt.text,200),options:q.options.map(o=>text(o.text,60)),correct:q.correct,why:text(q.explanation,240)}));
    return {id:c.id,title:text(c.title,80),done:lessons.filter(l=>done.has(l.id)).length,total:lessons.length,
      next:next?{id:next.id,title:text(next.title,80),unit:text(next.unit,60)}:null,
      upcoming:lessons.filter(l=>!done.has(l.id)).slice(1,4).map(l=>text(l.title,60)),questions,
      cards:deck.filter(k=>owns(c,k))
        .sort((a,b)=>a.due_ts-b.due_ts).slice(0,60)
        .map(k=>({id:k.card_id,front:text(k.front,80),reading:text(k.pronunciation,80),back:text(k.back,160),due:k.due_ts}))};
  }
  function snapshot() {
    const catalog=read('lore.courses.v1',{courses:[]});
    const game=read('lore.game_state.v1',{});
    const deck=read('lore.srs_deck.v1',[]);
    const done=new Set(game.completed_lessons||[]);
    return {type:'snapshot',theme:localStorage.getItem('lore.theme.v1')||'',active:catalog.active_course_id||'',
      courses:(catalog.courses||[]).slice(0,12).map(c=>course(c,done,deck)),
      streak:game.streak||0,freezes:game.streak_freezes||0,last:game.last_practice_day||'',
      day:game.active_day||'',xp:game.daily_xp||0,goal:game.daily_goal_xp||30,lessons:game.daily_lessons||0,
      days:(game.practice_days||[]).slice(-200)};
  }
  let timer,sent,ready=false,locked=false,waiting=[];
  function push() {
    clearTimeout(timer);
    if(!ready)return;
    const message=JSON.stringify(snapshot());
    if(message!==sent){sent=message;bridge.postMessage(message);}
  }
  const set=Storage.prototype.setItem;
  Storage.prototype.setItem=function(key,value){
    set.call(this,key,value);
    if(ready&&this===localStorage&&String(key).startsWith('lore.')){clearTimeout(timer);timer=setTimeout(push,800);}
  };
  document.addEventListener('visibilitychange',push);
  const deliver=data=>window.dispatchEvent(new CustomEvent('lore-widget',{detail:JSON.stringify(data)}));
  bridge.onmessage=event=>{
    if(locked)return;
    const data=JSON.parse(event.data);
    if(data.type!=='open')return;
    if(ready)deliver(data);else waiting.push(data);
  };
  // App storage can survive logout. A visibility change or a pending write must
  // never republish it to the launcher from behind the pairing screen.
  window.loreWidgetsLock=()=>{
    clearTimeout(timer);
    ready=false;locked=true;sent=undefined;waiting=[];
    bridge.postMessage('{"type":"lock"}');
  };
  window.loreWidgetsReady=()=>{
    locked=false;ready=true;
    bridge.postMessage('{"type":"ready"}');
    waiting.splice(0).forEach(deliver);
    push();
  };
  window.loreWidgetsApplied=ids=>{if(ready)bridge.postMessage(JSON.stringify({type:'applied',ids:JSON.parse(ids)}));};
  window.loreWidgetsAdd=kind=>{if(ready)bridge.postMessage(JSON.stringify({type:'pin',kind}));};

  // Settings card on the Me page.
  const kinds=[['continue','Continue learning'],['daily','Daily goal'],['streak','Streak'],['cards','Flashcards'],
    ['courses','Courses'],['question','Question of the day'],['heatmap','Learning heatmap'],['quick','Quick learn']];
  function section() {
    const page=location.pathname.endsWith('/me')&&document.querySelector('main');
    if(!page||page.querySelector('.widget-settings'))return;
    const box=document.createElement('section');
    box.className='widget-settings';
    box.innerHTML='<h2>Home screen widgets</h2><p>Add one here, or long-press your home screen, choose Widgets, then Lore. Long-press a widget to change its course, theme or see-through level.</p>';
    for(const [kind,name] of kinds) {
      const b=document.createElement('button');
      b.type='button';b.textContent='Add '+name;
      b.onclick=()=>window.loreWidgetsAdd(kind);
      box.append(b);
    }
    page.append(box);
  }
  addEventListener('DOMContentLoaded',()=>new MutationObserver(section).observe(document.body,{childList:true,subtree:true}));
})();

// Offline first. The last acknowledged snapshot distinguishes local edits from
// old copies of the profile. No device clocks are needed for lesson completion.
(() => {
  const keys={game:'lore.game_state.v1',deck:'lore.srs_deck.v1',watched:'lore.watched_videos.v1',
    checkpoints:'lore.checkpoints.v1', clips:'lore.clip_positions.v1',study:'lore.study.attempts.v1'};
  const courses='lore.courses.v1';
  const get=(k,fallback)=>JSON.parse(localStorage.getItem(k)??'null')??fallback;
  const put=(k,v)=>localStorage.setItem(k,JSON.stringify(v));
  const canonical=x=>JSON.stringify(x,(_,v)=>v && typeof v==='object'&&!Array.isArray(v)
    ?Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])):v);
  const same=(a,b)=>canonical(a)===canonical(b);
  const union=(a,b)=>[...new Set([...a,...b])].sort();
  const byId=list=>new Map(list.map(c=>[c.card_id,c]));
  function positions(){
    const clips=get(keys.clips,{});
    // Import existing v27 bookmarks once, without overriding newer positions.
    if(!localStorage.getItem(keys.clips)){
      for(let i=0;i<localStorage.length;i++){
        const key=localStorage.key(i);
        if(/^lore\.watch\.[\w-]{11}\.\d+$/.test(key)){
          const t=Number(localStorage.getItem(key));
          if(Number.isInteger(t)&&t>=0&&t<4294967296)clips[key]=[t,0];
        }
      }
      put(keys.clips,clips);
    }
    return clips;
  }
  function snapshot(){
    return {game:get(keys.game,null),deck:get(keys.deck,[]),watched:get(keys.watched,[]),
      checkpoints:get(keys.checkpoints,{}),clips:positions(),study:get(keys.study,{}),active:get(courses,{}).active_course_id||''};
  }
  function merge(base,local,remote){
    const l=local.game,r=remote.game,b=base?.game;
    const g={...r};
    for(const field of ['exercise_reviews','saved_sections']){
      const entries=new Map(Object.entries(r[field]||{}));
      for(const [key,value] of Object.entries(l[field]||{})){
        if(!entries.has(key)||value[0]>entries.get(key)[0])entries.set(key,value);
      }
      g[field]=Object.fromEntries(entries);
    }
    for(const k of ['completed_lessons','claimed_chests','practice_days'])g[k]=union(l[k],r[k]);
    // First imports may overlap. Only sum deltas once a common base exists.
    const add=(x,y,z)=>z==null?Math.max(x,y):Math.max(0,y+x-z);
    g.xp=add(l.xp,r.xp,b?.xp);
    g.gems=add(l.gems,r.gems,b?.gems);
    const mine=(l.last_practice_day||'')>(r.last_practice_day||'') ||
       (l.last_practice_day===r.last_practice_day && l.streak>r.streak);
    const [kept,other]=mine?[l,r]:[r,l];
    for(const k of ['streak','last_practice_day','last_save_used_day'])g[k]=kept[k];
    // Each chest holds one save. Add those only the other device has opened.
    g.streak_freezes=Math.min(5,kept.streak_freezes+
      other.claimed_chests.filter(c=>!kept.claimed_chests.includes(c)).length);
    for(const k of ['energy','energy_enabled','daily_goal_xp']){
      if(b?l[k]!==b[k]:!r.active_day)g[k]=l[k];
    }
    if(l.active_day> (r.active_day||'')){
      for(const k of ['active_day','daily_lessons','daily_xp','daily_quests'])g[k]=l[k];
    }else if(l.active_day===r.active_day){
      const day=b?.active_day===l.active_day?b:null;
      for(const k of ['daily_lessons','daily_xp'])g[k]=add(l[k],r[k],day?.[k]);
      g.daily_quests=r.daily_quests.map(q=>{
        const mine=l.daily_quests.find(v=>v.id===q.id);
        const old=day?.daily_quests.find(v=>v.id===q.id);
        if(!mine)return q;
        if(q.claimed&&mine.claimed&&old&&!old.claimed)g.gems=Math.max(0,g.gems-q.reward_gems);
        return {...q,claimed:q.claimed||mine.claimed,progress:Math.min(q.target,
          Math.max(q.progress,mine.progress,q.id==='q-xp'?g.daily_xp:0))};
      });
    }
    g.check_ins=[...new Map([...r.check_ins,...l.check_ins].map(v=>[canonical(v),v])).values()];
    const watched=new Set(remote.watched);
    for(const id of base?.watched||[])if(!local.watched.includes(id))watched.delete(id);
    for(const id of local.watched)if(!base?.watched.includes(id))watched.add(id);
    const deck=byId(remote.deck);
    // Deleting a course removes its cards here. Keep one that changed elsewhere since.
    const held=byId(local.deck);
    for(const card of base?.deck||[]){
      if(!held.has(card.card_id)&&same(deck.get(card.card_id),card))deck.delete(card.card_id);
    }
    for(const card of local.deck){
      const other=deck.get(card.card_id);
      if(!other || (card.last_review_ts||0)>(other.last_review_ts||0) ||
          (card.last_review_ts===other.last_review_ts && card.reps>other.reps))deck.set(card.card_id,card);
    }
    const checkpoints={...remote.checkpoints};
    for(const [id,value] of Object.entries(local.checkpoints)){
      if(!Object.hasOwn(checkpoints,id)||value[0]>checkpoints[id][0])checkpoints[id]=value;
    }
    for(const id of g.completed_lessons)delete checkpoints[id];
    const clips={...remote.clips};
    for(const [key,value] of Object.entries(local.clips)){
      if(!Object.hasOwn(clips,key)||value[1]>clips[key][1])clips[key]=value;
    }
    const catalog=get(courses,{}).courses||[];
    const has=id=>catalog.some(c=>c.id===id);
    const changed=base && has(base.active) && local.active!==base.active;
    const active=(changed && local.active) || remote.active || local.active;
    // Independent attempt IDs let two devices practise while offline.
    const study=Object.fromEntries(Object.entries({...remote.study,...local.study})
      .sort(([a,x],[b,y])=>y[4]-x[4]||a.localeCompare(b)).slice(0,200));
    return {game:g,deck:[...deck.values()],watched:[...watched].sort(),checkpoints,clips,active,
      ...(Object.keys(study).length?{study}:{})};
  }
  let clipSync;
  window.loreClipPosition=(key,position)=>{
    try{
      const positions=get(keys.clips,{});
      positions[key]=[position,Date.now()];
      put(keys.clips,positions);
      // Saved here every second. One upload per 15 seconds is enough while it plays.
      clipSync??=setTimeout(()=>{clipSync=null;window.loreProgressChanged?.(keys.clips);},15000);
    }catch{}
  };
  window.loreConnectProgress=(url,apply)=>{
    const endpoint=new URL(url,location.href).href;
    const cache='lore.sync.v1.'+endpoint;
    const originalServer=localStorage.getItem('lore.server_url.v1')||'';
    let message='Checking saved progress…',timer,busy=false,again=false;
    function status(text){
      message=text;
      const el=document.querySelector('[data-testid="sync-status"]');
      if(el&&el.textContent!==message)el.textContent=message;
    }
    function schedule(ms=200){
      clearTimeout(timer);
      timer=setTimeout(run,ms);
    }
    async function request(options){
      const abort=new AbortController();
      const timeout=setTimeout(()=>abort.abort(),12000);
      try{
        const res=await fetch(endpoint,{cache:'no-store',signal:abort.signal,...options});
        if(res.status===409)return null;
        if(!res.ok)throw Error('Sync unavailable');
        return options?true:await res.json();
      }finally{clearTimeout(timeout);}
    }
    function accept(saved,local){
      // A learner can answer another question while the request is in flight.
      const now=snapshot();
      const current=same(now,local)?saved:merge(local,now,saved);
      for(const [field,key] of Object.entries(keys)){
        const value=current[field]??(field==='study'?{}:undefined);
        if(value!==undefined&&!same(now[field],value))put(key,value);
      }
      for(const [k,[position]] of Object.entries(current.clips)){
        if(/^lore\.watch\.[\w-]{11}\.\d+$/.test(k))localStorage.setItem(k,String(position));
      }
      if(localStorage.getItem(cache)!==JSON.stringify({base:saved}))put(cache,{base:saved});
      apply(JSON.stringify(current));
      if(!same(now,local))again=true;
    }
    async function send(pending){
      const ok=await request({method:'PUT',headers:{'Content-Type':'application/json'},body:JSON.stringify(pending.change)});
      if(ok)accept(pending.change.data,pending.local);
      else {put(cache,{base:get(cache,{}).base});again=true;}
    }
    async function sync(){
      const {pending,base}=get(cache,{});
      if(pending){await send(pending);again=true;return;}
      const remote=await request();
      const local=snapshot();
      if(!local.game||!remote?.data?.game)throw Error('No profile');
      // Keep the selected course when the catalog is still downloading.

      const data=merge(base,local,remote.data);
      if(same(data,remote.data)){accept(data,local);return;}
      const mutation=Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
      const next={change:{revision:remote.revision,mutation,data},local};
      put(cache,{base,pending:next});
      await send(next);
    }
    async function run(){
      const configured=localStorage.getItem('lore.server_url.v1')||'';
      if(configured!==originalServer && configured+'/api/progress'!==endpoint){
        status('Server changed · Reopen Lore to reconnect progress');
        return;
      }
      if(busy){again=true;return;}
      busy=true;
      again=false;
      try{
        if(navigator.locks)await navigator.locks.request(cache,sync);
        else await sync();
        if(!again)status('Progress synced · '+new Date().toLocaleTimeString());
      }catch{status('Progress saved on this device · Will retry automatically');}
      finally{busy=false;if(again)schedule(120);}
    }
    window.loreProgressChanged=key=>{
      if(key===courses||Object.values(keys).includes(key))schedule();
    };
    addEventListener('online',()=>schedule(0));
    addEventListener('focus',()=>schedule(0));
    document.addEventListener('visibilitychange',()=>schedule(0));
    addEventListener('storage',e=>{if(e.key===cache)apply(JSON.stringify(snapshot()));});
    setInterval(()=>{if(!document.hidden&&!busy)schedule(0);},60000);
    new MutationObserver(()=>status(message)).observe(document.body,{childList:true,subtree:true});
    schedule(0);
  };
})();

// Server courses are authoritative. Refresh the browser mirror only after a successful mutation.
(() => {
  function node(parent, tag, text='', cls='') {
    const el=document.createElement(tag);
    el.textContent=text;
    if(cls) el.className=cls;
    parent.append(el);
    return el;
  }
  function button(parent,text,fn,cls) {
    const el=node(parent,'button',text,cls);
    el.type='button';
    el.onclick=fn;
    return el;
  }
  function clearProgress(course) {
      const lessonIds=new Set(course.units.flatMap(u=>u.lessons.map(l=>l.id)));
      const game=JSON.parse(localStorage.getItem('lore.game_state.v1') || 'null');
      if(Array.isArray(game?.completed_lessons)) {
        game.completed_lessons=game.completed_lessons.filter(id=>!lessonIds.has(id));
        if(Array.isArray(game.claimed_chests)) game.claimed_chests=game.claimed_chests.filter(id=>!id.startsWith('chest-'+course.id+'-'));
        localStorage.setItem('lore.game_state.v1',JSON.stringify(game));
      }
      const deck=JSON.parse(localStorage.getItem('lore.srs_deck.v1') || '[]');
      localStorage.setItem('lore.srs_deck.v1',JSON.stringify(deck.filter(c=>
        !c.card_id.startsWith('lesson-'+course.id+'-') && !c.card_id.startsWith('starter-'+course.id+'-') && !lessonIds.has(c.source_id?.replace(/^lesson:/,'')))));
      const videoIds=new Set(course.units.flatMap(u=>u.lessons.flatMap(l=>
        (l.teach_cards||[]).map(c=>c.video?.id).filter(Boolean))));
      const watched=JSON.parse(localStorage.getItem('lore.watched_videos.v1')||'[]');
      localStorage.setItem('lore.watched_videos.v1',JSON.stringify(watched.filter(id=>!videoIds.has(id))));
  }
  // Optional, deployment-scoped reset for an explicitly requested course restart.
  // Run before WASM restores the catalog. Each browser consumes the revision once.
  try {
    const reset=document.querySelector('meta[name="lore-restart-course"]');
    if(reset?.content && reset.dataset.revision) {
      const key='lore.restart.'+reset.content+'.'+reset.dataset.revision;
      if(!localStorage.getItem(key)) {
        const catalog=JSON.parse(localStorage.getItem('lore.courses.v1')||'{}');
        const course=catalog.courses?.find(c=>c.id===reset.content);
        if(course) {
          clearProgress(course);
          catalog.active_course_id=course.id;
          localStorage.setItem('lore.courses.v1',JSON.stringify(catalog));
        }
        localStorage.setItem(key,'1');
        if(course && location.pathname.startsWith('/lesson/') &&
          course.units.some(u=>u.lessons.some(l=>location.pathname==='/lesson/'+l.id))) location.replace('/');
      }
    }
  } catch { /* Missing or corrupt local data must not prevent startup. */ }
  function reflect(course, removed) {
    const key='lore.courses.v1';
    const cat=JSON.parse(localStorage.getItem(key) || '{"courses":[]}');
    if(removed) {
      cat.courses=cat.courses.filter(c=>c.id!==course.id);
      if(cat.active_course_id===course.id) cat.active_course_id=cat.courses[0]?.id || '';
      clearProgress(course);
    } else {
      cat.courses=cat.courses.map(c=>c.id===course.id?course:c);
    }
    localStorage.setItem(key,JSON.stringify(cat));
  }
  async function manage(endpoint) {
    const dialog=node(document.body,'dialog','','course-manager');
    dialog.setAttribute('aria-label','Manage courses');
    dialog.onclose=()=>dialog.remove();
    const head=node(dialog,'header');
    node(head,'h2','Manage courses');
    button(head,'Close',()=>dialog.close());
    const add=node(dialog,'a','+ Add course');
    add.href='/new-course';
    const list=node(dialog,'div');
    const status=node(dialog,'p','Loading courses…');
    status.setAttribute('role','status');
    dialog.showModal();
    let pending=false;
    dialog.oncancel=e=>{if(pending)e.preventDefault();};
    function draw(courses) {
      list.replaceChildren();
      status.textContent=courses.length?'':'No courses yet. Add one to get started.';
      for(const course of courses) {
        const card=node(list,'section');
        node(card,'h3',course.title);
        const building=course.units.some(u=>['queued','building'].includes(u.status));
        node(card,'p',course.level+' · '+course.units.length+' units'+(building?' · Building':''));
        const actions=node(card,'div','','course-actions');
        const panel=node(card,'div');
        const reset=()=>{panel.replaceChildren();actions.hidden=false;status.textContent='';};
        async function save(payload) {
          if(pending)return;
          pending=true;
          status.textContent='Saving…';
          dialog.querySelectorAll('button').forEach(b=>b.disabled=true);
          try {
            const res=await fetch(endpoint+'/'+encodeURIComponent(course.id),payload?
              {method:'PUT',headers:{'Content-Type':'application/json'},body:JSON.stringify(payload)}:{method:'DELETE'});
            if(!res.ok) throw Error(res.status===409?'Course changed or still building. Reopen to refresh.':'Could not save. Refresh and try again.');
            const updated=payload?await res.json():course;
            try { reflect(updated,!payload); } catch { /* Startup also syncs server changes. */ }
            location.assign('/');
          } catch(error) {
            pending=false;
            dialog.querySelectorAll('button').forEach(b=>b.disabled=false);
            status.textContent=error.message;
            status.scrollIntoView({block:'nearest'});
          }
        }
        button(actions,'Edit',()=>{
          actions.hidden=true;
          const form=node(panel,'form');
          function input(label,value) {
            const field=node(node(form,'label',label),'input');
            field.required=true;
            field.maxLength=180;
            field.value=value;
            field.pattern='.*\\S.*';
            return field;
          }
          const title=input('Course name',course.title);
          const units=course.units.map((u,i)=>input('Unit '+(i+1),u.title));
          node(form,'p','Renaming keeps the lessons and your progress.');
          node(form,'button','Save changes','save');
          button(form,'Cancel',reset);
          form.onsubmit=e=>{
            e.preventDefault();
            save({title:title.value,previous_title:course.title,units:units.map(u=>u.value),
              previous_units:course.units.map(u=>u.title)});
          };
          title.focus();
        }).disabled=building;
        button(actions,'Delete',()=>{
          actions.hidden=true;
          node(panel,'p','Delete “'+course.title+'” and all its lessons from this server? This cannot be undone.');
          button(panel,'Cancel',reset).focus();
          button(panel,'Delete course',()=>save(null),'danger');
        },'danger');
      }
    }
    try {
      const result=await fetch(endpoint,{cache:'no-store'});
      if(!result.ok)throw Error();
      draw(await result.json());
    } catch {status.textContent='Could not load courses. Check your connection and reopen this dialog.';}
  }
  document.addEventListener('click',e=>{
    const trigger=e.target.closest('[data-testid="manage-courses"]');
    if(trigger)manage(trigger.dataset.endpoint);
  },true);
})();

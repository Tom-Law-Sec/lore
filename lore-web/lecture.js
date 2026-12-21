// Progressive enhancement: the complete lecture remains readable without JavaScript extras.
(() => {
  let demos;
  const seen=new WeakSet();
  function add(parent,tag,cls,text){
    const el=document.createElement(tag);
    if(cls)el.className=cls;
    if(text!==undefined)el.textContent=text;
    parent.append(el);
    return el;
  }
  function button(parent,text,action){
    const b=add(parent,'button','lab-button',text);
    b.type='button';
    b.onclick=action;
    return b;
  }
  function editor(box,endpoint,filename,getCode){
    const area=add(box,'details','edit-program');
    add(area,'summary','','Edit and run your own version');
    const input=add(area,'textarea','lab-input');
    input.setAttribute('aria-label','Practice code');
    input.spellcheck=false;
    input.autocapitalize='off';
    input.autocomplete='off';
    input.rows=Math.min(16,getCode().split('\n').length+2);
    let loaded=getCode();
    input.value=loaded;
    const actions=add(area,'div','lab-actions');
    const result=add(area,'pre','lab-result');
    result.setAttribute('role','status');
    result.setAttribute('aria-live','polite');
    const run=button(actions,'▶ Run code',async()=>{
      const answer=input.value;
      if(!answer.trim()||run.disabled)return;
      run.disabled=true;
      input.readOnly=true;
      reset.disabled=true;
      result.textContent='Running in the practice sandbox…';
      const controller=new AbortController();
      const timeout=setTimeout(()=>controller.abort(),35000);
      try {
        const response=await fetch(endpoint,{method:'POST',signal:controller.signal,
          headers:{'Content-Type':'application/json'},
          body:JSON.stringify({answer,run_only:true,task:{title:'Lesson experiment',filename,starter_code:getCode(),
            instructions:'Run this practice example.',expected_stdout:null,required_tokens:[],success_hint:''}})});
        if(!response.ok)throw Error('Run unavailable');
        const {feedback}=await response.json();
        result.textContent=feedback||'No output';
      }catch{result.textContent='Could not run the program. Check your connection and try again.';}
      finally{clearTimeout(timeout);input.readOnly=false;run.disabled=false;reset.disabled=false;}
    });
    const reset=button(actions,'Load displayed code',()=>{loaded=getCode();input.value=loaded;result.textContent='';});
    add(area,'small','','Practice only. Your changes here do not affect your quiz or practical.');
    return ()=>{
      if(run.disabled||input.value!==loaded)return;
      input.value=loaded=getCode();
      result.textContent='';
    };
  }
  function comparison(lecture,source,example,row,output){
    const [before,after,change,first,middle,last,why,newOutput]=row;
    if(!source.includes(before))return;
    const lab=add(example,'section','comparison');
    lab.dataset.testid='lecture-comparison';
    add(lab,'div','lab-kicker','TRY A CHANGE');
    add(lab,'h3','','What changes when you try this?');
    const controls=add(lab,'div','lab-actions');
    const original=button(controls,'Original',()=>show(false));
    const variation=button(controls,change,()=>show(true));
    const board=add(lab,'div','flow-board');
    board.setAttribute('aria-live','polite');
    const points=[first,middle,last].map((s,i)=>{
      const [label,pair]=s.split(':');
      const [a,b=a]=pair.split('→');
      const node=add(board,'div','flow-point');
      add(node,'span','',label);
      const value=add(node,'strong');
      if(i<2)add(board,'span','flow-arrow','→').setAttribute('aria-hidden','true');
      return {node,value,a,b};
    });
    const screen=add(lab,'div','lab-screen');
    add(screen,'span','','Output');
    const value=add(screen,'pre');
    value.setAttribute('aria-live','polite');
    const snippet=example.querySelector('pre');
    const exampleLabel=example.querySelector('.onboard-label');
    let refresh;
    function show(changed){
      original.setAttribute('aria-pressed',String(!changed));
      variation.setAttribute('aria-pressed',String(changed));
      snippet.textContent=changed?source.replace(before,()=>after):source;
      exampleLabel.textContent=changed?'RUST CODE · CHANGED':'RUST CODE';
      refresh?.();
      points.forEach(({node,value,a,b})=>{
        value.textContent=changed?b:a;
        node.classList.toggle('is-changed',changed&&a!==b);
      });
      value.textContent=(changed?newOutput:output)||'(No text printed)';
    }
    show(false);
    add(lab,'p','lab-explain',why);
    refresh=editor(lab,lecture.dataset.run,'main.rs',()=>snippet.textContent);
  }
  async function mount(lecture){
    if(seen.has(lecture))return;
    const sections=[...lecture.querySelectorAll('.teach-stage')];
    if(!sections.length)return;
    seen.add(lecture);
    const main=lecture.closest('.lesson-main');
    if(main)main.scrollTop=0;
    const heading=lecture.querySelector('h1')?.textContent.trim();
    const demo=sections.find(el=>el.querySelector('.teach-example-pre')?.textContent.includes('fn main('));
    const example=demo?.querySelector('.teach-example-card');
    const output=sections.find(el=>el.querySelector('.onboard-label')?.textContent==='OUTPUT')?.querySelector('.teach-example-pre');
    if(sections.length>1){
      const nav=add(lecture,'nav','lecture-map');
      nav.setAttribute('aria-label','Jump to a lesson section');
      sections.forEach((s,i)=>{
        const title=s.querySelector('.lesson-heading');
        const label=title.textContent.trim();
        const b=button(nav,String(i+1),()=>{
          title.tabIndex=-1;
          title.focus({preventScroll:true});
          s.scrollIntoView({block:'start',behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'});
        });
        b.title=label;
        b.setAttribute('aria-label','Section '+(i+1)+' · '+label);
      });
      add(nav,'span','','Jump to a section');
      sections[0].querySelector('.lecture-goal').after(nav);
    }
    if(!example){
      const filename=lecture.dataset.file||'';
      const language=filename.split('.').pop();
      const programs={
        py:/^\s*(?:from |import |def |print\(|\w+\s*=)/m,
        js:/^\s*(?:const |let |function |console\.log\()/m,
        c:/\bmain\s*\(/,cpp:/\bmain\s*\(/,cc:/\bmain\s*\(/,cxx:/\bmain\s*\(/
      };
      for(const sample of lecture.querySelectorAll('.teach-example-card')){
        const pre=sample.querySelector('pre');
        if(!pre)continue;
        if(Object.hasOwn(programs,language)&&programs[language].test(pre.textContent)){
          editor(sample,lecture.dataset.run,filename,()=>pre.textContent);
          return;
        }
      }
      const sample=lecture.querySelector('.teach-example-card');
      if(!sample)return;
      const pre=sample.querySelector('pre');
      const practice=add(sample,'details','edit-program');
      add(practice,'summary','','Try it from memory');
      add(practice,'p','lab-explain','Write the example in your own words, or practise the phrase. Then compare it with the original.');
      const recall=add(practice,'textarea','lab-input');
      recall.setAttribute('aria-label','Recall the example');
      recall.rows=3;
      const reveal=button(practice,'Compare with the example',()=>{
        pre.hidden=!pre.hidden;
        reveal.textContent=pre.hidden?'Compare with the example':'Cover the example again';
      });
      practice.ontoggle=()=>{
        pre.hidden=practice.open;
        reveal.textContent='Compare with the example';
        if(practice.open)recall.focus({preventScroll:true});
      };
      return;
    }
    const src=example.querySelector('pre').textContent;
    if(output){
      demos??=fetch('/rust-demos.json').then(r=>r.ok?r.json():{}).catch(()=>({}));
      const rows=await demos;
      if(!lecture.isConnected)return;
      if(Object.hasOwn(rows,heading)&&src.includes(rows[heading][0])){
        comparison(lecture,src,example,rows[heading],output.textContent);
        const title=output.closest('section.teach-stage').querySelector('.lesson-heading');
        title.textContent='Why the original program prints this';
        return;
      }
    }
    editor(example,lecture.dataset.run,'main.rs',()=>src);
  }
  const scan=()=>document.querySelectorAll('.lecture').forEach(mount);
  new MutationObserver(scan).observe(document.documentElement,{childList:true,subtree:true});
  scan();
})();

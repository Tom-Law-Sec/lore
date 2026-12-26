// Dictation never grades an answer or auto-sends a transcript to the tutor.
(()=>{
  const mounted=new WeakSet();
  let current;
  function mount(el) {
    if(mounted.has(el))return;
    const field=document.querySelector('[data-dictation="'+el.dataset.micFor+'"]');
    if(!field)return;
    mounted.add(el);
    const add=(tag,text='')=>{
      const n=document.createElement(tag);n.textContent=text;
      if(tag==='button')n.type='button';
      el.append(n);return n;
    };
    const mic=add('button','Dictate'),language=add('select'),meter=add('meter'),cancel=add('button','Cancel');
    const status=add('small');
    status.setAttribute('role','status');
    language.setAttribute('aria-label','Dictation language');
    meter.setAttribute('aria-label','Microphone level');
    meter.max=1;
    for(const [code,name] of Object.entries(window.loreVoice.names))language.add(new Option(name,code));
    cancel.hidden=meter.hidden=true;
    const reset=(session,message)=>{
      clearTimeout(session.timer);
      cancelAnimationFrame(session.animation);
      session.stream?.getTracks().forEach(t=>t.stop());
      session.context?.close().catch(()=>{});
      if(current!==session)return;
      current=null;
      cancel.hidden=meter.hidden=true;
      mic.disabled=language.disabled=false;
      mic.textContent='Dictate';
      status.textContent=message;
    };
    cancel.onclick=()=>{if(current?.el===el)current.cancel()};
    mic.onclick=async()=>{
      if(current?.el===el){current.finish();return}
      current?.cancel();
      const session=current={el,abort:new AbortController()};
      const signal=session.abort.signal;
      session.cancel=()=>{session.abort.abort();reset(session,'Dictation cancelled.')};
      mic.disabled=language.disabled=true;
      cancel.hidden=false;
      status.textContent='Waiting for your microphone…';
      try{
        const stream=await navigator.mediaDevices.getUserMedia({audio:true});
        if(signal.aborted||!el.isConnected){stream.getTracks().forEach(t=>t.stop());return}
        session.stream=stream;
        const rec=new MediaRecorder(stream),parts=[];
        try{
          const ctx=session.context=new AudioContext(),analyser=ctx.createAnalyser();
          ctx.createMediaStreamSource(stream).connect(analyser);
          analyser.fftSize=512;
          const values=new Uint8Array(analyser.fftSize);
          const update=()=>{
            analyser.getByteTimeDomainData(values);
            meter.value=Math.min(1,Math.sqrt(values.reduce((v,s)=>v+(s-128)**2,0)/values.length)/32);
            session.animation=requestAnimationFrame(update);
          };
          meter.hidden=false;update();
        }catch{/* Recording can work even if a level meter is unavailable. */}
        rec.ondataavailable=e=>{if(e.data.size)parts.push(e.data)};
        rec.onerror=()=>{session.abort.abort();reset(session,'Recording failed. Check your microphone.')};
        rec.onstop=async()=>{
          stream.getTracks().forEach(t=>t.stop());
          clearTimeout(session.timer);cancelAnimationFrame(session.animation);
          if(signal.aborted)return;
          meter.hidden=mic.disabled=true;
          status.textContent='Transcribing on your Lore server…';
          try{
            const audio=await window.loreVoice.pcm(new Blob(parts,{type:rec.mimeType}));
            if(signal.aborted)return;
            const r=await window.loreVoice.request({text:'Dictation',free:true,lang:language.value,audio},signal);
            if(signal.aborted||!field.isConnected)return;
            const heard=r.heard?.trim();
            if(!heard){reset(session,r.tip||'No words heard. Try again.');return}
            const insert=()=>{
              if(!field.isConnected)return;
              const start=field.selectionStart??field.value.length;
              const result=field.value.slice(0,start)+(start&&!/\s$/.test(field.value.slice(0,start))?' ':'')+heard+field.value.slice(start);
              if(field.disabled || (field.maxLength>0 && result.length>field.maxLength)){
                status.textContent='Copy this transcript into your draft when ready. '+heard;return;
              }
              field.value=result;
              field.dispatchEvent(new Event('input',{bubbles:true}));
              field.focus();
            };
            reset(session,'Check the transcript before sending.');
            insert();
          }catch(err){reset(session,err.message||'Transcription unavailable.')}
        };
        session.finish=()=>{if(rec.state==='recording'){mic.disabled=true;rec.stop()}};
        rec.start();
        mic.disabled=false;
        mic.textContent='Finish';
        status.textContent='Listening for up to 15 seconds.';
        session.timer=setTimeout(session.finish,15000);
      }catch{reset(session,'Microphone unavailable. Allow microphone access or type instead.')}
    };
  }
  new MutationObserver(records=>{
    if(current&&(!current.el.isConnected||document.querySelector('.pair-server[open]')))current.cancel();
    for(const r of records)for(const n of r.addedNodes)if(n.nodeType===1){
      if(n.matches('[data-mic-for]'))mount(n);
      n.querySelectorAll('[data-mic-for]').forEach(mount);
    }
  }).observe(document.documentElement,{childList:true,subtree:true});
  document.addEventListener('visibilitychange',()=>{if(document.hidden)current?.cancel()});
  addEventListener('pagehide',()=>current?.cancel());
})();

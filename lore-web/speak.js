// Full-screen speaking card and the practice call. voice.js provides window.loreVoice.
(()=>{
  const el=(parent,tag,cls,text='')=>{
    const node=document.createElement(tag);
    node.className=cls;node.textContent=text;
    if(tag==='button')node.type='button';
    parent.append(node);
    return node;
  };
  let open;
  function screen(title) {
    open?.();
    const box=el(document.body,'div','talk');
    box.setAttribute('role','dialog');box.setAttribute('aria-modal','true');box.setAttribute('aria-label',title);
    const end=el(box,'button','talk-close','Close');
    const abort=new AbortController();
    const stops=new Set();
    const close=()=>{abort.abort();stops.forEach(f=>f());window.speechSynthesis?.cancel();box.remove();window.removeEventListener('popstate',close);if(open===close)open=null;};
    end.onclick=close;
    window.addEventListener('popstate',close);
    open=close;
    return {box,abort,stops,close};
  }
  async function say(view,text,lang,slow) {
    const {request,device,localRead}=window.loreVoice;
    // Only an offline voice on this device, never one that sends the text away.
    if(device[lang])return localRead(text,lang,slow,view.abort.signal);
    const data=await request({text:text.slice(0,500),lang,slow},view.abort.signal);
    if(view.abort.signal.aborted)return;
    const audio=new Audio('data:audio/wav;base64,'+data.wav);
    const stop=()=>audio.pause();
    view.stops.add(stop);
    await new Promise((done,fail)=>{audio.onended=audio.onpause=done;audio.onerror=fail;audio.play().catch(fail);});
    view.stops.delete(stop);
  }
  // Records until the speaker goes quiet, moving five bars with their voice.
  async function listen(view,bars,button) {
    if(document.hidden)return null;
    const stream=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true}});
    let context,recorder,frame,timer,tapped=false,left=document.hidden;
    const stop=()=>{if(recorder&&recorder.state!=='inactive')recorder.stop();};
    const release=()=>{stop();stream.getTracks().forEach(t=>t.stop());};
    // Leaving the app ends the recording and throws it away.
    const hidden=()=>{if(document.hidden){left=true;release();}};
    view.stops.add(release);
    document.addEventListener('visibilitychange',hidden);
    try {
      if(view.abort.signal.aborted||left)return null;
      context=new AudioContext();
      await context.resume();
      if(view.abort.signal.aborted||left)return null;
      const meter=context.createAnalyser();meter.fftSize=512;
      context.createMediaStreamSource(stream).connect(meter);
      recorder=new MediaRecorder(stream);
      const chunks=[];
      recorder.ondataavailable=e=>chunks.push(e.data);
      const samples=new Float32Array(meter.fftSize);
      const started=performance.now();
      let spoke=0,quiet=0;
      // Done sends the recording even when it was too soft to register.
      button.onclick=()=>{tapped=true;stop();};
      button.textContent='Done';
      bars.classList.add('live');
      const done=new Promise(resolve=>recorder.onstop=resolve);
      recorder.start();
      // A timer, because animation frames pause while the screen is off.
      timer=setTimeout(stop,12000);
      const tick=()=>{
        meter.getFloatTimeDomainData(samples);
        const level=Math.sqrt(samples.reduce((a,v)=>a+v*v,0)/samples.length);
        const now=performance.now();
        [...bars.children].forEach((bar,i)=>{
          const sway=.6+.4*Math.abs(Math.sin(now/110+i*1.7));
          bar.style.height=Math.min(64,8+level*600*sway*(1-Math.abs(i-2)*.2))+'px';
        });
        if(level>.008){spoke=now;quiet=0;}else if(spoke&&!quiet)quiet=now;
        if((quiet&&now-quiet>1200)||(!spoke&&now-started>6000))return stop();
        frame=requestAnimationFrame(tick);
      };
      tick();
      await done;
      if(view.abort.signal.aborted||left||!(spoke||tapped))return null;
      return await window.loreVoice.pcm(new Blob(chunks,{type:recorder.mimeType}));
    } finally {
      clearTimeout(timer);
      cancelAnimationFrame(frame);
      release();
      context?.close();
      view.stops.delete(release);
      document.removeEventListener('visibilitychange',hidden);
      button.onclick=null;
      bars.classList.remove('live');
      [...bars.children].forEach(bar=>bar.style.height='');
    }
  }
  function fiveBars(parent) {
    const bars=el(parent,'div','talk-bars');
    bars.setAttribute('aria-hidden','true');
    for(let i=0;i<5;i++)el(bars,'i','');
    return bars;
  }
  const micError=e=>e.name==='NotAllowedError'?'Allow the microphone for Lore in your phone settings, then try again.':e.message;

  function celebrate(box) {
    const party=el(box,'div','talk-party');
    el(party,'div','talk-tick','✓');
    el(party,'strong','','Nice one!');
    const colours=['#58CC02','#1CB0F6','#FF4B4B','#FFC800','#CE82FF'];
    for(let i=0;i<28;i++) {
      const bit=el(party,'b','');
      bit.style.cssText=`left:${(i*37)%100}%;background:${colours[i%5]};animation-delay:${(i%7)*60}ms`;
    }
    try {
      const context=new AudioContext();
      [660,880,1320].forEach((hz,i)=>{
        const tone=context.createOscillator(),gain=context.createGain(),at=context.currentTime+i*.11;
        tone.frequency.value=hz;gain.gain.setValueAtTime(.18,at);gain.gain.exponentialRampToValueAtTime(.001,at+.3);
        tone.connect(gain).connect(context.destination);tone.start(at);tone.stop(at+.3);
      });
      setTimeout(()=>context.close(),900);
    } catch {}
    navigator.vibrate?.(60);
  }

  window.loreSpeak=({text,lang})=>{
    const view=screen('Say it');
    const {box}=view;
    el(box,'p','talk-label','Say this out loud');
    el(box,'h2','talk-phrase',text).lang=lang;
    const row=el(box,'div','talk-row');
    for(const [label,slow] of [['Listen',false],['Slow',true]])
      el(row,'button','talk-small',label).onclick=()=>say(view,text,lang,slow).catch(e=>status.textContent=e.message);
    const bars=fiveBars(box);
    const status=el(box,'p','talk-status','Tap the button and speak.');
    status.setAttribute('role','status');
    const main=el(box,'button','talk-main','Tap to speak');
    const skip=el(box,'button','talk-small','Skip');
    const next=()=>{view.close();document.querySelector('[data-testid="teach-start-quiz"]')?.click();};
    skip.onclick=next;
    async function attempt() {
      try {
        status.textContent='Listening…';
        const audio=await listen(view,bars,main);
        if(!audio){status.textContent='I did not hear anything. Try again.';return;}
        main.disabled=true;status.textContent='Checking…';
        const data=await window.loreVoice.request({text,lang,audio},view.abort.signal);
        status.textContent=(data.heard?'I heard “'+data.heard+'”. ':'')+(data.match?'':data.tip||'');
        if(data.match){celebrate(box);setTimeout(()=>{if(!view.abort.signal.aborted)next();},1700);}
      } catch(e) {
        if(e.name!=='AbortError')status.textContent=micError(e);
      } finally {
        main.disabled=false;main.textContent='Tap to speak';main.onclick=attempt;
      }
    }
    main.onclick=attempt;
  };

  function call(course,topic,level) {
    const view=screen('Call with Pip');
    const {box}=view;
    el(box,'h2','talk-title','Call with Pip');
    const who=el(box,'select','talk-who');
    who.setAttribute('aria-label','Who to talk to');
    for(const [value,name] of [['codex','Codex'],['agy','Antigravity'],['local','Local model (fastest)']])who.add(new Option(name,value));
    try{who.value=localStorage.getItem('lore.call')||'codex';}catch{}
    who.onchange=()=>{try{localStorage.setItem('lore.call',who.value);}catch{}};
    el(box,'p','talk-label','Your voice stays on your server. The words are sent to the model you pick.');
    const line=el(box,'div','talk-line');
    const spoken=el(line,'p','talk-said');
    const meaning=el(line,'p','talk-meaning');
    const yours=el(box,'p','talk-yours');
    const bars=fiveBars(box);
    const status=el(box,'p','talk-status');
    status.setAttribute('role','status');
    const main=el(box,'button','talk-main','Start call');
    const lang=window.loreVoice.detect('',course);
    const turns=[];
    async function round() {
      main.onclick=null;main.disabled=true;who.disabled=true;
      try {
        status.textContent='Pip is thinking…';
        const response=await fetch(window.loreEndpoint('/api/call'),{method:'POST',signal:view.abort.signal,
          headers:{'Content-Type':'application/json'},body:JSON.stringify({course,topic,level,with:who.value,turns:turns.slice(-12)})});
        if(!response.ok)throw Error('Pip did not answer. Try again, or pick another model.');
        const reply=await response.json();
        turns.push({me:false,text:reply.say});
        spoken.textContent=reply.say;spoken.lang=lang;meaning.textContent=reply.meaning;
        status.textContent='Pip is speaking…';
        await say(view,reply.say,lang,false).catch(()=>{meaning.textContent=reply.meaning+' (Audio did not play.)';});
        await answer();
      } catch(e) {
        if(e.name==='AbortError')return;
        status.textContent=micError(e);
        main.disabled=who.disabled=false;main.textContent='Try again';main.onclick=round;
      }
    }
    async function answer() {
      if(view.abort.signal.aborted)return;
      main.disabled=false;status.textContent='Your turn. Speak when ready.';
      const audio=await listen(view,bars,main);
      let heard='';
      if(audio) {
        main.disabled=true;status.textContent='Listening back…';
        const data=await window.loreVoice.request({text:'.a',lang,audio,free:true},view.abort.signal);
        heard=(data.heard||'').slice(0,500);
      }
      if(view.abort.signal.aborted)return;
      if(!heard) {
        status.textContent='I did not catch that.';
        main.disabled=false;main.textContent='Tap to answer';
        main.onclick=()=>{main.onclick=null;answer().catch(e=>status.textContent=micError(e));};
        return;
      }
      yours.textContent='You: '+heard;
      turns.push({me:true,text:heard});
      await round();
    }
    main.onclick=round;
  }
  document.addEventListener('click',e=>{
    const button=e.target.closest?.('[data-call]');
    if(button)call(button.dataset.call,button.dataset.topic||'',button.dataset.level||'');
  });
})();

// Accessible playback and opt-in practice. Only same-origin Lore receives audio.
(() => {
  const names = {en:'English',ja:'Japanese',ru:'Russian',ko:'Korean',ar:'Arabic',bg:'Bulgarian',
    cs:'Czech',da:'Danish',de:'German',el:'Greek',es:'Spanish',et:'Estonian',fi:'Finnish',
    fr:'French',hi:'Hindi',hr:'Croatian',hu:'Hungarian',id:'Indonesian',it:'Italian',
    lt:'Lithuanian',lv:'Latvian',nl:'Dutch',pl:'Polish',pt:'Portuguese',ro:'Romanian',
    sk:'Slovak',sl:'Slovenian',sv:'Swedish',tr:'Turkish',uk:'Ukrainian',vi:'Vietnamese'};
  const device={zh:'Mandarin Chinese',bn:'Bengali',ur:'Urdu',pa:'Punjabi',mr:'Marathi',te:'Telugu',ta:'Tamil',
    gu:'Gujarati',th:'Thai',fa:'Persian',sw:'Swahili',ms:'Malay',tl:'Tagalog',he:'Hebrew',kn:'Kannada',
    ml:'Malayalam',ha:'Hausa',yo:'Yoruba',ne:'Nepali',am:'Amharic',my:'Burmese',uz:'Uzbek',yue:'Cantonese'};
  Object.assign(names,device);
  async function localRead(chunk,lang,slow,signal) {
    const synth=window.speechSynthesis;
    const voice=synth?.getVoices().find(v=>v.localService && v.lang.toLowerCase().split(/[-_]/)[0]===lang && !(lang==='zh' && /hk|yue/i.test(v.lang)));
    if(!voice)throw Error('No matching offline device voice. Install one in system settings. You can still record and practise writing.');
    const utterance=new SpeechSynthesisUtterance(chunk);
    utterance.lang=voice.lang;
    utterance.voice=voice;
    utterance.rate=slow ? .72 : 1;
    await new Promise((resolve,reject)=>{
      signal.addEventListener('abort',()=>{synth.cancel();resolve();},{once:true});
      utterance.onend=resolve;
      utterance.onerror=()=>reject(Error('Device voice unavailable.'));
      synth.speak(utterance);
    });
  }
  // Page-local, bounded synthetic audio only. Reuse an in-flight warm-up on tap.
  const clips = new Map();
  function spoken(text, lang, slow, signal) {
    const key=JSON.stringify([lang,slow,text]);
    if(clips.has(key)) return clips.get(key);
    if(text.length>64)return request({text,lang,slow},signal);
    const pending=request({text,lang,slow}).then(result=>{
      if(!result.wav || result.wav.length>900000)clips.delete(key);
      return result;
    }).catch(error=>{clips.delete(key);throw error;});
    if(clips.size>=10)clips.delete(clips.keys().next().value);
    clips.set(key,pending);
    return pending;
  }
  const sounds={あ:'a',い:'i',う:'u',え:'e',お:'o',か:'ka',き:'ki',く:'ku',け:'ke',こ:'ko'};
  function kana(value) {
    return value.normalize('NFKC').replace(/[\s・、,。/]+/gu,'')
      .replace(/[ァ-ヶ]/gu,c=>String.fromCharCode(c.charCodeAt(0)-96));
  }
  function recorded(text) {
    const chars=[...kana(text)];
    return chars.length && chars.length<=10 && chars.every(c=>sounds[c]) ? chars : null;
  }
  function drill(el, target, play) {
    const box=document.createElement('section');
    box.className='sound-drill';
    el.append(box);
    function child(tag,text) {
      const node=document.createElement(tag);
      if(tag==='button') node.type='button';
      node.textContent=text;
      box.append(node);
      return node;
    }
    const letters=[...target];
    const canRead=letters.every(c=>sounds[c]);
    child('p',canRead?'Tap each sound. Then type what you hear.':'Listen, then write the same line.');
    if(canRead)for(const letter of letters) {
      const button=child('button',letter+' · '+sounds[letter]);
      button.onclick=()=>play(false,letter);
    }
    if(canRead) {
      let selected=letters[0];
      const details=child('details','');
      const summary=document.createElement('summary');
      summary.textContent='Trace a character';
      const canvas=document.createElement('canvas');
      canvas.width=canvas.height=400;
      canvas.setAttribute('aria-label','Trace the character with a finger or mouse');
      const clear=document.createElement('button');
      clear.type='button';
      clear.textContent='Clear strokes';
      details.append(summary,canvas,clear);
      const pen=canvas.getContext('2d');
      function reset() {
        pen.clearRect(0,0,400,400);
        pen.font='300px sans-serif';
        pen.fillStyle='#cbd8dd';
        pen.textAlign='center';
        pen.textBaseline='middle';
        pen.fillText(selected,200,208);
        pen.lineWidth=11;
        pen.strokeStyle='#096c62';
        pen.lineCap='round';
      }
      clear.onclick=reset;
      reset();
      box.querySelectorAll(':scope > button').forEach((button,index)=>{
        button.addEventListener('click',()=>{selected=letters[index];reset();});
      });
      function point(e) {
        const rect=canvas.getBoundingClientRect();
        return [(e.clientX-rect.left)*400/rect.width,(e.clientY-rect.top)*400/rect.height];
      }
      canvas.onpointerdown=e=>{
        if(!e.isPrimary)return;
        canvas.setPointerCapture(e.pointerId);
        pen.beginPath();
        pen.moveTo(...point(e));
      };
      canvas.onpointermove=e=>{
        if(e.isPrimary && canvas.hasPointerCapture(e.pointerId)) {
          pen.lineTo(...point(e));
          pen.stroke();
        }
      };
    }
    const field=child('input','');
    field.placeholder=canRead?'Kana or romaji':'Write it here';
    field.setAttribute('aria-label',field.placeholder);
    field.dir='auto';
    field.autocomplete='off';
    field.spellcheck=false;
    const check=child('button','Check writing');
    const result=child('p','');
    result.setAttribute('role','status');
    check.onclick=()=>{
      const clean=t=>t.normalize('NFKC').trim().toLowerCase().replace(/\s+/g,' ');
      const latin=canRead && /^[a-z\s-]+$/i.test(field.value);
      const typed=latin?clean(field.value).replace(/[\s-]/g,''):clean(field.value);
      const expected=latin?letters.map(c=>sounds[c]).join(''):clean(target);
      if(!typed) {field.focus();return;}
      if(typed===expected) {
        result.textContent='That matches. Try it once from memory.';
        return;
      }
      if(canRead) {
        let i=0,offset=0;
        for(const letter of letters) {
          const token=latin?sounds[letter]:letter;
          if(!typed.startsWith(token,offset))break;
          offset+=token.length;
          i++;
        }
        result.textContent=i<letters.length?
          'Sound '+(i+1)+' is '+letters[i]+' ('+sounds[letters[i]]+'). Try just that change.':
          'Stop after the last sound.';
      } else {
        result.textContent='Compare your spelling with the example, then try again.';
      }
    };
  }
  let current;
  const mounted = new Map();
  window.loreVoice={request,pcm,detect,names,device,localRead};
  function detect(text, course) {
    if (/[ぁ-ヿ]/u.test(text) && /japanese|hiragana|日本語/i.test(course))return 'ja';
    const hint = Object.keys(names).find(k=>course.toLowerCase().includes(names[k].toLowerCase()));
    if (hint) return hint;
    if (/chinese/i.test(course)) return 'zh';
    if (/farsi/i.test(course)) return 'fa';
    if (/filipino/i.test(course)) return 'tl';
    if (/[ぁ-ヿ]/u.test(text)) return 'ja';
    if (/[一-龯]/u.test(text)) return 'zh';
    if (/[а-яё]/iu.test(text)) return /[іїєґ]/iu.test(text) ? 'uk':'ru';
    if (/[가-힣]/u.test(text)) return 'ko';
    if (/[\u0600-\u06ff]/u.test(text)) return 'ar';
    return 'en';
  }
  async function request(data, signal) {
    const response = await fetch(window.loreEndpoint('/api/speech'), {method:'POST', signal,
      headers:{'Content-Type':'application/json'},body:JSON.stringify(data),cache:'no-store'});
    if (response.status===429) throw Error('Pip is already listening or speaking. Try again shortly.');
    if (!response.ok) throw Error('Local speech is unavailable. Try a shorter phrase or check the voice service.');
    return response.json();
  }
  async function pcm(blob) {
    const context = new OfflineAudioContext(1, 1, 16000);
    const decoded = await context.decodeAudioData(await blob.arrayBuffer());
    const samples = decoded.getChannelData(0).subarray(0,240000);
    const bytes = new Uint8Array(samples.length * 2);
    const view = new DataView(bytes.buffer);
    samples.forEach((v,i)=>view.setInt16(i*2,Math.min(1,Math.max(-1,v))*32767,true));
    let binary='';
    for (let i=0;i<bytes.length;i+=8192) binary+=String.fromCharCode(...bytes.subarray(i,i+8192));
    return btoa(binary);
  }
  function chart(parent, data) {
    const caption = document.createElement('p');
    caption.textContent='Pitch movement · example '+data.seconds[0]+'s / you '+data.seconds[1]+'s';
    parent.append(caption);
    const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
    svg.setAttribute('viewBox','0 0 260 90');
    svg.setAttribute('role','img');
    svg.setAttribute('aria-label','Relative pitch in semitones. Example '+data.reference.join(', ')+'. You '+data.attempt.join(', '));
    const scale=35/Math.max(3,...data.reference.concat(data.attempt).map(Math.abs));
    [data.reference,data.attempt].forEach((values,i)=>{
      const line=document.createElementNS(svg.namespaceURI,'polyline');
      line.setAttribute('points',values.map((p,j)=>(10+j*60)+','+(45-p*scale)).join(' '));
      line.setAttribute('stroke',i?'#ffbf57':'#63ead7');
      if(i) line.setAttribute('stroke-dasharray','7 5');
      line.setAttribute('stroke-width','3');
      line.setAttribute('fill','none');
      svg.append(line);
    });
    parent.append(svg,'Solid = example · dashed = you. Pitch is relative to each voice. This is a practice guide, not an accent grade.');
  }
  function mount(el) {
    if (mounted.has(el)) return;
    const {mode,course='',text=''}=el.dataset;
    if (!text.trim()) return;
    const lang=detect(text,course);
    const intro=el.dataset.intro==='true';
    const beginner=intro || /beginner|basic/i.test(el.dataset.level||'');
    const syllables=lang==='ja' && /^[ぁ-ゖァ-ヶ]{1,10}$/u.test(kana(text));
    const lab=mode==='lab';
    const practice=lab || mode==='practice' || (mode==='example' && (lang!=='en'||/english/i.test(course)));
    if (mode==='example' && !practice) return;
    // An English question keeps Listen, without the language picker taking up room.
    if (!mode && lang==='en') el.classList.add('voice-quiet');
    const add=(tag,label='')=>{
      const node=document.createElement(tag);
      node.textContent=label;
      if(tag==='button') node.type='button';
      el.append(node);
      return node;
    };
    const field=lab?add('textarea'):null;
    if(field) {
      field.maxLength=160;
      field.value=text;
      field.setAttribute('aria-label','Phrase to practise');
    }
    const select=add('select');
    select.setAttribute('aria-label','Spoken language');
    for(const [code,name] of Object.entries(names)) select.add(new Option(name,code));
    select.value=lang;
    const listen=add('button','Listen');
    listen.insertAdjacentHTML('afterbegin','<svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9h4l5-4v14l-5-4H3zM16 8q4 4 0 8M19 5q7 7 0 14"/></svg>');
    const slow=add('button','Slow');
    const stop=add('button','Stop');
    stop.hidden=true;
    const record=practice?add('button','Record'):null;
    const cancel=practice?add('button','Discard'):null;
    if(record) {
      cancel.hidden=true;
      add('small','Up to 15 seconds. Stop & check sends audio to your Lore server for analysis. Discard cancels.');
    }
    const credit=add('small');
    function updateCredit() {
      credit.textContent=select.value==='ja' && recorded(field?field.value:text)?
        'Recorded sounds · Wikimedia Commons':device[select.value]?'AI-generated audio requires an installed offline device voice. Transcript feedback only.':'AI-generated voice · Supertonic 3';
      if(field) {field.lang=select.value;field.dir='auto';}
    }
    updateCredit();
    select.addEventListener('change',updateCredit);
    field?.addEventListener('input',updateCredit);
    let dictating=false, dictated;
    const status=add('div');
    status.setAttribute('role','status');
    status.setAttribute('aria-live','polite');
    window.speechSynthesis?.getVoices();
    let session, player, recorder, stream, timer;
    function cleanup() {
      if(session) status.textContent='';
      session?.abort();
      session=null;
      clearTimeout(timer);
      player?.pause();
      player=null;
      if(recorder && recorder.state!=='inactive') recorder.stop();
      stream?.getTracks().forEach(t=>t.stop());
      stream=recorder=null;
      if(current===cleanup) current=null;
      select.disabled=listen.disabled=slow.disabled=false;
      if(field) field.disabled=false;
      stop.hidden=true;
      if(record) {record.disabled=false;record.textContent='Record';cancel.hidden=true;}
    }
    mounted.set(el,cleanup);
    function begin() {
      current?.();
      current=cleanup;
      session=new AbortController();
      select.disabled=listen.disabled=slow.disabled=true;
      if(field) field.disabled=true;
      if(record) record.disabled=true;
      return session.signal;
    }
    function done(signal,msg) {
      if(signal.aborted) return;
      cleanup();
      status.textContent=msg;
    }
    // In "こんにちは (konnichiwa) — hello" only the first part is said aloud.
    const native=t=>mode==='example' && lang!=='en' ? t.replace(/\s*[(（][^)）]*[a-zāīūēō][^)）]*[)）]/giu,'').split(/\s+[—–=:-]\s+|\s*\/\s+/)[0]||t : t;
    const phrase=()=> native((field?field.value:text).trim()).trim();
    async function play(slower,source=phrase()) {
      const signal=begin();
      stop.hidden=false;
      try {
        const chunks=source.match(/[\s\S]{1,430}(?:\s+|$)|[\s\S]{1,430}/gu) || [];
        for(const chunk of chunks) {
          status.textContent='Preparing voice…';
          if(device[select.value]) {
            await localRead(chunk,select.value,slower,signal);
            if(signal.aborted)return;
            continue;
          }
          const letters=select.value==='ja' && recorded(chunk);
          const sources=letters ? letters.map(c=>'/kana/'+sounds[c]+'.wav') :
            ['data:audio/wav;base64,'+(await spoken(chunk,select.value,slower,signal)).wav];
          for(const src of sources) {
            if(signal.aborted) return;
            player=new Audio(src);
            if(letters && slower)player.playbackRate=.75;
            status.textContent='Playing '+names[select.value]+'…';
            await new Promise((resolve,reject)=>{
              signal.addEventListener('abort',resolve,{once:true});
              player.onended=resolve;
              player.onerror=()=>reject(Error('Audio could not play.'));
              player.play().catch(reject);
            });
          }
          if(signal.aborted)return;
        }
        done(signal,'');
      } catch(error) {done(signal,error.message);}
    }
    listen.onclick=()=>play(false);
    slow.onclick=()=>play(true);
    stop.onclick=()=>done(session.signal,'Playback stopped.');
    if(mode==='example' && !device[lang] && text.length<=64) {
      if(lang==='ja' && recorded(text)) {
        for(const c of new Set(recorded(text))) new Audio('/kana/'+sounds[c]+'.wav').load();
      } else {
        setTimeout(()=>{
          if(el.isConnected && !current && select.value===lang)
            spoken(text,lang,false).catch(()=>{});
        },350);
      }
    }
    if(!record) return;
    cancel.onclick=()=>done(session.signal,'Discarded.');
    // Lessons use the full-screen speaking card. The labs keep the recorder.
    if(mode==='example' && !device[lang] && window.loreSpeak) {
      record.textContent='Say it';
      record.onclick=()=>window.loreSpeak({text:phrase(),lang:select.value});
      cancel.remove();
    }
    if(mode==='example' && (intro || syllables)) {
      drill(el,syllables?kana(text):text,play);
    } else if(practice && mode!=='practice') {
      const tasks=add('details');
      tasks.className='practice-dialogue';
      function child(tag,value) {
        const node=document.createElement(tag);
        node.textContent=value;
        tasks.append(node);
        return node;
      }
      child('summary','Read, write & talk with Pip');
      const instructions=child('p','Read the line. Who might say it, and what do they need? Explain in your own words. Then try a reply in the language you’re learning.');
      if(beginner) instructions.textContent='Read the example. Write it from memory or say it back.';
      const answer=child('textarea','');
      answer.placeholder='Your interpretation or reply…';
      answer.maxLength=800;
      answer.dir='auto';
      answer.setAttribute('aria-label','Your interpretation or reply');
      const dictate=child('button','Speak a reply');
      dictate.type='button';
      dictate.onclick=()=>{
        if(!record.disabled && !recorder) {
          dictating=true;
          record.click();
          dictating=false;
          record.focus();
        }
      };
      const send=child('button','Ask Pip to review');
      send.type='button';
      child('small','Review sends text to your tutor and any enabled language reviewers. Audio stays on the Lore server during analysis.');
      const thread=child('div','');
      thread.setAttribute('aria-live','polite');
      const history=[];
      let previous='';
      send.onclick=async()=>{
        const reply=answer.value.trim();
        if(!reply) {answer.focus();return;}
        const language=names[select.value], example=phrase();
        if(previous!==language+example) {history.length=0;thread.replaceChildren();}
        previous=language+example;
        const task=history.length?'Continue this short roleplay. Respond naturally to my reply and ask a related question.':
          'Help me interpret the sample and start a realistic conversation. Check my interpretation or first reply. Choose a real setting and give me a goal.';
        const message=beginner?
          'Beginner '+language+' drill. Example: '+example+'. My attempt: '+reply+
          '. Compare ONLY this line. Give one short English cue in under 20 words. No new vocabulary, roleplay, settings or grammar. In guiding_question repeat only the original line. Never rate a voice from text.':
          task+' I am learning '+language+'. Example: '+example+
          '. In English, say briefly whether the meaning works. Accept natural regional and register variants. Only correct a clear error, explaining one change. If the answer works, move the conversation forward without inventing a problem. Avoid unsupported usage claims. Include a sound cue when helpful. You only have text, never rate my voice. Put just the next short line of dialogue in '+language+' in guiding_question. My attempt: '+reply;
        send.disabled=true;
        const note=document.createElement('p');
        note.textContent='Pip is reading…';
        thread.prepend(note);
        try {
          const res=await fetch(window.loreEndpoint('/api/ai/tutor'),{method:'POST',headers:{'Content-Type':'application/json'},
            body:JSON.stringify({message,course_title:course || language,current_context:"Language practice · "+(el.dataset.lesson||language),history:history.slice(-5)})});
          if(!res.ok) throw Error();
          const result=await res.json();
          if(!result.explanation)throw Error();
          if(language!==names[select.value] || example!==phrase()) {note.remove();return;}
          const next=result.guiding_question||'';
          history.push([message,result.explanation+' '+next]);
          note.textContent='You · '+reply+'\n\nPip · '+result.explanation+'\n\n'+next;
          if(next) {
            const replay=document.createElement('button');
            replay.type='button';
            replay.textContent='Hear Pip’s line';
            replay.onclick=()=>play(false,next);
            note.append(document.createElement('br'),replay);
          }
          instructions.textContent=beginner?'Try the same line again.':'Reply to Pip in '+language+'. Change a detail, ask for clarification or try the correction in your own sentence.';
          if(answer.value.trim()===reply) answer.value='';
          answer.placeholder='Write or speak your next line…';
        } catch {note.textContent='Pip could not review this turn. Your text is still here. Check your model and try again.';}
        finally {send.disabled=false;}
      };
      select.addEventListener('change',()=>{history.length=0;thread.replaceChildren();});
      dictated=text=>{answer.value=text;answer.focus();};
    }
    if(record.textContent!=='Say it') record.onclick=async()=>{
      if(recorder?.state==='recording') {
        record.disabled=true;
        clearTimeout(timer);
        recorder.stop();
        return;
      }
      const free=dictating;
      const target=phrase();
      if(!target || [...target].length>160) {
        status.textContent='Choose a phrase up to 160 characters in the speaking lab.';
        return;
      }
      const signal=begin();
      cancel.hidden=false;
      status.textContent='Waiting for microphone access…';
      try {
        const mic=await navigator.mediaDevices.getUserMedia({audio:true});
        if(signal.aborted) {mic.getTracks().forEach(t=>t.stop());return;}
        stream=mic;
        const parts=[];
        recorder=new MediaRecorder(mic);
        recorder.ondataavailable=e=>parts.push(e.data);
        recorder.onerror=()=>done(signal,'Recording failed. Check your microphone.');
        recorder.onstop=async()=>{
          mic.getTracks().forEach(t=>t.stop());
          if(signal.aborted) return;
          cancel.hidden=true;
          status.textContent='Pip is checking your phrase…';
          try {
            const audio=await pcm(new Blob(parts,{type:parts[0]?.type}));
            const result=await request({text:target,lang:select.value,audio,free},signal);
            if(signal.aborted) return;
            if(free) {
              done(signal,result.heard?'Check the transcript before asking Pip.':result.tip);
              if(result.heard)dictated(result.heard);
              return;
            }
            done(signal,(result.heard?('I heard “'+result.heard+'”. '+(result.match?'Words match. ':'Expected “'+target+'”. ')):'')+result.tip);
            if(result.reference) chart(status,result);
          } catch(error) {done(signal,error.message);}
        };
        recorder.start();
        record.disabled=false;
        record.textContent='Stop & check';
        status.textContent='Listening… Auto-check after 15 seconds.';
        timer=setTimeout(()=>record.click(),15000);
      } catch {done(signal,'Microphone unavailable. Allow microphone access in your browser and try again.');}
    };
  }
  new MutationObserver(records=>{
    for(const [el,cleanup] of mounted) if(!el.isConnected) {cleanup();mounted.delete(el);}
    for(const r of records) for(const node of r.addedNodes) if(node.nodeType===1) {
      if(node.matches('.voice-tools')) mount(node);
      else node.querySelectorAll('.voice-tools').forEach(mount);
    }
  }).observe(document.documentElement,{subtree:true,childList:true});
  document.querySelectorAll('.voice-tools').forEach(mount);
})();

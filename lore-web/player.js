// NewPipe supplies public media tracks. dash.js synchronises playback in one native video element.
(() => {
  const active=new Map();
  let library;
  function load() {
    if (!library) library=new Promise((resolve,reject)=>{
      const script=document.createElement('script');
      script.src='/vendor/dash.all.min.js';
      script.onload=()=>resolve(window.dashjs);
      script.onerror=()=>{library=null;reject(Error('Player unavailable'));};
      document.head.append(script);
    });
    return library;
  }
  async function attach(video) {
    if(active.has(video)) return;
    const url=video.dataset.manifest;
    const id=url.match(/\/([\w-]{11})\/clip\.mpd$/)?.[1];
    if(!id)return;
    const start=Number(video.dataset.start)||0;
    const end=Number(video.dataset.end);
    const bounded=Number.isFinite(end)&&end>start;
    const key='lore.watch.'+id+'.'+start;
    let position=start, player;
    try{position=Math.max(start,Number(localStorage.getItem(key))||0);}catch{}
    if(!Number.isFinite(position)||(bounded&&position>=end))position=start;
    const status=document.createElement('div');
    status.className='player-resume';
    status.setAttribute('role','status');
    video.parentElement.after(status);
    const link=video.closest('.video-card,.teach-video-card')?.querySelector('a[href^="https://youtu.be/"]');
    function update(){
      if(link)link.href='https://youtu.be/'+id+'?t='+position;
    }
    update();
    const events=new AbortController();
    const on=(name,fn)=>video.addEventListener(name,fn,{signal:events.signal});
    let timer,finished=false,bar,draw=()=>{};
    function finish(){
      clearTimeout(timer);
      if(finished)return;
      finished=true;
      video.pause();
      position=start;
      try{localStorage.removeItem(key);}catch{}
      window.loreClipPosition?.(key,start);
      update();
      if(bounded&&video.currentTime!==start)video.currentTime=start;
      status.textContent='Clip complete.';
      draw();
    }
    function check(){
      clearTimeout(timer);
      if(video.readyState<1)return;
      const t=video.currentTime;
      if(bounded){
        if(t>=end){if(finished)video.currentTime=start;else finish();return;}
        if(t<start){video.currentTime=start;return;}
        if(!video.paused&&!video.seeking&&video.playbackRate>0){
          timer=setTimeout(check,Math.max(16,(end-t)*1000/video.playbackRate));
        }
      }
      draw();
      if(finished||video.seeking||video.readyState<2||video.ended)return;
      const second=Math.floor(t);
      if(second===position)return;
      position=second;
      try{localStorage.setItem(key,String(position));}catch{}
      window.loreClipPosition?.(key,position);
      update();
    }
    if(bounded){
      video.controls=false;
      video.disablePictureInPicture=true;
      bar=document.createElement('div');
      bar.className='clip-controls';
      bar.innerHTML='<input aria-label="Clip position" type="range" min="0" step="0.1"><button type="button">Play</button><span></span><button type="button">Mute</button>';
      status.before(bar);
      const range=bar.querySelector('input'), time=bar.querySelector('span');
      const [play,mute]=bar.querySelectorAll('button');
      const clock=n=>Math.floor(n/60)+':'+String(Math.floor(n%60)).padStart(2,'0');
      range.max=end-start;
      draw=()=>{
        const elapsed=finished?end-start:Math.max(0,video.currentTime-start);
        range.value=elapsed;
        time.textContent=clock(elapsed)+' / '+clock(end-start);
        range.setAttribute('aria-valuetext',time.textContent);
        play.textContent=finished?'Replay':video.paused?'Play':'Pause';
        mute.textContent=video.muted?'Unmute':'Mute';
      };
      play.onclick=()=>{
        if(!video.paused){video.pause();return;}
        if(finished||video.currentTime<start||video.currentTime>=end)video.currentTime=start;
        video.play().catch(()=>{status.textContent='Press play to start.';});
      };
      on('click',play.onclick);
      mute.onclick=()=>{video.muted=!video.muted;};
      range.oninput=()=>{
        if(+range.value>=end-start){finish();return;}
        finished=false;
        status.textContent='';
        video.currentTime=start+Number(range.value);
        draw();
      };
      const frame=video.parentElement;
      if(document.fullscreenEnabled){
        const full=document.createElement('button');
        full.type='button';
        full.textContent='⛶';
        full.setAttribute('aria-label','Toggle fullscreen');
        full.onclick=async()=>{
          if(document.fullscreenElement===frame)await document.exitFullscreen();
          else await frame.requestFullscreen();
        };
        bar.append(full);
        document.addEventListener('fullscreenchange',()=>{
          if(document.fullscreenElement===frame)frame.append(bar);
          else status.before(bar);
        },{signal:events.signal});
      }
      on('volumechange',draw);
      for(const event of ['seeking','seeked','ratechange','pause','loadedmetadata'])on(event,check);
      draw();
    }
    active.set(video,()=>{
      events.abort();
      clearTimeout(timer);
      player?.reset();
      bar?.remove();
      status.remove();
    });
    // YouTube's own player, limited to the assigned seconds, over the whole screen.
    function inApp(){
      player?.reset();
      const box=document.createElement('div');
      box.className='clip-box';
      box.style.cssText='position:fixed;inset:0;z-index:1000;background:#000;display:flex;flex-direction:column';
      const close=document.createElement('button');
      close.type='button';
      close.textContent='Close clip';
      close.className='btn btn-ghost';
      close.style.cssText='margin:12px;align-self:flex-end';
      close.onclick=()=>{
        if(document.fullscreenElement===box)document.exitFullscreen().catch(()=>{});
        box.remove();
      };
      const frame=document.createElement('iframe');
      frame.title='YouTube clip';
      // The page sends no referrer, and YouTube refuses to embed without one.
      frame.referrerPolicy='strict-origin-when-cross-origin';
      frame.allow='autoplay; encrypted-media; fullscreen';
      frame.allowFullscreen=true;
      frame.style.cssText='flex:1;width:100%;border:0';
      frame.src='https://www.youtube-nocookie.com/embed/'+id+'?autoplay=1&playsinline=1&rel=0&start='+
        Math.floor(position)+(bounded?'&end='+Math.ceil(end):'');
      box.append(close,frame);
      video.parentElement.append(box);
      box.requestFullscreen?.().catch(()=>{});
      close.focus();
    }
    function failed(){
      if(!video.isConnected)return;
      status.textContent='NewPipe could not play this clip. ';
      const retry=document.createElement('button');
      retry.type='button';
      retry.textContent='Try again';
      retry.onclick=()=>{active.get(video)?.();active.delete(video);attach(video);};
      const here=document.createElement('button');
      here.type='button';
      here.textContent='Play clip here';
      here.onclick=inApp;
      status.append(here,' ',retry,' or open YouTube outside Lore.');
    }
    status.textContent='Loading NewPipe…';
    try {
      const dash=await load();
      if(!video.isConnected)return;
      player=dash.MediaPlayer().create();
      player.on(dash.MediaPlayer.events.ERROR,failed);
      on('play',()=>{finished=false;check();});
      on('playing',()=>{status.textContent='';check();});
      on('canplay',()=>{if(!finished)status.textContent=video.paused?'Press play to start.':'';});
      on('timeupdate',check);
      on('ended',finish);
      player.initialize(video,url,true,position);
    }catch{failed();}
  }
  new MutationObserver(records=>{
    for(const [video,close] of active) if(!video.isConnected){active.delete(video);close();}
    for(const record of records)for(const node of record.addedNodes)if(node.nodeType===1){
      if(node.matches('video.lore-newpipe'))attach(node);
      else node.querySelectorAll('video.lore-newpipe').forEach(attach);
    }
  }).observe(document.documentElement,{subtree:true,childList:true});
  document.querySelectorAll('video.lore-newpipe').forEach(attach);
})();

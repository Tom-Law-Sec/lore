// Only the configured Lore origin receives a session. The session is remembered, the pairing key never.
(() => {
  const mobile=location.hostname==='tauri.localhost'||location.protocol==='tauri:';
  const address='lore.server_url.v1', slot='lore.session.v1';
  const request=window.fetch.bind(window);
  let base=mobile?(localStorage.getItem(address)||''):location.origin;
  const locked='lore.locked.v1';
  let token='',prompt,disconnecting=false;
  const valid=s=>{
    try {
      const u=new URL(s);
      return u.protocol==='https:' && u.origin===s;
    } catch {return false;}
  };
  if(mobile&&!valid(base)){
    base='';
    localStorage.removeItem(address);
  }
  if(!mobile)localStorage.removeItem(address);
  function savedToken(){
    try{
      const saved=JSON.parse(localStorage.getItem(slot)||'null');
      if(base&&saved?.host===base&&/^[a-f0-9]{64}$/.test(saved.token))return saved.token;
    }catch{}
    return '';
  }
  function forget(){
    token='';
    // Free the session's space first, even if the storage quota is exhausted.
    localStorage.removeItem(slot);
    window.loreWidgetsLock?.();
    try{localStorage.setItem(locked,'1');}catch{}
  }
  function expired(sent){
    if(disconnecting||sent!==token)return;
    // Another tab may already have paired while this request was in flight.
    const current=savedToken();
    if(current&&current!==sent){token=current;return;}
    unlock();
  }
  function protectedUrl(input){
    const u=new URL(input instanceof Request?input.url:input,location.href);
    return u.origin===base&&u.pathname.startsWith('/api/');
  }
  window.fetch=async (input,opts={})=>{
    if(!protectedUrl(input))return request(input,opts);
    const headers=new Headers(opts.headers||input.headers);
    // No token after an offline start. The 401 below then asks for the key.
    const sent=token;
    if(sent)headers.set('Authorization','Bearer '+sent);
    const r=await request(input,{...opts,headers,redirect:'error',cache:'no-store'});
    if(r.status===401)expired(sent);
    return r;
  };
  // dash.js also requests media ranges using XMLHttpRequest.
  const open=XMLHttpRequest.prototype.open,send=XMLHttpRequest.prototype.send;
  const urls=new WeakMap();
  XMLHttpRequest.prototype.open=function(method,url,...args){
    urls.set(this,protectedUrl(url));
    return open.call(this,method,url,...args);
  };
  XMLHttpRequest.prototype.send=function(...args){
    if(token&&urls.get(this)){
      const sent=token;
      this.setRequestHeader('Authorization','Bearer '+sent);
      this.addEventListener('loadend',()=>{if(this.status===401)expired(sent);},{once:true});
    }
    return send.apply(this,args);
  };
  function unlock(start){
    if(prompt)return;
    forget();
    const dialog=prompt=document.createElement('dialog');
    dialog.className='pair-server';
    dialog.innerHTML='<form><small>LORE · PRIVATE SERVER</small><h1>Connect to Lore</h1><label>Server address<input type="url" required placeholder="https://learn.example.org" autocomplete="off"></label><label>Server access key<input type="password" required autocomplete="off" spellcheck="false" placeholder="Paste your server key"></label><details><summary>Where is my key?</summary><p>For a standard installation, run this privately as the user who installed Lore on your server.</p><code>cat ~/.config/lore/access.key</code></details><p>Only enter your key on a server you trust.</p><button>Connect</button><p role="status"></p></form>';
    const [url,key]=dialog.querySelectorAll('input');
    const status=dialog.querySelector('[role=status]'),button=dialog.querySelector('button');
    url.value=base;
    url.readOnly=!!base;
    dialog.oncancel=e=>e.preventDefault();
    dialog.querySelector('form').onsubmit=async e=>{
      e.preventDefault();
      const host=url.value.trim().replace(/\/+$/,'');
      if(!valid(host)&&!(host===location.origin&&!mobile&&['127.0.0.1','localhost','[::1]'].includes(location.hostname))){
        status.textContent='Enter an HTTPS origin without a path, query or login details.';return;
      }
      const secret=key.value.trim();
      key.value='';
      if(!/^[a-f0-9]{64}$/i.test(secret)){status.textContent='Enter the 64-character server key.';return;}
      button.disabled=true;status.textContent='Connecting…';
      try{
        const r=await request(host+'/api/session',{method:'POST',headers:{Authorization:'Bearer '+secret},redirect:'error',cache:'no-store',signal:AbortSignal.timeout(15000)});
        if(r.status===401){status.textContent='Key rejected. Check your server key.';return;}
        if(r.status===503){status.textContent='The server could not save this session. Check free space and write permissions on the server.';return;}
        if(!r.ok)throw Error();
        const data=await r.json();
        if(!/^[0-9a-f]{64}$/.test(data.session))throw Error();
        base=host;
        if(mobile)localStorage.setItem(address,host);
        token=data.session;
        localStorage.setItem(slot,JSON.stringify({host,token}));
        localStorage.removeItem(locked);
        dialog.close();dialog.remove();prompt=null;
        if(start)start();else location.reload();
      }catch{status.textContent='Connection failed. Check HTTPS, the server address and your private network.';}
      finally{button.disabled=false;}
    };
    document.body.append(dialog);dialog.showModal();
  }
  token=savedToken();
  addEventListener('storage',e=>{
    if(disconnecting||!(e.key===slot||e.key===null))return;
    const current=savedToken();
    if(current===token)return;
    if(!current)window.loreWidgetsLock?.();
    location.reload();
  });
  // Ask while the app itself is still downloading, so the two waits overlap.
  const probe=base?request(base+'/api/openapi.json',{headers:token?{Authorization:'Bearer '+token}:{},redirect:'error',cache:'no-store',signal:AbortSignal.timeout(4000)}).then(r=>r.status,()=>0):0;
  window.loreBoot=async open=>{
    const start=()=>{document.getElementById('boot')?.remove();open();};
    const status=await probe;
    if(!base||status===401||(!token&&(mobile||localStorage.getItem(locked))))unlock(start);
    else start();
  };
  document.addEventListener('click',async e=>{
    if(disconnecting||!e.target.closest('[data-lock-server]'))return;
    // This device forgets the session first, whatever the server manages to do.
    const held=token;
    disconnecting=true;
    forget();
    try{
      const r=await request(base+'/api/logout',{method:'POST',headers:{Authorization:'Bearer '+held},redirect:'error',signal:AbortSignal.timeout(4000)});
      // 401 means the server had already forgotten it.
      if(!r.ok&&r.status!==401)throw Error();
    }catch{alert('Signed out on this device, but the server did not confirm it. A new server key signs every device out.');}
    location.reload();
  });
})();

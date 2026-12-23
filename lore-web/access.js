// Only the configured Lore origin receives a session. The session is remembered, the pairing key never.
(() => {
  const mobile=location.hostname==='tauri.localhost'||location.protocol==='tauri:';
  const address='lore.server_url.v1', slot='lore.session.v1';
  const request=window.fetch.bind(window);
  let base=mobile?(localStorage.getItem(address)||''):location.origin;
  let token='',prompt;
  const valid=s=>{
    try {
      const u=new URL(s);
      return u.protocol==='https:' && u.origin===s;
    } catch {return false;}
  };
  if(mobile&&!valid(base))base='';
  if(!mobile)localStorage.removeItem(address);
  function protectedUrl(input){
    const u=new URL(input instanceof Request?input.url:input,location.href);
    return u.origin===base&&u.pathname.startsWith('/api/');
  }
  window.fetch=async (input,opts={})=>{
    if(!protectedUrl(input))return request(input,opts);
    const headers=new Headers(opts.headers||input.headers);
    // No token after an offline start. The 401 below then asks for the key.
    if(token)headers.set('Authorization','Bearer '+token);
    const r=await request(input,{...opts,headers,redirect:'error',cache:'no-store'});
    if(r.status===401)unlock();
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
    if(token&&urls.get(this))this.setRequestHeader('Authorization','Bearer '+token);
    return send.apply(this,args);
  };
  function unlock(start){
    if(prompt)return;
    localStorage.removeItem(slot);
    const dialog=prompt=document.createElement('dialog');
    dialog.className='pair-server';
    dialog.innerHTML='<form><small>LORE · PRIVATE SERVER</small><h1>Connect to Lore</h1><label>Server address<input type="url" required placeholder="https://learn.example.org" autocomplete="off"></label><label>Server access key<input type="password" required autocomplete="off" spellcheck="false" placeholder="Paste your server key"></label><p>Use the key from your Lore installation. Only enter it on a server you trust.</p><button>Connect</button><p role="status"></p></form>';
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
        if(!r.ok)throw Error();
        const data=await r.json();
        if(!/^[0-9a-f]{64}$/.test(data.session))throw Error();
        base=host;
        if(mobile)localStorage.setItem(address,host);
        token=data.session;
        localStorage.setItem(slot,JSON.stringify({host,token}));
        dialog.close();dialog.remove();prompt=null;
        if(start)start();else location.reload();
      }catch{status.textContent='Connection failed. Check HTTPS, the server address and your private network.';}
      finally{button.disabled=false;}
    };
    document.body.append(dialog);dialog.showModal();
  }
  try{
    const cached=JSON.parse(localStorage.getItem(slot)||'null');
    if(cached?.host===base)token=cached.token;
  }catch{}
  // Ask while the app itself is still downloading, so the two waits overlap.
  const probe=base?request(base+'/api/openapi.json',{headers:token?{Authorization:'Bearer '+token}:{},redirect:'error',cache:'no-store',signal:AbortSignal.timeout(4000)}).then(r=>r.status,()=>0):0;
  window.loreBoot=async open=>{
    const start=()=>{document.getElementById('boot')?.remove();open();};
    const status=await probe;
    if(!base||status===401||(mobile&&!token))unlock(start);
    else start();
  };
  document.addEventListener('click',async e=>{
    if(!e.target.closest('[data-lock-server]'))return;
    // This device forgets the session first, whatever the server manages to do.
    const held=token;
    token='';
    localStorage.removeItem(slot);
    try{
      const r=await request(base+'/api/logout',{method:'POST',headers:{Authorization:'Bearer '+held},redirect:'error',signal:AbortSignal.timeout(4000)});
      // 401 means the server had already forgotten it.
      if(!r.ok&&r.status!==401)throw Error();
    }catch{alert('Signed out on this device, but the server did not confirm it. A new server key signs every device out.');}
    location.reload();
  });
})();

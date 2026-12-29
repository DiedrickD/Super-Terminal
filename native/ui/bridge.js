'use strict';
(() => {
  const channel=window.chrome.webview;
  const pending=new Map(), listeners=new Map();
  let seq=0;
  const post=(method,data,id=0)=>channel.postMessage({method,data,id});
  const call=(method,data)=>new Promise((resolve,reject)=>{
    const id=++seq;
    pending.set(id,{resolve,reject});
    post(method,data,id);
  });
  let ring;
  // Terminal output arrives in shared memory. Its first bytes tell the app which slots are in use.
  channel.addEventListener('sharedbufferreceived',e=>{
    ring=new Uint8Array(e.getBuffer());
    post('ring');
  });
  const bytes=({slot,at,size,text})=>{
    if(slot===undefined)return Uint8Array.fromBase64(text);
    const copy=ring.slice(at,at+size);
    Atomics.store(ring,slot,0);
    return copy;
  };
  channel.addEventListener('message',({data})=>{
    if (data.event==='output') data.value.bytes=bytes(data.value);
    if (data.event) {
      listeners.get(data.event)?.(data.value);
      return;
    }
    const p=pending.get(data.id);
    if(!p)return;
    pending.delete(data.id);
    if(data.error)p.reject(new Error(data.error));
    else p.resolve(data.value);
  });
  const desk={lightMode:true,listen:(name,fn)=>listeners.set(name,fn)};
  desk.terminalMemory=id=>call('terminalMemory',{id});
  desk.phone=action=>call('phone',action);
  desk.mobile=(action,data={})=>call('mobile',{action,...data});
  // A script with an address of its own is compiled once and then loaded from the code cache.
  const file=document.currentScript.dataset.terminal;
  desk.loadTerminal=()=>new Promise(resolve=>{
    const script=document.createElement('script');
    script.src=file;
    script.onload=()=>resolve(Boolean(window.Terminal&&window.FitAddon?.FitAddon));
    script.onerror=()=>resolve(false);
    document.head.append(script);
  });
  for(const name of ['state','work','history','choose','useFolder','mark','seen','later','storage','rename','configure','refresh','edit','login','cancel','remove','folder','addAccount','keyLogin','billing','usage','open','close','proof','proofFolder','proofPdf']){
    desk[name]=arg=>call(name,arg);
  }
  for(const name of ['mobileBoard','mobileLive','mobileDone','input','activity','attention','visible','ack','resize','ready','smokeResult'])desk[name]=arg=>post(name,arg);
  desk.copy=value=>{
    const fn=e=>{e.clipboardData.setData('text/plain',value);e.preventDefault()};
    document.addEventListener('copy',fn,{once:true});
    try{return document.execCommand('copy')}finally{document.removeEventListener('copy',fn)}
  };
  desk.paste=id=>call('paste',{id});
  desk.uuid=()=>{
    if(crypto.randomUUID)return crypto.randomUUID();
    const b=crypto.getRandomValues(new Uint8Array(16));
    b[6]=(b[6]&15)|64;
    b[8]=(b[8]&63)|128;
    return Array.from(b,(n,i)=>([4,6,8,10].includes(i)?'-':'')+n.toString(16).padStart(2,'0')).join('');
  };
  window.desktop=Object.freeze(desk);
  window.addEventListener('error',e=>post('uiError',{message:e.message,line:e.lineno}));
  window.addEventListener('unhandledrejection',e=>post('uiError',{message:String(e.reason)}));
})();

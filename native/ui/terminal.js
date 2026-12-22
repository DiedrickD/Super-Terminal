'use strict';
const stage=$('#stage');
const colors={
  background:'#0f1217',foreground:'#e6eaf0',cursor:'#8deac9',cursorAccent:'#10271b',
  black:'#23282c',brightBlack:'#878f99',red:'#fa9189',brightRed:'#ffaca2',
  green:'#9ce6af',brightGreen:'#b0efbd',yellow:'#e9c288',brightYellow:'#ffe1ab',
  blue:'#8ab6f2',brightBlue:'#afcafa',magenta:'#d6a1df',brightMagenta:'#e7b7ec',
  cyan:'#88d7d9',brightCyan:'#a9eced',white:'#e0e4e7',brightWhite:'#fafafa',
  selectionBackground:'#38564b',selectionInactiveBackground:'#293b37'
};
const isCodex=kind=>kind==='codex'||kind==='resume';
const tabName=kind=>kind==='shell'?'PowerShell':kind==='resume'?'Riwayat':'Codex';
const tabIcon=kind=>kind==='shell'?'terminal':kind==='resume'?'history':'square-terminal';
const modeName=t=>isCodex(t.kind)?(t.light?'hemat':'lengkap'):'';
let apiReady=false;
let runtime;
function ensureRuntime() {
  if (!runtime) {
    runtime=api.loadTerminal().then(loaded=>{
      if (!loaded || !window.Terminal || !window.FitAddon) throw new Error('Terminal gagal dimuat. Coba lagi.');
      return document.fonts.load('14px Jet').catch(()=>{}); // Consolas is the local fallback.
    }).catch(error=>{
      runtime=null;
      throw error;
    });
  }
  return runtime;
}
function fit(tab=selected()) {
  if(!tab || !tab.ready || tab.node.hidden || !tab.node.clientWidth) return;
  if(tab.term.options.fontSize!==fontSize) tab.term.options.fontSize=fontSize;
  tab.fit.fit();
}
new ResizeObserver(()=>fit()).observe(stage);
function zoom(n) {
  fontSize=n===0?14:Math.min(26,Math.max(10,fontSize+n));
  $('#zoom').textContent=fontSize;
  $('#grow').disabled=fontSize===26;
  $('#shrink').disabled=fontSize===10;
  fit();
}
function addShortcut(b,key) {
  const keys=el('span','keys');
  keys.setAttribute('aria-hidden','true');
  for(const k of ['Ctrl','Shift',key.toUpperCase()]) keys.append(el('kbd','',k));
  b.setAttribute('aria-keyshortcuts','Control+Shift+'+key.toUpperCase());
  b.append(keys);
}
function launchAction(name,icon,fn,caption,key) {
  const b=button('',icon,fn,key?'launch primary':'launch');
  const text=el('span','launch-text',name);
  text.append(el('small','',caption));
  b.append(text);
  if(key) addShortcut(b,key);
  else {
    const arrow=svg('arrow-right');
    arrow.className='trail';
    b.append(arrow);
  }
  return b;
}
addShortcut($('#shell'),'p');
hint($('#new'),'Buka Codex hemat (Ctrl+Shift+T)');
function showEmpty() {
  const empty=$('#empty');
  empty.hidden=!!selected();
  if(empty.hidden)return;
  const p=current(),pending=state.login?.id===p.id;
  const choices=$('#empty-buttons');
  const key=JSON.stringify([p.id,p.name,p.status,pending,p.removing]);
  if(choices.dataset.key===key)return;
  choices.dataset.key=key;
  choices.replaceChildren();
  empty.dataset.status=p.status;
  $('#shell-buttons').hidden=pending||!!p.removing;
  let desc;
  if(p.removing) {
    desc='Mengeluarkan akun…';
  } else if(pending) {
    desc='Selesaikan login ChatGPT di browser.';
    choices.append(button('Lihat login','log-in',waiting,'btn primary'));
  } else if(p.status==='ready') {
    desc='Profil Codex · '+p.name;
    choices.append(
      launchAction('Codex hemat','square-terminal',()=>openTab('codex'),'Tanpa server MCP lokal opsional','t'),
      launchAction('Codex lengkap','terminal',()=>openTab('codex',false),'Semua alat sesuai konfigurasi Codex'),
      launchAction('Riwayat Codex','history',()=>openTab('resume'),'Lanjutkan percakapan dalam mode hemat')
    );
  } else if(p.status==='checking') {
    desc='Memeriksa akun Codex…';
  } else if(p.status==='offline') {
    desc='Akun belum terbaca. Periksa koneksi lalu coba lagi.';
    choices.append(button('Cek ulang Codex','refresh-cw',()=>api.refresh(p.id)));
  } else if(p.status==='other') {
    desc='Codex membutuhkan akun ChatGPT Plus.';
    choices.append(button('Tambah akun ChatGPT Plus','plus',()=>login()));
  } else {
    desc='Masuk dengan ChatGPT Plus untuk memakai Codex.';
    choices.append(button('Masuk ke Codex','log-in',()=>login(p),'btn primary'));
  }
  $('#empty-title').textContent=pending?'Selesaikan login':'Terminal baru';
  $('#empty-note').textContent=desc;
  $('#empty-note').title=desc;
}
function drawTabs() {
  const tab=selected(),labelCounts={};
  const strip=$('#tabs');
  strip.replaceChildren();
  for (const item of panes.values()) {
    item.node.hidden=item!==tab;
    if (item.profile!==state.active) continue;
    const label=[tabName(item.kind),modeName(item)].filter(Boolean).join(' ');
    const count=labelCounts[label]=(labelCounts[label]||0)+1;
    const title=label+(count>1?' '+count:'')+(item.exited?' · selesai':'');
    const wrap=el('div','tab'+(item===tab?' on':''));
    const b=button('',tabIcon(item.kind),()=>selectTab(item),'tab-name');
    b.setAttribute('aria-pressed',String(item===tab));
    b.title=title+' · '+item.dir;
    b.append(el('span','',title));
    wrap.append(b,hint(button('','x',()=>closeTab(item),'icon'),'Tutup '+title));
    strip.append(wrap);
  }
  strip.querySelector('.on')?.scrollIntoView({block:'nearest',inline:'nearest'});
  showEmpty();
  drawStatus();
  fit(tab);
}
function selectTab(t) {
  if(!panes.has(t.id)||t.profile!==state.active)return;
  lastTab.set(t.profile,t.id);
  drawTabs();
  focusTerminal();
}
function dispose(t) {
  if(!panes.has(t.id))return;
  panes.delete(t.id);
  t.term.dispose();
  t.node.remove();
  if (lastTab.get(t.profile)===t.id) {
    const other=forProfile(t.profile).at(-1);
    if(other) lastTab.set(t.profile,other.id);
    else lastTab.delete(t.profile);
  }
  drawTabs();drawAccounts();focusTerminal();
}
async function closeTab(t) {
  if(!t||!panes.has(t.id))return;
  if(t.exited)return dispose(t);
  if(t.opening){await api.close(t.id);if(panes.has(t.id))dispose(t);return;}
  const body=modal('Tutup tab '+tabName(t.kind)+'?',{
    key:'close',ok:'Tutup tab',negative:true,
    submit:async()=>{await api.close(t.id);dispose(t);}
  });
  paragraph(body,'Proses yang berjalan di tab ini akan berhenti. Sesi akun tetap tersimpan.');
}
async function openTab(kind,light=isCodex(kind)) {
  const p=current();
  if (!p || p.removing || state.login?.id===p.id) return notice('Profil sedang diubah.');
  if (isCodex(kind) && p.status!=='ready') return notice('Pilih akun Plus yang sudah masuk.');
  const folder=state.folder;
  await ensureRuntime();
  if (p.id!==state.active || folder!==state.folder || current().removing || state.login?.id===p.id) {
    return notice('Profil atau folder berubah. Buka kembali terminal.');
  }
  const node=el('div','pane');
  const term=new Terminal({
    fontFamily:getComputedStyle(document.documentElement).getPropertyValue('--mono').trim(),fontSize,lineHeight:1.2,fontWeight:400,fontWeightBold:650,
    cursorStyle:'bar',cursorWidth:2,cursorBlink:false,theme:colors,
    scrollback:6000,allowTransparency:false,allowProposedApi:false,
    windowsPty:{backend:'conpty',buildNumber:22621},minimumContrastRatio:3,
    screenReaderMode:false,scrollOnUserInput:true,scrollOnEraseInDisplay:true
  });
  const t={id:api.uuid(),profile:p.id,dir:state.folder,kind,light,node,term,opening:true,fit:new FitAddon.FitAddon()};
  term.loadAddon(t.fit);
  if(light)node.dataset.opening='';
  panes.set(t.id,t);
  stage.append(node);
  selectTab(t);
  try {
    term.open(node);
    t.ready=true;
    fit(t);
    term.onData(chunk=>{ if(!t.exited && t===selected())api.input({id:t.id,chunk}); });
    term.onResize(({cols,rows})=>{if(!t.exited && t===selected()) api.resize({id:t.id,cols,rows});});
    term.attachCustomKeyEventHandler(e=>{
      if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(e.key)) return false;
      if (e.ctrlKey && (['Tab','-','=','+','0'].includes(e.key) ||
        (e.shiftKey && ['t','p','l','b','w','c','v'].includes(e.key.toLowerCase()))))return false;
      return e.key!=='F1';
    });
    node.addEventListener('contextmenu',e=>{
      e.preventDefault();
      if (term.hasSelection()) copySelected();
      else pasteSelected();
    });
    t.dir=await api.open({id:t.id,profile:t.profile,kind,light,cols:term.cols,rows:term.rows});
    if(!panes.has(t.id))return;
    t.opening=false;
    delete node.dataset.opening;
    api.resize({id:t.id,cols:term.cols,rows:term.rows});
    if(t===selected()) {fit(t);focusTerminal();}
    drawStatus();
  } catch(error) {
    dispose(t);
    throw error;
  }
}
function copySelected() {
  const t=selected();
  if(t?.term.hasSelection()) {api.copy(t.term.getSelection());t.term.clearSelection();notice('Teks disalin.');}
  else notice('Pilih teks di terminal terlebih dahulu.');
}
async function pasteSelected() {
  const tab=selected();
  if(!tab||tab.exited)return;
  focusTerminal();
  try{
    const value=await api.paste(tab.id);
    if(tab===selected()&&!tab.exited)tab.term.paste(value);
  }catch(e){notice(e.message)}
}
function cycle() {
  const list=forProfile(state.active);
  if (list.length) selectTab(list[(list.indexOf(selected())+1)%list.length]);
}
function toggleSide() {
  const collapsed=document.body.classList.toggle('collapse');
  $('#sidebar').setAttribute('aria-expanded',String(!collapsed));
  fit();focusTerminal();
}
function onState(next) {
  const changed=!state || next.active!==state.active;
  const hasLogin=state?.login;
  state=next;
  if (!apiReady)return;
  if (!hasLogin && state.login) waiting();
  else if(!state.login && dialogKey==='waiting') dialog.close();
  drawAccounts();
  if(changed) {
    drawTabs();focusTerminal();
    $('.profile.selected')?.scrollIntoView({block:'nearest'});
  } else {showEmpty();drawStatus();}
}
api.listen('output',({id,bytes})=>{
  const t=panes.get(id);
  if(!t)return;
  const binary=atob(bytes);
  const buf=new Uint8Array(binary.length);
  for(let i=0;i<buf.length;i++)buf[i]=binary.charCodeAt(i);
  t.term.write(buf,()=>api.ack({id}));
});
api.listen('exit',({id,exitCode})=>{
  const t=panes.get(id);
  if(!t)return;
  t.exited=true;
  t.term.writeln('\r\n\x1b[90mSesi selesai (kode '+(exitCode??0)+'). Klik + untuk memulai sesi baru.\x1b[0m');
  drawTabs();drawAccounts();
});
api.listen('notice',notice);
api.listen('state',onState);
$('#guide').onclick=help;
$('#compare').onclick=compare;
$('#access').onclick=permission;
$('#billing').onclick=()=>links('billing');
$('#usage').onclick=()=>links('usage');
$('#sidebar').onclick=toggleSide;
$('#add').onclick=()=>login();
$('#refresh').onclick=fire(()=>api.refresh());
$('#shrink').onclick=()=>zoom(-1);
$('#grow').onclick=()=>zoom(1);
$('#zoom').onclick=()=>zoom(0);
$('#folder').onclick=fire(async()=>{
  if(await api.folder()) await openTab(current().status==='ready'?'codex':'shell');
});
$('#new').onclick=fire(()=>openTab('codex'));
$('#menu').onclick=()=>popup($('#menu'),[
  current().status==='ready' && ['Codex hemat','square-terminal',()=>openTab('codex')],
  current().status==='ready' && ['Codex lengkap','terminal',()=>openTab('codex',false)],
  current().status==='ready' && ['Riwayat · hemat','history',()=>openTab('resume')],
  current().status==='ready' && ['Riwayat · lengkap','history',()=>openTab('resume',false)],
  ['PowerShell','terminal',()=>openTab('shell'),current().status==='ready'?'group-start':''],
  ['Pilih folder baru','folder-open',()=>$('#folder').click()]
]);
$('#shell').onclick=fire(()=>openTab('shell'));
document.addEventListener('keydown',e=>{
  if (dialog.open || !apiReady || e.isComposing)return;
  const key=e.key.toLowerCase();
  const run=fn=>{e.preventDefault();e.stopPropagation();fire(fn)();};
  if (key==='escape'&&!pop.hidden) return run(()=>{pop.hidden=true;focusTerminal();});
  if (key==='f1')return run(help);
  if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(key)) {
    const p=state.profiles[Number(key)-1];
    if(p)return run(()=>switchTo(p.id));
  }
  if(!e.ctrlKey || e.altKey)return;
  if (key==='tab') return run(cycle);
  if(['=','+','-','0'].includes(key))return run(()=>zoom(key==='-'?-1:key==='0'?0:1));
  if (!e.shiftKey)return;
  const handler={t:()=>openTab('codex'),p:()=>openTab('shell'),b:toggleSide,l:compare,
    c:copySelected,v:pasteSelected,w:()=>closeTab(selected())}[key];
  if(handler)run(handler);
},true);
(async()=>{
  const init=await api.state();
  edge=init.edge;
  apiReady=true;
  const data=state||init.state;
  state=null;
  onState(data);
  api.ready();
  if(init.smoke)window.runSmokeTest();
})().catch(e=>{
  $('#empty-title').textContent='Aplikasi belum siap';
  $('#empty-note').textContent=e.message;
  api.ready();
  window.chrome.webview.postMessage({method:'uiError',data:{message:e.message}});
});

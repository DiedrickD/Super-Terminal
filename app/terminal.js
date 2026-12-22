'use strict';
const stage=$('#stage');
const colors={
  background:'#111315',foreground:'#e3e7e9',cursor:'#a0efba',cursorAccent:'#10271b',
  black:'#23282c',brightBlack:'#878f99',red:'#fa9189',brightRed:'#ffaca2',
  green:'#9ce6af',brightGreen:'#b0efbd',yellow:'#e9c288',brightYellow:'#ffe1ab',
  blue:'#8ab6f2',brightBlue:'#afcafa',magenta:'#d6a1df',brightMagenta:'#e7b7ec',
  cyan:'#88d7d9',brightCyan:'#a9eced',white:'#e0e4e7',brightWhite:'#fafafa',
  selectionBackground:'#38564b',selectionInactiveBackground:'#293b37'
};
const tabName=kind=>kind==='shell'?'PowerShell':kind==='resume'?'Riwayat':'Codex';
let apiReady=false;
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
function showEmpty() {
  const p=current();
  $('#empty').hidden=!!selected();
  if (selected()) return;
  let title,desc;
  const choices=$('#empty-buttons');
  choices.replaceChildren();
  if (p.status==='checking') {
    title='Memeriksa akun…';desc='Menghubungkan ke Codex di komputer ini.';
  } else if (state.login?.id===p.id) {
    title='Selesaikan login';desc='Lanjutkan di browser untuk memakai akun ini.';
    choices.append(button('Lihat login','log-in',waiting,'btn primary'));
  } else if (p.status==='ready') {
    title='Buka terminal';desc='Gunakan akun '+p.name+' di folder '+state.folder+'.';
    choices.append(button('Buka Codex','square-terminal',()=>openTab('codex'),'btn primary'));
    choices.append(button('Riwayat','history',()=>openTab('resume')));
  } else if (p.status==='other') {
    title='Gunakan akun Plus';desc='Versi ini mendukung akun ChatGPT Plus.';
    choices.append(button('Tambah akun','plus',()=>login(),'btn primary'));
  } else if (p.status==='offline') {
    title='Akun belum terbaca';desc='Periksa koneksi lalu ulangi pengecekan.';
    choices.append(button('Coba lagi','refresh-cw',()=>api.refresh(p.id),'btn primary'));
  } else {
    title='Masuk dengan ChatGPT Plus';desc='Login satu kali untuk mulai menggunakan Codex di profil ini.';
    choices.append(button('Masuk','log-in',()=>login(p),'btn primary'));
  }
  $('#empty-title').textContent=title;
  $('#empty-note').textContent=desc;
  if (p.status!=='checking') choices.append(button('PowerShell','terminal',()=>openTab('shell')));
}
function drawTabs() {
  const tab=selected(),labelCounts={};
  const strip=$('#tabs');
  strip.replaceChildren();
  for (const item of panes.values()) {
    item.node.hidden=item!==tab;
    if (item.profile!==state.active) continue;
    const count=labelCounts[item.kind]=(labelCounts[item.kind]||0)+1;
    const title=tabName(item.kind)+(count>1?' '+count:'')+(item.exited?' · selesai':'');
    const wrap=el('div','tab'+(item===tab?' on':''));
    const b=button('',item.kind==='resume'?'history':item.kind==='shell'?'terminal':'square-terminal',()=>selectTab(item),'tab-name');
    b.setAttribute('aria-pressed',String(item===tab));
    b.title=title+' · '+item.dir;
    b.append(el('span','',title));
    wrap.append(b,hint(button('','x',()=>closeTab(item),'icon'),'Tutup '+title));
    strip.append(wrap);
  }
  strip.querySelector('.on')?.scrollIntoView({block:'nearest',inline:'nearest'});
  $('#new').disabled=current().status!=='ready';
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
function closeTab(t) {
  if(!t||!panes.has(t.id))return;
  if(t.exited)return dispose(t);
  const body=modal('Tutup tab '+tabName(t.kind)+'?',{
    key:'close',ok:'Tutup tab',negative:true,
    submit:async()=>{await api.close(t.id);dispose(t);}
  });
  paragraph(body,'Proses yang berjalan di tab ini akan berhenti. Sesi akun tetap tersimpan.');
}
async function openTab(kind) {
  const p=current();
  if (!p || (kind!=='shell' && p.status!=='ready')) return notice('Pilih akun Plus yang sudah masuk.');
  const node=el('div','pane');
  const term=new Terminal({
    fontFamily:getComputedStyle(document.documentElement).getPropertyValue('--mono').trim(),fontSize,lineHeight:1.2,fontWeight:400,fontWeightBold:650,
    cursorStyle:'bar',cursorWidth:2,cursorBlink:true,theme:colors,
    scrollback:6000,allowTransparency:false,allowProposedApi:false,
    windowsPty:{backend:'conpty',buildNumber:22621},minimumContrastRatio:3,
    screenReaderMode:false,scrollOnUserInput:true,scrollOnEraseInDisplay:true
  });
  const t={id:crypto.randomUUID(),profile:p.id,dir:state.folder,kind,node,term,fit:new FitAddon.FitAddon()};
  term.loadAddon(t.fit);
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
    t.dir=await api.open({id:t.id,profile:t.profile,kind,cols:term.cols,rows:term.rows});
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
function pasteSelected() {
  if(!selected()||selected().exited)return;
  focusTerminal();
  api.paste();
}
function cycle() {
  const list=forProfile(state.active);
  if (list.length) selectTab(list[(list.indexOf(selected())+1)%list.length]);
}
function toggleSide() {document.body.classList.toggle('collapse');fit();focusTerminal();}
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
  } else {showEmpty();drawStatus();$('#new').disabled=current().status!=='ready';}
  if (current().status==='ready' && !started.has(state.active) && state.login?.id!==state.active) {
    started.add(state.active);
    if (!forProfile(state.active).length) fire(openTab)('codex');
  }
}
api.listen('output',({id,chunk})=>panes.get(id)?.term.write(chunk));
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
$('#folder').onclick=fire(async()=>{
  if(await api.folder())await openTab(current().status==='ready'?'codex':'shell');
});
$('#shrink').onclick=()=>zoom(-1);
$('#grow').onclick=()=>zoom(1);
$('#zoom').onclick=()=>zoom(0);
$('#shell').onclick=fire(()=>openTab('shell'));
$('#new').onclick=fire(()=>openTab('codex'));
$('#menu').onclick=()=>popup($('#menu'),[
  current().status==='ready' && ['Codex baru','square-terminal',()=>openTab('codex')],
  current().status==='ready' && ['Lanjutkan riwayat','history',()=>openTab('resume')],
  ['PowerShell','terminal',()=>openTab('shell')],
  ['Pilih folder baru','folder-open',()=>$('#folder').click()]
]);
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
  const [init]=await Promise.all([api.state(),document.fonts.load('14px Jet'),document.fonts.load('13px Inter')]);
  edge=init.edge;
  $('#version').textContent='Codex '+init.version;
  apiReady=true;
  const data=state||init.state;
  state=null;
  onState(data);
})().catch(e=>{
  $('#empty-title').textContent='Aplikasi belum siap';
  $('#empty-note').textContent=e.message;
});

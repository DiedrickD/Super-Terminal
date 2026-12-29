'use strict';
const stage=$('#stage');
const colors={
  background:'#0f0f10',foreground:'#e4e4e6',cursor:'#ededee',cursorAccent:'#0f0f10',
  black:'#28282b',brightBlack:'#88888e',red:'#e88b82',brightRed:'#f5a79f',
  green:'#a3c9a0',brightGreen:'#bcdcb8',yellow:'#dcbd86',brightYellow:'#edd3a4',
  blue:'#95b3d9',brightBlue:'#b3cbea',magenta:'#c4a5cc',brightMagenta:'#d8bfdf',
  cyan:'#96c4c6',brightCyan:'#b4dadb',white:'#d8d8db',brightWhite:'#fafafa',
  selectionBackground:'#45454b',selectionInactiveBackground:'#303034'
};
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
  if(!tab?.ready || tab.node.hidden) return;
  const width=tab.node.clientWidth,height=tab.node.clientHeight;
  if(!width||!height)return;
  // WebGL rounds cell widths to device pixels. Fit with the renderer that will
  // draw the first frame, before sending the grid size to ConPTY.
  useGpu(tab);
  const size=[width,height,fontSize,devicePixelRatio].join('/');
  if(tab.fitted===size)return;
  if(tab.term.options.fontSize!==fontSize) tab.term.options.fontSize=fontSize;
  tab.fit.fit();
  tab.fitted=size;
}
new ResizeObserver(()=>fit()).observe(stage);
// Keep one GPU renderer, including during a brief visit to the work list.
let gpuTimer,gpuTab;
function dropGpu() {
  const old=gpuTab;
  if(!old)return;
  gpuTab=null;
  old.fitted=null;
  old.gpu.dispose();
  old.gpu=null;
}
function useGpu(t) {
  clearTimeout(gpuTimer);
  if(gpuTab===t)return;
  dropGpu();
  if(t.noGpu||!window.WebglAddon)return;
  try {
    const addon=new WebglAddon.WebglAddon();
    addon.onContextLoss(()=>{
      if(t.gpu!==addon)return;
      t.noGpu=true;
      dropGpu();
      fit(t);
    });
    t.term.loadAddon(addon);
    t.gpu=addon;
    gpuTab=t;
    t.fitted=null;
  } catch {t.noGpu=true;}
}
function zoom(n) {
  fontSize=n===0?14:Math.min(26,Math.max(10,fontSize+n));
  fit();
}
const isLogin=t=>t.kind.includes('-login');
function tabTitle(t) {
  if(t.kind==='shell')return 'PowerShell';
  if(isLogin(t))return 'Masuk ke '+providers[t.provider].name;
  return rowOf(t.session)?.title||t.name||'Percakapan baru';
}
function tabStanding(t) {
  if(t.exited)return t.activity==='error'?['need','Berhenti karena error']:['idle','Sudah berhenti'];
  if(t.opening)return ['run','Membuka…'];
  if(t.kind==='shell'||isLogin(t))return ['idle',isLogin(t)?'Ikuti petunjuk di terminal':'Terbuka'];
  const r=rowOf(t.session);
  if(r&&(t.activity!=='open'||t.provider==='antigravity')) {
    const [kind,label]=standing(r);
    if(t.activity!=='open'||kind==='run')return [kind,{recent:'Selesai',later:'Lanjut nanti',stop:'Dihentikan'}[kind]||label];
  }
  if(t.activity==='running')return t.why?['need',t.why]:['run','Sedang berjalan'];
  if(t.activity==='waiting'||t.why)return ['need',t.why||'Menunggu jawabanmu'];
  if(t.activity==='error')return ['need',t.why||'Berhenti karena error'];
  if(t.activity==='done')return t.read?['idle','Selesai menjawab']:['new','Baru selesai menjawab'];
  return ['idle','Siap'];
}
function durationText(ms) {
  const sec=Math.max(0,Math.floor(ms/1000)),pad=n=>String(n).padStart(2,'0');
  return (sec>=3600?Math.floor(sec/3600)+':':'')+pad(Math.floor(sec/60)%60)+':'+pad(sec%60);
}
function ramSize(bytes) {
  return bytes>=1e9?(bytes/1e9).toLocaleString('id-ID',{maximumFractionDigits:2})+' GB':
    bytes<1e6?'<1 MB':Math.round(bytes/1e6)+' MB';
}
// The clock updates only text nodes. Memory reads are three independent,
// one-shot samples per terminal, plus explicit refreshes from the header.
const memorySchedule=[3000,30000,120000];
let clockTimer;
function tickTabs() {
  if(document.hidden)return;
  const now=Date.now();
  for(const t of panes.values()) {
    // Only work in progress has a moving clock. A finished turn keeps its final time.
    if(t.exited||t.opening||!t.runAt)continue;
    const duration=durationText(now-t.runAt);
    if(t.timer)t.timer.textContent=duration;
    if(t.turnClock&&view==='terminal'&&t===selected())t.turnClock.textContent=duration;
  }
}
/** Start, pause or finish the clock of a turn. Waiting for the user does not count as work. */
function setClock(t,running) {
  // A failed turn also has a reason, but it is over.
  const paused=t.activity==='waiting'||t.activity==='running'&&!!t.why;
  if(running) {
    if(!t.runAt&&!t.paused)t.began=Date.now();
    t.runAt??=Date.now()-(t.paused||0);
    t.paused=0;
    return;
  }
  if(t.runAt) {
    t.ran=Date.now()-t.runAt;
    t.paused=paused?t.ran:0;
    t.runAt=null;
    if(!t.exited)readMemory(t).catch(()=>{});
  } else if(!paused)t.paused=0;
}
async function readMemory(t) {
  if(t.reading||t.exited||!panes.has(t.id))return;
  t.reading=true;
  try {
    const sample=await api.terminalMemory(t.id);
    if(t.exited||!panes.has(t.id))return;
    t.memory=sample;
    const size=sample?.bytes?ramSize(sample.bytes):'—';
    const note=(sample?.bytes?'RAM privat '+sample.processes+' proses, diukur pukul '+clock(sample.at)+' WIB.':'RAM belum terbaca.')+' Klik untuk ukur ulang.';
    t.ram.textContent='RAM '+size;
    hint(t.ram,note);
    t.sideRam.textContent=size;
    const written=sample?.written!=null;
    t.ssd.textContent='SSD '+(written?ramSize(sample.written):'—');
    hint(t.ssd,(written?'Ditulis '+ramSize(sample.written)+', dibaca '+ramSize(sample.read)+' sejak terminal dibuka, termasuk proses yang sudah selesai. Data antarproses ikut terhitung, jadi angka ini batas atas.':'Pemakaian SSD belum terbaca.')+' Klik untuk ukur ulang.');
    t.sideRam.title=(sample?.bytes?'RAM privat diukur pukul '+clock(sample.at)+' WIB':'RAM belum terbaca')+(written?' · SSD ditulis '+ramSize(sample.written):'');
  } finally {t.reading=false;}
}
function stopSamples(t) {
  t.samples?.forEach(clearTimeout);
  t.samples=null;
}
/** Sidebar, badge and terminal header all use the same state. */
function drawSide() {
  const tabs=[...panes.values()],box=$('#terminals');
  for(const t of tabs)setClock(t,tabStanding(t)[0]==='run'&&!t.opening&&!t.exited);
  if(tabs.some(t=>t.runAt))clockTimer??=setInterval(tickTabs,1000);
  else {clearInterval(clockTimer);clockTimer=null;}
  $('#no-terminals').hidden=tabs.length>0;
  for(const [i,t] of tabs.entries()) {
    const [kind,label]=tabStanding(t),title=tabTitle(t),owner=account(t.profile)?accountName(account(t.profile)):'';
    if(!t.header) {
      t.header=el('div','term');
      t.sideRam=el('data','side-ram');
      const measure=async()=>{
        await readMemory(t);
        if(selected()===t&&[t.ram,t.ssd].includes(document.activeElement))focusTerminal();
      };
      t.ram=button('Ukur RAM','',measure,'link ram');
      t.ssd=button('SSD —','',measure,'link ram ssd');
      t.age=el('time','age','Dibuka '+clock(t.started));
      t.header.append(button('','',()=>showTab(t),'pick'),button('','x',()=>closeTab(t),'icon'));
    }
    const on=view==='terminal'&&t.id===activeTab;
    const running=kind==='run'&&!t.opening;
    const key=[kind,label,title,on,owner,t.exited,t.opening,t.ran].join('|');
    if(t.headerKey!==key) {
      t.headerKey=key;
      t.header.className='term '+kind+(on?' on':'');
      const b=t.header.firstElementChild;
      const info=two(title),line=info.lastElementChild;
      t.timer=null;
      if(t.exited||t.opening)line.textContent=label+' · '+owner;
      else {
        t.timer=running||t.ran?el('time','',durationText(running?Date.now()-t.runAt:t.ran)):null;
        if(t.timer)t.timer.title=running?'Durasi kerja sejak status berjalan':'Lama kerja terakhir';
        line.append(el('span','status',running?'Jalan':label),...(t.timer?[t.timer]:[]),el('span','owner',owner),t.sideRam);
      }
      b.replaceChildren(mark(kind),info);
      b.setAttribute('aria-current',String(on));
      b.title=title+' · '+label+' · '+t.dir;
      hint(t.header.lastElementChild,'Tutup '+title);
    }
    if(box.children[i]!==t.header)box.insertBefore(t.header,box.children[i]||null);
  }
  while(box.childElementCount>tabs.length)box.lastElementChild.remove();
  space.stars=tabs.filter(t=>!t.exited).map(t=>tabStanding(t)[0]);
  const count=accountAlerts().length+tabs.filter(t=>tabStanding(t)[0]==='need').length+work.rows.filter(r=>!tabOf(r.key)&&!crashOf(r.key)&&standing(r)[0]==='need').length;
  const stuck=blocked().length,jam=$('#home .stuck');
  jam.hidden=!stuck;
  jam.textContent=stuck;
  jam.title=stuck+' pekerjaan terblokir';
  const badge=$('#home .badge:not(.stuck)');
  badge.hidden=!count;
  badge.textContent=count;
  badge.title=count+' hal butuh kamu (Ctrl+Shift+J)';
  $('#home').setAttribute('aria-current',String(view==='home'));
  drawBar();
  tickTabs();
  phoneSoon();
}
function drawBar() {
  const t=view==='terminal'&&selected(),bar=$('#term-bar');
  if(!t)return;
  const [kind,label]=tabStanding(t),r=rowOf(t.session),p=account(t.profile);
  const sub=[label,r&&named(r),t.kind!=='shell'&&p&&accountName(p),t.model,shortPath(t.dir),!t.runAt&&t.ran&&'bekerja '+durationText(t.ran),proofLabel(t)].filter(Boolean).join(' · ');
  const key=[t.id,tabTitle(t),kind,sub,!!r,r?.later,t.exited,t.opening].join('|');
  if(bar.dataset.key===key)return;
  bar.dataset.key=key;
  const text=two(tabTitle(t),sub);
  t.turnClock=null;
  if(t.runAt) {
    t.turnClock=el('time');
    text.lastElementChild.replaceChildren(label+' ',t.turnClock,sub.slice(label.length));
  }
  text.title=t.dir;
  bar.replaceChildren(mark(kind),text,...(!t.exited&&!t.opening?[t.age,t.ram,t.ssd]:[]),...(r&&!t.exited&&kind!=='run'?[laterButton(r)]:[]),...(r?[button('Lihat rekap','',()=>{showHome();pick(r.key);},'link')]:[]),...(r&&!t.exited?[swap(t,r)]:[]),
    hint(button('','x',()=>closeTab(t),'icon'),'Tutup terminal (Ctrl+Shift+W)'));
}
function show(next) {
  view=next;
  document.body.dataset.view=next;
  $('#work').hidden=next!=='home';
  $('#terminal').hidden=next!=='terminal';
  $('#journal').hidden=next!=='journal';
  $('#log').setAttribute('aria-current',String(next==='journal'));
  for(const t of panes.values())t.node.hidden=next!=='terminal'||t.id!==activeTab;
  api.visible(next==='terminal'?activeTab:'');
  if(next!=='terminal') {
    clearTimeout(gpuTimer);
    gpuTimer=setTimeout(dropGpu,3000);
  }
  if(next==='home')drawWork();else drawSide();
  if(next==='journal')fire(drawJournal)();
}
function showHome() {show('home');}
function showTab(t) {
  if(!panes.has(t.id))return;
  activeTab=t.id;
  t.seen=Date.now();
  if(!t.read&&t.activity==='done')saw(t.session,true);
  t.read=true;
  if(t.kind!=='shell'&&!isLogin(t))choose(t.profile);
  show('terminal');
  // Letters first drawn while hidden were measured as zero wide.
  if(t.ready&&!t.gpu)t.term._core?._renderService?.handleDevicePixelRatioChange?.();
  fit(t);
  focusTerminal();
  t.header?.scrollIntoView({block:'nearest'});
  $('.acct.on')?.scrollIntoView({block:'nearest'});
}
function activityChanged(t) {
  if(t.why!==t.screen)t.screen='';
  t.read=view==='terminal'&&t.id===activeTab&&document.hasFocus();
  if(t.read&&t.activity==='done')saw(t.session,true);
  api.activity({id:t.id,state:t.activity,why:t.why||''});
  drawWork();
  if((view!=='terminal'||t.id!==activeTab)&&document.hasFocus()&&['waiting','error'].includes(t.activity))
    notice(tabTitle(t)+': '+tabStanding(t)[1].toLowerCase()+'.',button('Buka','',()=>showTab(t),'btn'));
}
function dispose(t) {
  if(!panes.has(t.id))return;
  stopSamples(t);
  if(t.session)closed.set(t.session,Date.now());
  const ids=[...panes.keys()],i=ids.indexOf(t.id);
  if(gpuTab===t)dropGpu();
  panes.delete(t.id);
  t.term.dispose();
  t.node.remove();
  t.header?.remove();
  if(activeTab!==t.id)return drawWork();
  const next=panes.get(ids[i+1]||ids[i-1]);
  activeTab='';
  if(next&&view==='terminal')showTab(next);
  else showHome();
}
async function closeTab(t) {
  if(!t||!panes.has(t.id))return;
  if(t.exited)return dispose(t);
  const [kind]=tabStanding(t);
  if(t.opening||kind!=='run'&&t.activity!=='running'&&t.kind!=='shell'&&!isLogin(t)){await api.close(t.id);return dispose(t);}
  const body=modal('Hentikan dan tutup?',{key:'close',ok:'Hentikan dan tutup',negative:true,
    submit:async()=>{await api.close(t.id);dispose(t);}});
  paragraph(body,t.kind==='shell'?'Perintah yang masih berjalan di PowerShell ini akan berhenti.':
    isLogin(t)?'Proses masuk akun akan dibatalkan.':'Agen masih bekerja. Percakapannya tetap tersimpan dan bisa dilanjutkan nanti.');
}
/** Continue the same work with another account: position, prompts and folder state go along. */
function swap(t,r) {
  const b=button('Pindah akun','chevron-down',()=>{
    if(t.activity==='running'||tabStanding(t)[0]==='run')return notice('Tunggu agen selesai, atau tekan Esc di terminal untuk menghentikannya dulu.');
    if(!usable().some(p=>p.id!==t.profile))return notice('Belum ada akun lain yang masuk.',button('Tambah akun','',()=>login(),'btn'));
    popup(b,usable().filter(p=>p.id!==t.profile).sort((a,b)=>!!a.limits?.blocked-!!b.limits?.blocked).map(p=>[accountName(p)+(p.limits?.blocked?' · dibatasi':p.limits?.five?' · '+percent(p.limits.five):''),providers[p.provider].icon,
      ()=>openTab({kind:'agent',account:p.id,model:modelOf(p.id),session:r.key,name:r.title})]));
  },'link');
  b.title='Lanjutkan pekerjaan ini dengan akun lain';
  return b;
}
async function openTab(options) {
  // A second click while the first is still opening must not start another agent.
  const once=options.session||[options.kind,options.account,options.folder].join('|');
  if(starting.has(once))return;
  starting.add(once);
  // Without a conversation only a double click is stopped, not a second terminal.
  if(!options.session)setTimeout(()=>starting.delete(once),500);
  try {await launch(options);}
  finally {if(options.session)starting.delete(once);}
}
async function launch(options) {
  const {kind,account:id,model='',session,folder,name,unblocked=false,restarted=false,proof=false,pdf=false,say='',quiet=false}=options;
  const p=account(id);
  if(!p||p.removing||state.login?.id===p.id)throw new Error('Akun ini sedang masuk atau keluar. Tunggu sebentar, lalu coba lagi.');
  await ensureRuntime();
  const node=el('div','pane');
  const term=new Terminal({
    fontFamily:getComputedStyle(document.documentElement).getPropertyValue('--mono').trim(),fontSize,lineHeight:1.2,fontWeight:400,fontWeightBold:650,
    cursorStyle:'bar',cursorWidth:2,cursorBlink:false,theme:colors,
    scrollback:6000,allowTransparency:false,allowProposedApi:true,
    windowsPty:{backend:'conpty',buildNumber:22621},minimumContrastRatio:3,
    screenReaderMode:false,scrollOnUserInput:true,scrollOnEraseInDisplay:true
  });
  const t={id:api.uuid(),profile:p.id,provider:p.provider,session,name,model,dir:folder||rowOf(session)?.folder||state.folder,kind,node,term,
    activity:'open',started:Date.now(),seen:Date.now(),options,opening:true,fit:new FitAddon.FitAddon()};
  term.loadAddon(t.fit);
  // Emoji take two cells, as the agents and the console host count them.
  if(window.UnicodeGraphemesAddon)term.loadAddon(new UnicodeGraphemesAddon.UnicodeGraphemesAddon());
  t.loading=el('div','loading');
  t.loading.append(el('div','sky'),'Membuka '+(kind==='shell'?'PowerShell':providers[p.provider].name)+'…');
  panes.set(t.id,t);
  stage.append(node);
  node.append(t.loading);
  // Opened from a phone: whoever is at the PC keeps their screen.
  if(quiet)node.hidden=true;
  else {
    showTab(t);
    space.show(t.loading.firstElementChild);
  }
  try {
    term.open(node);
    watchActivity(t,activityChanged);
    t.ready=true;
    fit(t);
    term.onData(chunk=>{
      // Replies to the agent's own questions must arrive from hidden terminals too.
      if(t.exited)return;
      api.input({id:t.id,chunk});
      // Claude reports a permission prompt but not its answer.
      if(chunk.includes('\r'))t.told='';
      if(t.provider==='claude' && t.activity==='waiting' && !t.why?.startsWith('Jawab') && /^[\r1-9yn]/.test(chunk)) {t.why='';t.activity='running';activityChanged(t);}
      // Claude does not report that Esc stopped it.
      if(t.provider==='claude' && (chunk==='\x1b'||chunk==='\x03') && ['running','waiting'].includes(t.activity)) {t.why='';t.activity='ready';activityChanged(t);}
    });
    term.onResize(({cols,rows})=>{if(!t.opening&&!t.exited&&t===selected())api.resize({id:t.id,cols,rows});});
    term.attachCustomKeyEventHandler(e=>{
      // xterm sends CR for both Enter and Shift+Enter. ConPTY decodes a bare LF as
      // Ctrl+Enter, so send Ctrl+J down/up in Win32 input mode for agent newlines.
      if (t.kind==='agent' && e.key==='Enter' && e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey && !e.isComposing) {
        if (e.type==='keydown') {
          e.preventDefault();
          term.input('\x1b[74;36;10;1;8;1_\x1b[74;36;10;0;8;1_',true);
        }
        return false;
      }
      // As in Windows Terminal: Ctrl+C copies a selection and otherwise stops the program.
      const ctrl=e.ctrlKey&&!e.altKey&&!e.shiftKey&&!e.metaKey,key=e.key.toLowerCase();
      const paste=ctrl&&key==='v'||e.shiftKey&&!e.ctrlKey&&!e.altKey&&e.key==='Insert';
      const first=e.type==='keydown'&&!e.repeat;
      // Holding the keys must not stop the program once the selection is gone.
      if (first)t.copying=ctrl&&key==='c'&&term.hasSelection();
      if (paste || ctrl&&key==='c'&&t.copying) {
        e.preventDefault();
        if (first)(paste?pasteSelected:copySelected)();
        return false;
      }
      if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(e.key)) return false;
      if (e.ctrlKey && (['Tab','-','=','+','0'].includes(e.key) ||
        (e.shiftKey && ['t','p','b','w','c','v','h','j','f','k','y'].includes(e.key.toLowerCase()))))return false;
      return e.key!=='F1';
    });
    node.addEventListener('contextmenu',e=>{
      e.preventDefault();
      if (term.hasSelection()) copySelected();
      else pasteSelected();
    });
    if(quiet)term.resize(110,34);
    const {cols,rows}=term;
    const opened=await api.open({id:t.id,account:p.id,kind,model,session,folder,unblocked,restarted,proof,pdf,say,cols,rows});
    if(!panes.has(t.id))return;
    t.dir=opened.dir;
    t.opening=false;
    if(!t.exited)t.samples=memorySchedule.map(ms=>setTimeout(fire(()=>readMemory(t)),ms));
    if(opened.notice)notice(opened.notice);
    // The window may have changed size while the process was starting.
    if(term.cols!==cols||term.rows!==rows)api.resize({id:t.id,cols:term.cols,rows:term.rows});
    if(t===selected()) {fit(t);focusTerminal();}
    drawSide();
  } catch(error) {
    if(!panes.has(t.id))return; // Closed on purpose while opening.
    ended(t,error.message);
  }
}
/** A stopped terminal says why and offers the way back. */
function ended(t,message) {
  stopSamples(t);
  t.exited=true;
  t.opening=false;
  if(t.activity==='open')t.activity='error';
  t.loading?.remove();
  const box=el('div','ended',message),again=button('Buka lagi','rotate-cw',()=>{
    const {options}=t;
    dispose(t);
    return openTab({...options,unblocked:false,restarted:false,say:'',quiet:false,folder:t.dir,session:rowOf(t.session)?t.session:options.session});
  });
  box.append(again,hint(button('','x',()=>dispose(t),'icon'),'Tutup terminal'));
  t.node.append(box);
  drawWork();
}
/**
 * Some requests never reach the agent's own status: folder trust, sign-in, or Chrome asking
 * to be debugged. Read the last lines on screen once the output has been quiet for a moment.
 */
const asks=[
  [/do you trust|trust (this|the) (folder|files|workspace|directory|contents)/i,'Beri izin membuka folder ini'],
  [/(allow|permission|permit).{0,60}(chrome|browser|debugg)|remote debugging/i,'Beri izin akses Chrome'],
  [/(sign|log) ?in (with|to|again)|select login method/i,'Masuk ke akun di terminal'],
  [/\(y\/n\)|\[y\/n\]|do you want to|would you like to|allow (this|once|command)|approve/i,'Beri persetujuan di terminal']
];
const choosing=/\((y\/n|Y\/n|y\/N)\)|\[(y\/n|Y\/n|y\/N)\]|Enter to (confirm|select)/;
// Only tool calls such as "Calling chrome-devtools.list_pages(" or "browser - open (MCP)".
const browsing=/^\W*(calling\s+)?[\w-]*(chrome|playwright|browser)[\w-]*(\.\w+\(| - \w+ ?\(MCP\))/im;
function screenAsk(t) {
  const b=t.term.buffer.active,end=b.baseY+t.term.rows,lines=[];
  for(let n=end-1;n>=b.baseY&&lines.length<16;n--) {
    const line=b.getLine(n)?.translateToString(true).trimEnd();
    if(line)lines.unshift(line);
  }
  const text=lines.join('\n');
  const menu=(text.match(/^[\s│|❯›>]*\d[.)] /gm)||[]).length>1&&/^[\s│|]*[❯›>]\s*\d[.)] /m.test(text);
  if(menu||choosing.test(text))for(const [test,label] of asks)if(test.test(text))return label;
  // Chrome shows its own dialog while the agent only looks busy.
  const call=t.activity==='running'&&browsing.exec(text)?.[0];
  if(!call){t.browse=null;return '';}
  if(t.browse?.call!==call)t.browse={call,at:Date.now()};
  return Date.now()-t.browse.at>15000?'Cek Chrome, mungkin ada izin debug yang menunggu':'';
}
function look(t) {
  t.look=0;
  if(!panes.has(t.id)||t.exited||t.opening||t.kind==='shell'||isLogin(t))return;
  const found=screenAsk(t);
  if(t.browse)lookSoon(t,5000);
  if(found===(t.screen||''))return;
  // Reasons that came from the agent itself stay until its state changes.
  if(!t.why||t.why===t.screen)t.why=found;
  t.screen=found;
  if(found&&t.why===found&&t.told!==found){t.told=found;api.attention({id:t.id,why:found});}
  drawWork();
}
/** At most one look a second, however much is printed. */
function lookSoon(t,ms=1000) {
  if(!t.look)t.look=setTimeout(look,ms,t);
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
    const items=await api.paste(tab.id);
    for(const [i,value] of items.entries()) {
      // Give the agent time to attach one image before the next arrives.
      if(i)await new Promise(done=>setTimeout(done,250));
      if(tab!==selected()||tab.exited)return;
      tab.term.paste(i?' '+value:value);
    }
  }catch(e){notice(e.message)}
}
function cycle() {
  const list=[...panes.values()];
  if(list.length)showTab(list[(list.indexOf(selected())+(view==='terminal'?1:0))%list.length]||list[0]);
}
/** Everything that waits, always in the same order, so repeated presses visit all of it. */
function nextAttention() {
  const tabs=[...panes.values()],items=[];
  for(const kind of ['need','block','new'])items.push(...tabs.filter(t=>tabStanding(t)[0]===kind).map(t=>[t.id,()=>showTab(t)]));
  for(const kind of ['need','block'])items.push(...work.rows.filter(r=>!tabOf(r.key)&&!crashOf(r.key)&&standing(r)[0]===kind).map(r=>[r.key,()=>{showHome();pick(r.key);}]));
  const here=view==='terminal'?activeTab:picked,at=items.findIndex(([id])=>id===here);
  if(items.length>1||items.length&&at<0)return items[(at+1)%items.length][1]();
  if(accountAlerts().length){showHome();$('#list').scrollTop=0;return $('.alert')?.focus();}
  notice(items.length?'Hanya ini yang menunggu kamu.':'Tidak ada yang menunggu kamu.');
}
function toggleSide() {
  document.body.classList.toggle('collapse');
  fit();focusTerminal();
}
/** Open the conversations that were running before a planned restart, and let them go on. */
async function reopen(keys) {
  for(const key of keys) {
    let r,p;
    // The history and the accounts are still being read right after the start.
    for(let n=0;n<120&&!(r&&p);n++) {
      if(n)await new Promise(done=>setTimeout(done,500));
      r=rowOf(key);
      p=r&&usable().find(a=>a.id===r.account);
    }
    if(!r||!p){notice('Satu percakapan belum bisa dibuka lagi. Buka dari Pekerjaan.');continue;}
    if(!tabOf(key))await openTab({kind:'agent',account:p.id,model:modelOf(p.id),session:key,name:r.title,restarted:true});
  }
}
function onState(next) {
  const hadLogin=state?.login;
  state=next;
  for(const row of state.tabs) {
    const t=panes.get(row.id);
    // The first answer tells which conversation a new Codex or Antigravity tab holds.
    if(t)t.session=row.session||undefined;
  }
  if(!apiReady)return;
  if(!hadLogin&&state.login)waiting();
  else if(!state.login&&dialogKey==='waiting')dialog.close();
  drawAccounts();
  space.still=state.motion===false;
  drawWork();
}
api.listen('output',({id,bytes})=>{
  const t=panes.get(id);
  if(!t)return;
  t.loading?.remove();
  t.loading=null;
  t.term.write(bytes,()=>api.ack({id}));
  // A question can be reported before its answers are drawn.
  if(t.activity==='waiting'||t.why)phoneSoon();
  lookSoon(t);
});
api.listen('exit',({id,exitCode})=>{
  const t=panes.get(id);
  if(!t)return;
  t.loading?.remove();
  const message=activity.finish(t,exitCode);
  if(t.session)closed.set(t.session,Date.now());
  if(isLogin(t)&&exitCode===0) {
    dispose(t);
    return notice('Selesai. Akun sedang diperiksa.');
  }
  ended(t,t.activity==='error'?'Terminal berhenti karena error (kode '+exitCode+'). Pesannya ada di atas.':message+'.');
});
api.listen('activity',({id,state:next,why})=>{
  const t=panes.get(id);
  if(!t||t.exited)return;
  t.why=why||(next==='waiting'?t.why:'')||'';
  t.activity=next;
  activityChanged(t);
});
api.listen('reveal',id=>{const t=panes.get(id);if(t)showTab(t);else showHome();});
/** The user told an agent to continue with another account. */
api.listen('handoff',({id,account:to})=>{
  const t=panes.get(id),r=rowOf(t?.session);
  if(!r)return notice('Percakapan ini belum tersimpan. Kirim satu prompt dulu, lalu coba lagi.');
  notice('Melanjutkan "'+r.title+'" di '+accountName(account(to))+'…');
  fire(openTab)({kind:'agent',account:to,model:modelOf(to),session:r.key,name:r.title});
});
api.listen('notice',message=>notice(message));
api.listen('state',onState);
addEventListener('focus',()=>{const t=view==='terminal'&&selected();if(t&&!t.read){if(t.activity==='done')saw(t.session,true);t.read=true;drawWork();}});
$('#home').onclick=showHome;
$('#settings').onclick=()=>settings();
document.addEventListener('keydown',e=>{
  if (dialog.open || !apiReady || e.isComposing)return;
  const key=e.key.toLowerCase();
  const run=fn=>{e.preventDefault();e.stopPropagation();fire(fn)();};
  if (key==='escape'&&!pop.hidden) return run(()=>{pop.hidden=true;if(popFrom?.isConnected)popFrom.focus();else focusTerminal();});
  if (key==='escape'&&view==='home'&&document.body.classList.contains('reading')) return run(()=>pick(''));
  if (key==='f1')return run(()=>settings());
  if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(key)) {
    const p=listed()[Number(key)-1];
    if(p)return run(()=>useAccount(p));
  }
  if(!e.ctrlKey || e.altKey)return;
  if (key==='tab') return run(cycle);
  if(['=','+','-','0'].includes(key))return run(()=>zoom(key==='-'?-1:key==='0'?0:1));
  if (!e.shiftKey)return;
  const handler={t:()=>spawn(),k:jump,y:()=>show('journal'),h:showHome,j:nextAttention,f:()=>{showHome();pick('');$('#search').select();},p:()=>openShell(),b:toggleSide,
    c:copySelected,v:pasteSelected,w:()=>view==='terminal'&&closeTab(selected())}[key];
  if(handler)run(handler);
},true);
(async()=>{
  init=await api.state();
  edge=init.edge;
  apiReady=true;
  work=init.work;
  proofs=init.proof||{};
  loaded=work.rows.length>0;
  api.mobile('state').then(onMobile).catch(()=>{});
  onState(state||init.state);
  showHome();
  space.nova();
  api.ready();
  if(!loaded)api.work().catch(failed);
  if(init.again.length)reopen(init.again).catch(failed);
  setTimeout(()=>readStorage().catch(()=>{}),init.smoke?0:8000);
  setInterval(()=>{if(!document.hidden)readStorage().catch(()=>{});},30*60000);
  if(init.smoke)window.runSmokeTest(init.smokeAgents);
})().catch(e=>{
  $('#list').textContent='Aplikasi belum siap. '+e.message;
  api.ready();
  window.chrome.webview.postMessage({method:'uiError',data:{message:e.message,line:e.stack}});
});

'use strict';
// The two desktop runtimes share the same tab names, launch actions and shortcuts.
const agents=[
  {kind:'antigravity',name:'Antigravity',icon:'orbit',key:'a'},
  {kind:'claude',name:'Claude Code',icon:'code-xml',key:'k'}
];
const isCodex=kind=>kind==='codex'||kind==='resume';
const agentOf=kind=>agents.find(a=>[a.kind,a.kind+'-continue',a.kind+'-login'].includes(kind));
function tabName(kind) {
  const agent=agentOf(kind);
  if (agent) return (kind.endsWith('-login')?'Login ':'')+agent.name;
  return kind==='shell'?'PowerShell':kind==='resume'?'Riwayat':'Codex';
}
const tabIcon=kind=>kind.endsWith('-login')?'log-in':agentOf(kind)?.icon || (kind==='resume'?'history':kind==='shell'?'terminal':'square-terminal');
const agentKeys=agents.map(a=>a.key);
const shortcut=agent=>'Ctrl + Shift + '+agent.key.toUpperCase();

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
const shellInPicker=$('#agent-buttons #shell');
if(shellInPicker) addShortcut(shellInPicker,'p');
for (const agent of agents) {
  const b=button(agent.name,agent.icon,()=>openTab(agent.kind),shellInPicker?'launch':'btn');
  b.dataset.kind=agent.kind;
  hint(b,'Buka '+agent.name+(agent.kind==='antigravity'?' (agy)':'')+' · '+shortcut(agent));
  if(shellInPicker) {
    addShortcut(b,agent.key);
    shellInPicker.before(b);
  } else {
    b.setAttribute('aria-keyshortcuts','Control+Shift+'+agent.key.toUpperCase());
    $('#agent-buttons').append(b);
  }
}
function showEmpty() {
  const p=current();
  $('#empty').hidden=!!selected();
  if (selected()) return;
  const pending=state.login?.id===p.id;
  const choices=$('#empty-buttons');
  const key=JSON.stringify([p.id,p.name,p.email,p.status,pending,p.removing]);
  if (choices.dataset.key===key) return;
  $('#empty').dataset.status=p.status;
  choices.dataset.key=key;
  choices.replaceChildren();
  $('#agent-buttons').hidden=pending||!!p.removing;
  let desc=api.lightMode?'Profil Codex · '+p.name:'Antigravity dan Claude Code memakai login masing-masing di Windows.';
  if (p.removing) {
    desc='Mengeluarkan akun…';
  } else if (pending) {
    desc='Selesaikan login ChatGPT di browser.';
    choices.append(button('Lihat login','log-in',waiting,'btn primary'));
  } else if (p.status==='ready') {
    if (api.lightMode) {
      choices.append(
        launchAction('Codex hemat','square-terminal',()=>openTab('codex'),'Tanpa server MCP lokal opsional','t'),
        launchAction('Codex lengkap','terminal',()=>openTab('codex',false),'Semua alat sesuai konfigurasi Codex'),
        launchAction('Riwayat Codex','history',()=>openTab('resume'),'Lanjutkan percakapan dalam mode hemat')
      );
    } else {
      choices.append(button('Buka Codex','square-terminal',()=>openTab('codex'),'btn primary'));
      choices.append(hint(button('Riwayat','history',()=>openTab('resume')),'Lanjutkan riwayat Codex'));
    }
  } else if (p.status==='missing') {
    desc='Codex CLI belum terpasang. Anda tetap bisa memakai Antigravity dan Claude Code.';
  } else if (p.status==='checking') {
    desc='Memeriksa akun Codex. Terminal lain sudah bisa dibuka.';
  } else if (p.status==='offline') {
    if(api.lightMode)desc='Akun Codex belum terbaca. Periksa koneksi lalu coba lagi.';
    choices.append(button('Cek ulang Codex','refresh-cw',()=>api.refresh(p.id)));
  } else if (p.status==='other') {
    if(api.lightMode)desc='Codex membutuhkan akun ChatGPT Plus.';
    choices.append(button('Tambah akun ChatGPT Plus','plus',()=>login()));
  } else {
    if(api.lightMode)desc='Masuk dengan ChatGPT Plus untuk memakai Codex.';
    choices.append(button('Masuk ke Codex','log-in',()=>login(p)));
  }
  $('#empty-title').textContent=pending?'Selesaikan login':api.lightMode?'Terminal baru':'Buka terminal';
  $('#empty-note').textContent=desc;
  $('#empty-note').title=desc;
}

function terminalMenu(anchor=$('#menu')) {
  const ready=current().status==='ready';
  const entries=[];
  if(ready) {
    if(api.lightMode) entries.push(
      ['Codex hemat','square-terminal',()=>openTab('codex')],
      ['Codex lengkap','terminal',()=>openTab('codex',false)],
      ['Riwayat · hemat','history',()=>openTab('resume')],
      ['Riwayat · lengkap','history',()=>openTab('resume',false)]
    );
    else entries.push(
      ['Codex baru','square-terminal',()=>openTab('codex')],
      ['Riwayat Codex','history',()=>openTab('resume')]
    );
  }
  for(const agent of agents) {
    entries.push([agent.name,agent.icon,()=>openTab(agent.kind),entries.length?'group-start':''],
      ['Lanjutkan '+agent.name,'history',()=>openTab(agent.kind+'-continue')],
      ['Masuk ke '+agent.name,'log-in',()=>openTab(agent.kind+'-login')]);
  }
  entries.push(['PowerShell','terminal',()=>openTab('shell'),'group-start'],
    ['Pilih folder baru','folder-open',()=>$('#folder').click()]);
  popup(anchor,entries);
}
function newKind() {
  const kind=selected()?.kind;
  if(kind==='shell') return 'shell';
  return agentOf(kind)?.kind || (current().status==='ready'?'codex':null);
}
function newTerminal() {
  const kind=newKind();
  return kind ? openTab(kind) : terminalMenu($('#new'));
}
function updateLauncher(p,tab,version) {
  const locked=state.login?.id===p.id||!!p.removing;
  const missing=p.status==='missing';
  const next=newKind();
  const label=next==='codex'&&api.lightMode?'Codex hemat':next?tabName(next):'';
  hint($('#new'),(next?'Buka '+label:'Pilih terminal')+' (Ctrl+Shift+T)');
  for (const id of ['new','menu','shell','folder']) $('#'+id).disabled=locked;
  $('#add').disabled=missing;
  const codex=tab?isCodex(tab.kind):p.status==='ready';
  $('#access').hidden=!codex;
  $('#version').hidden=!codex;
  $('#version').textContent=version?'Codex '+version:'Codex';
  const cap=$('#capacity');
  cap.replaceChildren();
  cap.title='';
  if (tab&&!codex) {
    $('.led').className='led'+(tab.exited?'':' on');
    $('#identity').textContent=tabName(tab.kind);
    if(agentOf(tab.kind)&&!tab.exited)cap.textContent=tab.kind.endsWith('-login')?'Ikuti petunjuk login di terminal':'Lihat pemakaian dengan /usage';
  }
  return codex;
}

$('#new').onclick=fire(newTerminal);
$('#menu').onclick=()=>terminalMenu();
$('#folder').onclick=fire(async()=>{
  if (!await api.folder()) return;
  if (selected()) await newTerminal();
  else terminalMenu($('#folder'));
});

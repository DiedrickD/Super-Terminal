'use strict';
const api=window.desktop;
const $=sel=>document.querySelector(sel);
const dialog=$('dialog'), pop=$('#popover');
const providers={
  codex:{name:'Codex',icon:'square-terminal'},
  claude:{name:'Claude Code',icon:'code-xml'},
  antigravity:{name:'Antigravity',icon:'orbit'}
};
let state, init={}, edge=false, view='home', activeTab='', fontSize=14, noteTimer, dialogKey;
const panes=new Map();
const dateOptions={timeZone:'Asia/Jakarta'};
const shortDate=new Intl.DateTimeFormat('id-ID',{...dateOptions,day:'numeric',month:'short'});
const longDate=new Intl.DateTimeFormat('id-ID',{...dateOptions,day:'numeric',month:'short',year:'numeric'});
const date=(ms,year=false)=>(year?longDate:shortDate).format(ms);
const timeOfDay=new Intl.DateTimeFormat('id-ID',{
  hour:'2-digit',minute:'2-digit',hourCycle:'h23',...dateOptions
});
const clock=ms=>timeOfDay.format(ms).replace('.',':');
const account=id=>state.accounts.find(p=>p.id===id);
const selected=()=>panes.get(activeTab);
const forProfile=id=>[...panes.values()].filter(x=>x.profile===id);
const fire=fn=>(...args)=>Promise.resolve().then(()=>fn(...args)).catch(failed);
function el(tag,cls='',txt) {
  const node=document.createElement(tag);
  if (cls) node.className=cls;
  if (txt!=null) node.textContent=txt;
  return node;
}
function svg(n) {
  const i=el('i');
  i.setAttribute('aria-hidden','true');
  i.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">'+window.icons[n]+'</svg>';
  return i;
}
for(const item of document.querySelectorAll('[data-i]')) item.replaceWith(svg(item.dataset.i));
function button(text,icon,fn,cls='btn') {
  const b=el('button',cls);
  b.type='button';
  if(icon) b.append(svg(icon));
  if(text) b.append(text);
  if(fn) b.onclick=fire(fn);
  return b;
}
function hint(node,title) {
  node.title=title;node.setAttribute('aria-label',title);return node;
}
/** Dialogs cover everything else, so menus and messages move inside while one is open. */
const topmost=node=>{const home=dialog.open?dialog:document.body;if(node.parentNode!==home)home.append(node);};
function notice(message,action,keep) {
  const box=$('#notice');
  const close=()=>{box.hidden=true;};
  topmost(box);
  box.replaceChildren(message,...(action?[action]:[]),...(keep?[hint(button('','x',close,'icon'),'Tutup pesan')]:[]));
  box.hidden=false;
  clearTimeout(noteTimer);
  if(!keep)noteTimer=setTimeout(close,4800);
}
const failed=e=>notice(e.message,null,true);
function focusTerminal() {
  if (view==='terminal' && !dialog.open && pop.hidden && selected()?.ready) selected().term.focus();
}
let popFrom=null;
function popup(anchor,entries) {
  popFrom=anchor;
  pop.replaceChildren();
  for(const [title,icon,fn,cls] of entries.filter(Boolean)) {
    pop.append(button(title,icon,()=>{pop.hidden=true;return fn();},cls||''));
  }
  topmost(pop);
  pop.hidden=false;
  const r=anchor.getBoundingClientRect();
  pop.style.left=Math.min(r.left,innerWidth-pop.offsetWidth-10)+'px';
  pop.style.top=Math.max(8,Math.min(r.bottom+4,innerHeight-pop.offsetHeight-10))+'px';
  pop.firstElementChild?.focus({preventScroll:true});
}
pop.onkeydown=e=>{
  const step={ArrowDown:1,ArrowUp:-1}[e.key];
  if(!step)return;
  e.preventDefault();
  const list=[...pop.children],i=list.indexOf(document.activeElement);
  list[(i+step+list.length)%list.length]?.focus();
};
document.addEventListener('pointerdown',e=>{if(!pop.contains(e.target))pop.hidden=true;});
document.addEventListener('focusin',e=>{if(!pop.contains(e.target)) pop.hidden=true;});
let turn=0;
function modal(title,{key='',ok='Tutup',submit,cancel,negative=false}={}) {
  dialogKey=key;
  const mine=++turn;
  dialog.dataset.view=key;
  $('#form').scrollTop=0;
  $('#heading').textContent=title;
  const body=$('#body');
  body.replaceChildren();
  $('#form-error').hidden=true;
  const buttons=$('#buttons');
  buttons.replaceChildren();
  const dismiss=fire(async()=>{
    if (cancel) await cancel();
    if (turn===mine) dialog.close();
  });
  $('#dismiss').onclick=dismiss;
  dialog.oncancel=e=>{e.preventDefault();dismiss();};
  if (submit && !cancel) buttons.append(button('Batal','',dismiss));
  const b=button(ok,'',null,'btn '+(negative?'negative':'primary'));
  b.type='submit';
  buttons.append(b);
  $('#form').onsubmit=async e=>{
    e.preventDefault();
    b.disabled=true;
    try {
      if (submit) await submit();
      if (turn===mine) dialog.close();
    } catch(e) {
      // The answer can arrive after this dialog was closed or replaced.
      if(turn!==mine||!dialog.open)return failed(e);
      $('#form-error').textContent=e.message;
      $('#form-error').hidden=false;
    } finally {b.disabled=false;}
  };
  if (!dialog.open) dialog.showModal();
  (negative?buttons.firstElementChild:b).focus();
  return body;
}
dialog.onclose=()=>{
  if (dialog.open) return;
  dialogKey='';
  pop.hidden=true;
  topmost(pop);topmost($('#notice'));
  focusTerminal();
};
function paragraph(parent,text) {parent.append(el('p','',text));}
function field(parent,id,caption,value,type='text') {
  const label=el('label','',caption),input=el('input');
  label.htmlFor=id;
  input.id=id;
  input.type=type;
  input.value=value;
  input.autocomplete='off';
  if(type==='text') input.maxLength=60;
  parent.append(label,input);
  return input;
}
function mark(kind) {
  const node=el('span','mark '+kind);
  node.setAttribute('aria-hidden','true');
  const icon={done:'check',recent:'check',later:'clock-3',chat:'minus'}[kind];
  if(icon)node.append(svg(icon));
  return node;
}
function two(title,...sub) {
  const node=el('span','two');
  const small=el('small');
  small.append(...sub);
  node.append(el('span','',title),small);
  return node;
}
function choice(caption,options,value,wide) {
  const label=el('label','field'+(wide?' wide':''),caption),select=el('select');
  for(const [id,text] of options)select.add(new Option(text,id));
  select.value=value;
  if(select.selectedIndex<0)select.selectedIndex=0;
  label.append(select);
  return {label,select};
}
function check(parent,caption,note,value) {
  const label=el('label','check'),input=el('input'),text=el('span','',caption);
  input.type='checkbox';
  input.checked=value;
  if(note)text.append(el('small','',note));
  label.append(input,text);
  parent.append(label);
  return input;
}
function ago(at) {
  const min=Math.floor((Date.now()-at)/60000);
  if(min<1)return 'baru saja';
  if(min<60)return min+' mnt';
  if(min<1440)return Math.floor(min/60)+' jam';
  return min<10080?Math.floor(min/1440)+' hari':date(at);
}
const shortPath=path=>path.split(/[\\/]/).filter(Boolean).slice(-2).join('\\');

// "Utama" says nothing in a list that mixes every provider.
const accountName=p=>p.name==='Utama'?providers[p.provider].name:p.name;
function accountLabel(p) {
  const name=accountName(p),provider=providers[p.provider].name;
  return name+(name===provider?'':' · '+provider)+(p.email?' · '+p.email:'')+
    (p.status==='signedOut'?' (belum masuk)':'');
}
const usable=()=>state.accounts.filter(p=>!p.draft&&!p.removing&&!['missing','signedOut'].includes(p.status)&&!(p.status==='checking'&&!p.email));
const modelNames={claude:()=>['opus','sonnet','haiku','fable'],codex:p=>p?.models||[],antigravity:()=>[]};
/** The last model used with this account, unless Codex no longer offers it. */
function modelOf(id) {
  const name=state.models[id]||'',p=account(id);
  return p?.provider==='codex'&&p.models?.length&&!p.models.includes(name)?'':name;
}
/** Account and model, side by side. The same control is used wherever an agent is chosen. */
function picker(parent,{accounts=usable(),value,model,change=()=>{}}={}) {
  const box=el('div','picker');
  const who=choice('Akun',accounts.map(p=>[p.id,p.id?accountLabel(p):p.name]),value);
  const slot=el('div');
  let models,typed;
  function draw(current) {
    const provider=account(who.select.value)?.provider;
    slot.hidden=!provider;
    if(!provider)return slot.replaceChildren();
    const names=[...modelNames[provider](account(who.select.value))];
    current??=modelOf(who.select.value);
    if(current&&!names.includes(current))names.push(current);
    models=choice('Model',[['','Bawaan'],...names.map(n=>[n,n]),['?','Nama lain…']],current);
    typed=el('input');
    typed.type='text';typed.maxLength=60;typed.placeholder='Nama model';typed.hidden=true;
    typed.setAttribute('aria-label','Nama model');
    models.label.append(typed);
    models.select.onchange=()=>{
      typed.hidden=models.select.value!=='?';
      if(!typed.hidden)typed.focus();
      change();
    };
    typed.oninput=()=>change();
    slot.replaceChildren(models.label);
  }
  who.select.onchange=()=>{draw();change();};
  draw(model);
  box.append(who.label,slot);
  parent.append(box);
  return {account:()=>who.select.value,model:()=>slot.hidden?'':models.select.value==='?'?typed.value.trim():models.select.value};
}

function qrCanvas(pixels,title) {
  const qr=el('canvas'),n=Math.sqrt(pixels.length);
  qr.width=qr.height=(n+8)*5;
  qr.setAttribute('aria-label',title);
  const ctx=qr.getContext('2d');
  ctx.fillStyle='white';
  ctx.fillRect(0,0,qr.width,qr.height);
  ctx.fillStyle='black';
  for(let i=0;i<pixels.length;i++)if(pixels[i]==='1')ctx.fillRect((4+i%n)*5,(4+Math.floor(i/n))*5,5,5);
  return qr;
}
function phoneSettings() {
  const section=el('section'),outer=el('details','phone'),panel=el('div','phone-body');
  panel.id='mobile-panel';
  outer.open=phonePairing();
  const more=el('details','ntfy'),box=el('div','phone-body');
  more.append(el('summary','','Notifikasi tambahan lewat ntfy'),box);
  outer.append(el('summary','','Akses dan notifikasi HP'),panel,more);
  outer.ontoggle=()=>{if(outer.open)phonePanel(panel);else {panel.replaceChildren();more.open=false;}};
  if(outer.open)phonePanel(panel);
  section.append(outer);
  let busy=false;
  async function update(action) {
    if(busy)return;
    busy=true;
    try {
      const data=await api.phone(action);
      if(!more.isConnected||!more.open)return;
      if(action==='test')return notice('ntfy menerima tes. Cek notifikasi di HP.');
      const {topic,pixels,enabled}=data;
      const qr=qrCanvas(pixels,'Kode QR langganan ntfy di Android');
      const row=el('div','size');
      row.append(button('Kirim tes','',()=>update('test')),
        button(enabled?'Matikan notifikasi':'Aktifkan notifikasi','',()=>update(enabled?'disable':'enable')));
      const rotate=button('Ganti topik','',()=>{
        const confirm=button('Ya, ganti topik','',()=>update('rotate'));
        notice('Notifikasi akan mati sampai kamu berlangganan lagi.',confirm,true);
      },'link');
      const topicRow=el('div','size');
      topicRow.append(el('code','',topic),rotate);
      box.replaceChildren(
        el('h3','',enabled?'Notifikasi HP aktif':'Notifikasi HP mati'),
        el('p','note','Pasang ntfy dan izinkan notifikasi. Di Android, pindai QR. Di iPhone atau jika pemindaian gagal, tekan + di ntfy lalu masukkan topik ini di ntfy.sh.'),
        qr,topicRow,
        el('p','note','Rahasiakan topik. Siapa pun yang mengetahuinya bisa membaca dan mengirim pesan. Hanya nama agen dan status yang dikirim.'),
        row,el('p','note','Perubahan HP langsung berlaku, termasuk saat jendela PC sedang aktif.'));
      $('#notice').hidden=true;
    } finally {busy=false;}
  }
  more.ontoggle=fire(async()=>{
    box.replaceChildren();
    if(more.open)await update('show');
  });
  return section;
}

function settings(suggest) {
  const body=modal('Pengaturan',{key:'settings',ok:'Simpan',submit:()=>api.configure({
    writer:pick.account(),model:pick.model(),alerts:alerts.checked,blockedSince:since.value,tools:tools.checked,motion:motion.checked
  })});
  const recap=el('section');
  recap.append(el('h3','','Penulis rekap'));
  const writers=[{id:'',name:'Mati'},...state.accounts.filter(p=>p.provider!=='antigravity'&&(usable().includes(p)||p.id===state.writer))];
  const fits=p=>p.status==='ready'&&p.provider!=='antigravity';
  const suggested=suggest===true&&(usable().find(p=>fits(p)&&p.provider==='claude')||usable().find(fits));
  const pick=picker(recap,{accounts:writers,value:state.writer||suggested?.id||'',model:state.writer?state.writerModel:suggested?.provider==='claude'?'haiku':''});
  recap.append(el('p','note','Akun ini membaca potongan percakapan 14 hari terakhir dari semua agen, lalu menulis judul, proyek, dan posisinya. Memakai sedikit kuota akun tersebut. Kata sandi dan token disamarkan sebisanya.'));
  if(work.error)recap.append(el('p','note warn',work.error+' Simpan untuk mencoba lagi.'));
  const general=el('section');
  const alerts=check(general,'Notifikasi Windows','Saat agen selesai, terblokir, butuh kamu, atau gagal. Pekerjaan yang terblokir diingatkan lagi tiap 4 jam.',state.alerts);
  const since=field(general,'blocked-since','Blocker mulai tanggal',state.blockedSince,'date');
  general.append(el('p','note','Pekerjaan yang terakhir aktif sebelum tanggal ini tidak dihitung terblokir. Kosongkan untuk menghitung semuanya.'));
  const tools=check(general,'Muat semua alat MCP di Codex','Lebih lambat dibuka dan memakai lebih banyak memori.',state.tools);
  const motion=check(general,'Animasi lubang hitam','Melambat saat jendela tidak dipakai, berhenti saat jendela diminimalkan.',state.motion);
  const size=el('div','size','Ukuran tulisan terminal'),output=el('output','',fontSize);
  const step=n=>()=>{zoom(n);output.textContent=fontSize;};
  size.append(el('span','push'),hint(button('','minus',step(-1),'icon'),'Perkecil'),output,hint(button('','plus',step(1),'icon'),'Perbesar'));
  general.append(size);
  const access=el('section');
  access.append(el('h3','','Akses penuh selalu aktif'),el('p','note','Semua agen yang dibuka dari sini langsung bekerja tanpa meminta izin. Mereka bisa mengubah dan menghapus file, menjalankan perintah, dan memakai internet. Buka hanya folder yang kamu percaya.'));
  const more=el('details'),keys=el('div','keys');
  more.append(el('summary','','Pintasan keyboard'),keys);
  for(const [name,key] of [['Lompat cepat','Ctrl+Shift+K'],['Pindah ke akun ke-1 sampai 9','Alt+1…9'],['Terminal baru di akun aktif','Ctrl+Shift+T'],['Terminal berikutnya','Ctrl+Tab'],['Semua pekerjaan','Ctrl+Shift+H'],['Riwayat','Ctrl+Shift+Y'],['Yang butuh kamu','Ctrl+Shift+J'],['Cari','Ctrl+Shift+F'],
    ['Tutup terminal','Ctrl+Shift+W'],['Buka PowerShell','Ctrl+Shift+P'],
    ['Salin / tempel','Ctrl+C / V'],['Sembunyikan panel kiri','Ctrl+Shift+B']])keys.append(el('span','',name),el('kbd','',key));
  body.append(phoneSettings(),recap,general,access,more,el('p','note','Super Terminal '+init.app+(state.version?' · Codex '+state.version:'')));
}

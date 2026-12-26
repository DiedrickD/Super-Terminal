'use strict';
const api=window.desktop;
const $=sel=>document.querySelector(sel);
const dialog=$('dialog'), pop=$('#popover');
let state, edge=false, fontSize=14, noteTimer, dialogKey;
const panes=new Map(), lastTab=new Map();
const dateOptions={timeZone:'Asia/Jakarta'};
const shortDate=new Intl.DateTimeFormat('id-ID',{...dateOptions,day:'numeric',month:'short'});
const longDate=new Intl.DateTimeFormat('id-ID',{...dateOptions,day:'numeric',month:'short',year:'numeric'});
const date=(ms,year=false)=>(year?longDate:shortDate).format(ms);
const timeOfDay=new Intl.DateTimeFormat('id-ID',{
  hour:'2-digit',minute:'2-digit',hourCycle:'h23',...dateOptions
});
const clock=ms=>timeOfDay.format(ms).replace('.',':');
const current=()=>state?.profiles.find(p=>p.id===state.active);
const selected=()=>panes.get(lastTab.get(state?.active));
const forProfile=id=>[...panes.values()].filter(x=>x.profile===id);
const fire=fn=>(...args)=>Promise.resolve().then(()=>fn(...args)).catch(e=>notice(e.message));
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
function notice(message) {
  const box=$('#notice');
  box.textContent=message;
  box.hidden=false;
  clearTimeout(noteTimer);
  noteTimer=setTimeout(()=>box.hidden=true,4800);
}
function focusTerminal() {
  if (!dialog.open && pop.hidden && selected()?.ready) selected().term.focus();
}
function popup(anchor,entries) {
  pop.replaceChildren();
  for(const [title,icon,fn,cls] of entries.filter(Boolean)) {
    pop.append(button(title,icon,()=>{pop.hidden=true;return fn();},cls||''));
  }
  pop.hidden=false;
  const r=anchor.getBoundingClientRect();
  pop.style.left=Math.min(r.left,innerWidth-pop.offsetWidth-10)+'px';
  pop.style.top=Math.max(8,Math.min(r.bottom+4,innerHeight-pop.offsetHeight-10))+'px';
  pop.firstElementChild?.focus({preventScroll:true});
}
document.addEventListener('pointerdown',e=>{if(!pop.contains(e.target))pop.hidden=true;});
document.addEventListener('focusin',e=>{if(!pop.contains(e.target)) pop.hidden=true;});
function modal(title,{key='',ok='Tutup',submit,cancel,negative=false}={}) {
  dialogKey=key;
  dialog.dataset.view=key;
  $('#heading').textContent=title;
  const body=$('#body');
  body.replaceChildren();
  $('#form-error').hidden=true;
  const buttons=$('#buttons');
  buttons.replaceChildren();
  const dismiss=fire(async()=>{
    if (cancel) await cancel();
    if (dialogKey===key) dialog.close();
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
      if (dialogKey===key) dialog.close();
    } catch(e) {
      $('#form-error').textContent=e.message;
      $('#form-error').hidden=false;
    } finally {b.disabled=false;}
  };
  if (!dialog.open) dialog.showModal();
  return body;
}
dialog.onclose=()=>{if (!dialog.open) {dialogKey='';focusTerminal();}};
function paragraph(parent,text) {parent.append(el('p','',text));}
function field(parent,id,caption,value,type='text') {
  const label=el('label','',caption),input=el('input');
  label.htmlFor=id;
  input.id=id;
  input.type=type;
  input.value=value;
  input.autocomplete='off';
  if(type==='text') input.maxLength=36;
  parent.append(label,input);
  return input;
}
function login(p) {
  if (p && forProfile(p.id).some(t=>!t.exited)) return notice('Tutup tab akun ini untuk login ulang.');
  if (state.login) return waiting();
  const body=modal(p?'Masuk ke '+p.name:'Tambah akun Plus',{
    key:'login',ok:'Masuk dengan ChatGPT',submit:()=>api.login({id:p?.id,name:input?.value,privateWindow:!!box.checked})
  });
  paragraph(body,'Pilih akun ChatGPT Plus di browser. Sesi tersimpan di komputer ini setelah verifikasi OpenAI selesai.');
  if (p?.id==='default') paragraph(body,'Profil ini juga dipakai oleh Codex utama di komputer Anda.');
  const input=p?null:field(body,'nickname','Nama profil (opsional)','');
  if (input) {input.placeholder='Contoh: Pribadi';input.focus();}
  const box=el('input');
  box.type='checkbox';
  box.checked=edge;
  if (edge) {
    const label=el('label','checkbox');
    label.append(box,'Buka di Edge InPrivate untuk memilih akun lain');
    body.append(label);
  }
  paragraph(body,'Masukkan kata sandi dan OTP hanya di halaman resmi OpenAI.');
}
function waiting() {
  if (!state.login || (dialog.open && dialogKey==='waiting')) return;
  const body=modal('Menunggu login',{key:'waiting',ok:'Lanjut di terminal'});
  paragraph(body,'Selesaikan login untuk '+state.login.name+' di browser. Akun akan terbuka otomatis setelah terhubung.');
  const id=state.login.id;
  if(state.login.draft) paragraph(body,'Jika login dibatalkan, profil sementara ini akan hilang dari daftar.');
  const stop=button('Batalkan login','x',async()=>{
    stop.disabled=true;
    try{await api.cancel(id);}
    finally{stop.disabled=false;}
  });
  body.append(stop);
}
function edit(p) {
  const body=modal('Pengaturan akun',{key:'edit',ok:'Simpan',submit:()=>api.edit({id:p.id,name:input.value,date:manual?.value || ''})});
  if (p.email) paragraph(body,p.email);
  const input=field(body,'nickname','Nama profil',p.name);
  input.required=true;
  input.focus();input.select();
  const manual=field(body,'period','Tanggal akhir periode manual (opsional)',p.manualDate,'date');
  paragraph(body,p.period ?
    'Sesi Codex mencatat akhir periode pada '+date(p.period,true)+' pukul '+clock(p.period)+' WIB. Kosongkan tanggal manual agar aplikasi mengikuti sesi.' :
    'Tanggal otomatis tidak tersedia. Anda bisa mengisi tanggal dari pengaturan tagihan ChatGPT.');
  if (p.id==='default') paragraph(body,'Profil ini mengikuti sesi Codex utama di Windows.');
  else body.append(button('Keluarkan akun','log-out',()=>remove(p),'btn danger'));
}
function remove(p) {
  p=state.profiles.find(row=>row.id===p.id);
  if(!p||p.id==='default'||p.removing)return;
  const pending=state.login?.id===p.id;
  const count=p.running;
  const body=modal(p.draft?'Batalkan login '+p.name+'?':'Keluarkan '+p.name+'?',{
    key:'remove',ok:p.draft?'Batalkan login':count?'Tutup dan keluarkan':'Keluarkan',negative:true,submit:async()=>{
      await api.remove({id:p.id,closeTabs:count>0});
      for(const tab of forProfile(p.id)) dispose(tab);
      notice(p.name+' telah dikeluarkan dari Super Terminal Rust.');
    }});
  if(pending)paragraph(body,'Login di browser akan dibatalkan. Profil ini akan hilang dari daftar.');
  if(count)body.append(el('p','warning',count+' terminal pada akun ini akan ditutup. Simpan pekerjaan di tab tersebut sebelum melanjutkan.'));
  if(!p.draft)paragraph(body,'Sesi Codex akun ini akan berakhir di komputer ini. Riwayat lokal, akun ChatGPT, dan profil lain tetap tersimpan.');
  $('#buttons button')?.focus();
}
function links(type) {
  const body=modal(type==='billing'?'Langganan ChatGPT':'Penggunaan Codex',{
    key:'external',ok:'Buka di browser',submit:()=>api[type]()
  });
  paragraph(body,'Browser menggunakan akun yang masuk di chatgpt.com. Periksa bahwa emailnya cocok dengan '+(current().email||current().name)+'.');
  if (type==='billing') paragraph(body,'Lihat Settings → Billing untuk memeriksa perpanjangan atau pembatalan. Akhir periode yang tercatat di Codex dapat berubah setelah pembayaran.');
}
function help() {
  const body=modal('Super Terminal');
  paragraph(body,'Pilih akun untuk melihat kuota. Tab yang sudah dibuka tetap berjalan saat Anda berpindah akun. Tutup tab untuk membebaskan RAM. Login dan riwayat tetap tersimpan.');
  paragraph(body,'Selesai berarti respons Codex sudah siap. Anda bisa mengirim pesan berikutnya di tab yang sama. Jika muncul Menunggu, buka tab untuk menjawab pertanyaan Codex.');
  paragraph(body,'Codex hemat melewati alat MCP lokal opsional. Pilih Codex lengkap di menu terminal untuk memuat semua alat.');
  paragraph(body,'Tombol + memulai sesi baru sesuai tab aktif. Klik panah di samping + untuk memilih terminal, masuk ke akun Google atau Claude, atau melanjutkan sesi terakhir.');
  paragraph(body,'Panel kiri menampilkan kuota Codex dalam WIB. Antigravity dan Claude Code memakai login dan izin masing-masing. Ketik /usage di tabnya untuk melihat pemakaian.');
  paragraph(body,'Waktu di bawah setiap bilah menunjukkan reset otomatis. “Bisa reset” berarti akun diperkirakan sudah bisa memakai reset yang tersimpan. Ketik /usage di tab Codex akun itu untuk memeriksa dan mengonfirmasi reset manual.');
  const keys=[
    ['Notulis','Ctrl + Shift + N'],
    ['Terminal baru','Ctrl + Shift + T'],...agents.map(a=>['Buka '+a.name,shortcut(a)]),
    ['Buka PowerShell','Ctrl + Shift + P'],
    ['Tampilkan panel akun','Ctrl + Shift + B'],['Pilih akun','Alt + 1 … 9'],
    ['Bandingkan kuota','Ctrl + Shift + L'],['Tab berikutnya','Ctrl + Tab'],['Salin / tempel','Ctrl + Shift + C / V'],
    ['Ubah ukuran tulisan','Ctrl + − / +'],['Tutup tab','Ctrl + Shift + W']
  ];
  for (const [label,key] of keys) {
    const line=el('div','line',label);
    line.append(el('kbd','',key));body.append(line);
  }
}
function permission() {
  const body=modal('Akses penuh');
  paragraph(body,'Codex dapat menjalankan perintah, mengakses jaringan, serta membaca, mengubah, dan menghapus file tanpa konfirmasi tambahan.');
  paragraph(body,'Akses mengikuti hak pengguna Windows saat ini. Semua profil memakai pengguna Windows yang sama. Buka hanya proyek dan instruksi yang Anda percaya.');
}
function severity(w) {return !w?'unknown':w.remaining<=10?'critical':w.remaining<=25?'low':'';}
function percent(w) {return w ? w.remaining.toLocaleString('id-ID',{maximumFractionDigits:1})+'%' : '—';}
const expiryGraceMs=48*60*60*1000;
const freshnessMs=5*60*1000;
function manualReset(p,now) {
  const {count,expiresAt}=p.limits?.resets||{};
  if(p.status!=='ready'||p.plan!=='plus'||p.error||!p.checked||now>=p.checked+freshnessMs||
    !Number.isSafeInteger(count)||count<0||(expiresAt&&expiresAt<=now))return null;
  // Only an estimate for Plus. The official usage screen confirms redemption.
  const threshold=expiresAt && expiresAt-now<=expiryGraceMs?100:80;
  const usable=count>0 && [p.limits.five,p.limits.week].some(w=>
    w && (!w.reset||w.reset>now) && Number.isFinite(w.remaining) && w.remaining<threshold);
  return {count,usable,expiresAt};
}
function resetLine(info,compact=false) {
  if(!info || !info.count)return el('span','reset-none',info?'Tidak ada':'—');
  const {count,usable,expiresAt}=info;
  const line=el('span','manual-reset'+(usable?' usable':''));
  if(compact) {
    line.append(usable?'Bisa reset':'Tersimpan',el('small','',count+' reset'+(expiresAt?' · '+date(expiresAt):'')));
  } else {
    line.append(svg('list-restart'),usable?'Bisa reset ('+count+')':count+' reset tersimpan');
    if(expiresAt)line.append(el('small','',(count>1?'Terdekat ':'Hingga ')+date(expiresAt)+' '+clock(expiresAt)));
  }
  line.title=count+' reset tersimpan.'+(expiresAt?' Kedaluwarsa terdekat '+date(expiresAt,true)+' pukul '+clock(expiresAt)+' WIB.':'')+
    (usable?' Akun ini diperkirakan bisa memakai reset sekarang.':'')+' Periksa melalui /usage di tab Codex akun ini.';
  return line;
}
function scheduledReset(w,now) {
  if(!w?.reset)return '—';
  if(w.reset<=now)return 'Menunggu data';
  return date(w.reset)+' '+clock(w.reset);
}
function meter(label,w,now) {
  const m=el('span','meter '+severity(w));
  const cap=el('span','quota-caption',label);
  cap.append(el('strong','',percent(w)));
  const track=el('span','track'),fill=el('span','fill');
  fill.style.width=(w?.remaining||0)+'%';
  track.append(fill);
  m.append(cap,track);
  m.title=w?'Waktu reset belum tersedia':'Kuota belum tersedia';
  if(w?.reset){
    const future=w.reset>now;
    m.title=future?'Reset otomatis '+date(w.reset,true)+' pukul '+clock(w.reset)+' WIB':'Menunggu data kuota terbaru';
    const at=el('span','reset',(future?'Reset ':'')+scheduledReset(w,now));
    at.setAttribute('aria-label',m.title);
    m.append(at);
  }
  return m;
}
function profileCard(p,index,now) {
  const active=state.active===p.id;
  const pending=state.login?.id===p.id;
  const card=el('section','profile'+(active?' selected':''));
  card.dataset.id=p.id;
  if(p.busy) card.dataset.busy='';
  const select=button('','',()=>p.draft?waiting():switchTo(p.id),'select');
  select.disabled=p.removing;
  select.setAttribute('aria-pressed',String(active));
  select.title=p.name+(index<9?' · Alt+'+(index+1):'');
  const person=el('span','person');
  const initials=p.name.split(/\s+/).slice(0,2).map(w=>Array.from(w)[0]).join('').toUpperCase();
  const av=el('span','avatar',initials);
  av.append(svg('check'));
  const text=el('span','person-text'),row=el('span','name-row');
  row.append(el('span','name',p.name));
  if(p.plan==='plus') row.append(el('span','plan','Plus'));
  const email=el('span','email',p.email || (pending?'Menunggu login di browser':p.busy?'Memeriksa akun…':p.id==='default'?'Codex utama':'Belum terhubung'));
  email.title=email.textContent;
  text.append(row,email);person.append(av,text);select.append(person);
  const more=hint(button('','ellipsis',()=>popup(more,[
    !p.draft && ['Pengaturan akun','settings-2',()=>edit(p)],
    p.status!=='missing' && !p.busy && ['Perbarui kuota','refresh-cw',()=>api.refresh(p.id)],
    p.status==='signedOut' && !p.busy && ['Login ulang','log-in',()=>login(p)],
    p.id!=='default' && !p.removing && ['Keluarkan akun','log-out',()=>remove(p),'danger']
  ]),'icon ctrl'),'Menu '+p.name);
  more.disabled=p.removing;
  card.append(select,more);
  row.append(liveStatus(p));
  let msg='',action='',fn;
  if(p.removing){
    msg='Mengeluarkan akun…';
  }else if(pending){
    action='Lihat login';fn=waiting;
  }else if(p.status==='ready') {
    const meters=el('span','meters');
    meters.append(meter('5 jam',p.limits?.five,now),meter('Mingguan',p.limits?.week,now));
    const manual=!!p.manualDate;
    const ms=manual?Date.parse(p.manualDate):p.period;
    select.title+=' · '+(p.checked?'Dicek '+clock(p.checked)+' WIB':'Memeriksa kuota')+' · Akhir periode '+(ms?date(ms,true):'belum tersedia');
    select.append(meters);
    const reset=manualReset(p,now);
    if(reset?.count)select.append(resetLine(reset));
    if (p.limits?.blocked) msg='Kuota reguler dibatasi OpenAI';
    else if (ms && ms < Date.now() && !manual) msg='Periksa tanggal tagihan';
  } else if (p.status==='signedOut') {
    card.classList.add('signed-out');
    email.textContent=p.busy?'Memeriksa akun…':'Belum masuk';
    email.title=email.textContent;
    action='Masuk';fn=()=>login(p);
  } else if (p.status==='other') {
    msg='Akun ini tidak terdeteksi sebagai ChatGPT Plus.';
    if (p.id!=='default') {action='Ganti login';fn=()=>login(p);}
  } else if (p.status==='missing') {
    msg='Pasang Codex CLI untuk memakai akun ChatGPT.';
  } else if (p.status==='offline') {action='Coba lagi';fn=()=>api.refresh(p.id);}
  if (msg) select.append(el('span','note',msg));
  if (p.error) select.append(el('span','note',p.checked?'Refresh gagal. Data terakhir ditampilkan.':p.error));
  if (fn) {
    const extra=el('div','extra'),act=button(action,'',fn);
    act.disabled=p.busy && !pending;
    extra.append(act); card.append(extra);
  }
  return card;
}
let resetTimer;
$('#refresh').before(hint(el('span','reset-zone','WIB'),'Jadwal reset dalam Waktu Indonesia Barat'));
function resetDeadlines(p) {
  const {five,week,resets}=p.limits||{};
  return [five?.reset,week?.reset,resets?.expiresAt];
}
function updateResets(since) {
  const now=Date.now();
  // A deadline invalidates the snapshot. Only a new read can confirm the balance.
  for(const p of state.profiles) {
    if(p.status!=='ready'||p.busy||p.error)continue;
    if(resetDeadlines(p).some(t=>t>since && t<=now))api.refresh(p.id).catch(e=>notice(e.message));
  }
  drawAccounts(now);
}
function badgeKey(id) {
  return forProfile(id).map(t=>t.activity||'open').join('/');
}
function refreshBadge(card,id) {
  const key=badgeKey(id);
  if(card.badgeKey===key)return;
  card.badgeKey=key;
  card.querySelector('.live').replaceWith(liveStatus({id}));
}
function drawAccounts(now=Date.now()) {
  let next=Infinity;
  const list=$('#accounts');
  const before=document.activeElement, id=before.closest('.profile')?.dataset.id;
  const ids=new Set(state.profiles.map(p=>p.id));
  for(const card of [...list.children])if(!ids.has(card.dataset.id))card.remove();
  state.profiles.forEach((p,index)=>{
    // Invalidate only the cards whose displayed time or eligibility changes.
    const resets=p.limits?.resets;
    const changes=resetDeadlines(p);
    if(resets)changes.push(resets.expiresAt-expiryGraceMs,p.checked+freshnessMs);
    const change=Math.min(...changes.filter(t=>t>now));
    next=Math.min(next,change);
    const key=JSON.stringify([p,state.login?.id===p.id,index,change]);
    const old=list.children[index];
    if(old?.renderKey===key) {
      refreshBadge(old,p.id);
      const active=p.id===state.active;
      if(old.classList.contains('selected')!==active) {
        old.classList.toggle('selected',active);
        old.querySelector('.select').setAttribute('aria-pressed',String(active));
      }
      return;
    }
    const card=profileCard(p,index,now);
    card.renderKey=key;
    card.badgeKey=badgeKey(p.id);
    if(old)old.replaceWith(card);else list.append(card);
  });
  clearTimeout(resetTimer);
  if(next<Infinity)resetTimer=setTimeout(()=>updateResets(now),Math.max(1,Math.min(next-Date.now(),2147483647)));
  if(id && !before.isConnected) {
    const card=Array.from(list.children).find(c=>c.dataset.id===id);
    card?.querySelector(before.classList.contains('ctrl')?'.ctrl':'.select')?.focus({preventScroll:true});
  }
  const busy=state.profiles.some(p=>p.busy&&state.login?.id!==p.id);
  $('#count').textContent=state.profiles.length;
  const total=state.profiles.reduce((n,p)=>n+p.running,0);
  $('#sync span').textContent=total?total+' terminal terbuka':'Tidak ada terminal terbuka';
  $('#sync').title='Terminal di jendela Rust ini. Kuota diperbarui otomatis setiap 3 menit.';
  $('#sync').classList.toggle('on',total>0);
  $('#refresh').classList.toggle('busy',busy);
  $('#refresh').disabled=busy||current().status==='missing';
  const add=$('#add'),label=state.login?'Lihat login':'Tambah akun';
  if(add.textContent!==label)add.replaceChildren(svg(state.login?'log-in':'plus'),label);
  if(dialog.open && dialogKey==='compare') drawComparison(now);
}
function compare() {
  modal('Bandingkan kuota',{key:'compare'});
  drawComparison();
}
for(const id of ['usage','billing']){
  const item=$('#'+id);
  hint(item,item.textContent.trim());
}
function drawComparison(now=Date.now()) {
  const body=$('#body');
  const focus=document.activeElement.dataset.account;
  const row=el('div','compare-row compare-label');
  for(const name of ['Akun','Sisa 5 jam','Sisa mingguan','Reset manual','Akhir periode','']) row.append(el('span','',name));
  body.replaceChildren(row);
  for(const p of state.profiles) {
    const active=p.id===state.active;
    const b=button('','',async()=>{
      dialog.close();await switchTo(p.id);
    },'compare-row'+(active?' is-active':''));
    b.dataset.account=p.id;
    b.title=p.email||p.name;
    const name=el('strong','',p.name);
    const status=p.status==='signedOut'?'Perlu login':p.status==='other'?'Paket lain':p.error?'Refresh gagal':p.busy?'Memeriksa…':
      p.limits?.blocked?'Dibatasi OpenAI':p.checked?'Dicek '+clock(p.checked)+' WIB':'Belum dicek';
    name.append(el('small',p.error?'danger':'',status),liveStatus(p));
    b.append(name);
    for(const w of [p.limits?.five,p.limits?.week]){
      const item=el('span','meter '+severity(w),percent(w));
      item.append(el('small','',scheduledReset(w,now)));
      b.append(item);
    }
    b.append(resetLine(manualReset(p,now),true));
    const end=p.manualDate?Date.parse(p.manualDate):p.period;
    const period=el('span','',end?date(end,true):'—');
    if (p.manualDate)period.append(el('small','','Manual'));
    b.append(period,svg(active?'check':'arrow-right'));
    body.append(b);
    if (p.id===focus) b.focus({preventScroll:true});
  }
  paragraph(body,'Pilih baris untuk pindah akun. Jadwal reset otomatis memakai WIB. Tanda — berarti data belum tersedia.');
  paragraph(body,'“Bisa reset” adalah perkiraan. Ketik /usage di tab Codex akun tersebut untuk memeriksa dan mengonfirmasi reset manual.');
}
function drawStatus() {
  const p=current(),tab=selected();
  $('.led').className='led '+(p.error?'warn':p.running?'on':'');
  $('#identity').textContent=p.name;
  const pwd=tab?.dir||state.folder;
  $('#pwd').textContent=pwd;
  $('#pwd').title=pwd;
  $('#folder span').textContent=state.folder.split(/[\\/]/).filter(Boolean).pop()||state.folder;
  $('#folder').title='Folder terminal baru · '+state.folder;
  const cap=$('#capacity');
  if (updateLauncher(p,tab,state.version) && p.limits) {
    if(p.checked)cap.append(el('span','', 'Dicek '+clock(p.checked)+' WIB'));
    const end=p.manualDate?Date.parse(p.manualDate):p.period;
    if(end)cap.append(el('span','', 'Akhir periode '+date(end,true)));
    cap.title=p.error?'Data lama. Refresh gagal.':'Sisa kuota '+p.name;
    if (p.error) cap.append(svg('triangle-alert'));
  }
}
async function switchTo(id) {
  if(state.profiles.find(p=>p.id===id)?.draft)return waiting();
  if (id!==state.active) await api.choose(id);
  focusTerminal();
}

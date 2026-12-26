'use strict';
const api=window.desktop;
const $=sel=>document.querySelector(sel);
const dialog=$('dialog'), pop=$('#popover');
let state, edge=false, fontSize=14, noteTimer, dialogKey;
const panes=new Map(), lastTab=new Map(), started=new Set();
const dateOptions={timeZone:'Asia/Jakarta'};
const date=(ms,year=false)=>new Intl.DateTimeFormat('id-ID',{
  day:'numeric',month:'short',...dateOptions,...(year?{year:'numeric'}:{})
}).format(ms);
const clock=ms=>new Intl.DateTimeFormat('id-ID',{
  hour:'2-digit',minute:'2-digit',hourCycle:'h23',...dateOptions
}).format(ms).replace('.',':');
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
  body.append(button('Batalkan login','x',()=>api.cancel()));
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
  else body.append(button('Keluarkan akun','log-out',()=>remove(p)));
}
function remove(p) {
  if (forProfile(p.id).some(t=>!t.exited)) {
    $('#form-error').textContent='Tutup tab terminal akun ini sebelum mengeluarkannya.';
    $('#form-error').hidden=false;return;
  }
  const body=modal('Keluarkan '+p.name+'?',{
    key:'remove',ok:'Keluarkan',negative:true,submit:async()=>{
      await api.remove(p.id);
      for(const tab of forProfile(p.id)) dispose(tab);
    }});
  paragraph(body,'Sesi profil ini akan dihapus dari daftar dan Anda perlu login ulang untuk memakainya lagi. Riwayat Codex di disk serta profil lain tetap tersimpan.');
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
  paragraph(body,'Pilih akun di panel kiri untuk berpindah. Tab akun sebelumnya terus berjalan selama jendela terbuka. File di folder yang sama bisa diubah oleh kedua akun.');
  paragraph(body,'Selesai berarti respons Codex sudah siap. Anda bisa mengirim pesan berikutnya di tab yang sama. Jika muncul Menunggu, buka tab untuk menjawab pertanyaan Codex.');
  paragraph(body,'Tombol + memulai sesi baru sesuai tab aktif. Klik panah di samping + untuk memilih terminal, masuk ke akun Google atau Claude, atau melanjutkan sesi terakhir.');
  paragraph(body,'Panel kiri menampilkan kuota Codex dalam WIB. Antigravity dan Claude Code memakai login dan izin masing-masing. Ketik /usage di tabnya untuk melihat pemakaian.');
  const keys=[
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
function meter(label,w,compact) {
  const m=el('span','meter '+severity(w));
  const cap=el('span','quota-caption',label);
  cap.append(el('strong','',w?(compact?'':'Sisa ')+percent(w):'—'));
  const track=el('span','track'),fill=el('span','fill');
  fill.style.width=(w?.remaining||0)+'%';
  track.append(fill);
  let reset=w?'Waktu reset belum tersedia':'Kuota belum tersedia';
  if(w?.reset) reset='Reset '+date(w.reset)+' · '+clock(w.reset)+' WIB';
  m.title=reset;
  m.append(cap,track,el('span','reset',reset));
  return m;
}
function profileCard(p,index) {
  const active=state.active===p.id;
  const card=el('section','profile'+(active?' selected':''));
  card.dataset.id=p.id;
  if(p.busy) card.dataset.busy='';
  const select=button('','',()=>switchTo(p.id),'select');
  select.setAttribute('aria-pressed',String(active));
  select.title=(active?'Aktif':'Pilih akun')+(index<9?' · Alt+'+(index+1):'');
  const person=el('span','person');
  const initials=p.name.split(/\s+/).slice(0,2).map(w=>Array.from(w)[0]).join('').toUpperCase();
  const av=el('span','avatar',initials);
  if(active) av.append(svg('check'));
  const text=el('span','person-text'),row=el('span','name-row');
  row.append(el('span','name',p.name));
  if(p.plan==='plus') row.append(el('span','plan','Plus'));
  row.append(liveStatus(p));
  const email=el('span','email',p.email || (p.busy?'Memeriksa akun…':p.id==='default'?'Codex utama':'Belum terhubung'));
  email.title=email.textContent;
  text.append(row,email);person.append(av,text);select.append(person);
  const more=hint(button('','ellipsis',()=>popup(more,[
    ['Pengaturan akun','settings-2',()=>edit(p)],
    p.status!=='missing' && !p.busy && ['Perbarui kuota','refresh-cw',()=>api.refresh(p.id)],
    p.status==='signedOut' && ['Login ulang','log-in',()=>login(p)],
    p.id!=='default' && !p.busy && ['Keluarkan akun','log-out',()=>remove(p),'danger']
  ]),'icon ctrl'),'Menu '+p.name);
  card.append(select,more);
  const pending=state.login?.id===p.id;
  let msg='',action='',fn;
  if(p.status==='ready') {
    const meters=el('span','meters');
    meters.append(meter('5 jam',p.limits?.five,!active),meter('Mingguan',p.limits?.week,!active));
    const end=el('span','period');
    const manual=!!p.manualDate;
    const ms=manual?Date.parse(p.manualDate):p.period;
    end.append(svg('calendar-days'),manual?'Periode (manual)':'Akhir periode',el('b','',ms?date(ms,true):'Belum tersedia'));
    end.title=manual?'Tanggal diisi manual':ms?'Data sesi Codex · '+clock(ms)+' WIB. Konfirmasi perpanjangan di ChatGPT.':'Masukkan tanggal dari tagihan melalui Pengaturan akun.';
    const sync=el('span','time');
    sync.append(svg(p.busy?'refresh-cw':'clock-3'),p.busy?'Mengecek kuota…':p.checked?'Dicek '+clock(p.checked)+' WIB':'Belum diperbarui');
    meters.append(end,sync);select.append(meters);
    if (p.limits?.blocked) msg='Kuota reguler dibatasi oleh OpenAI.';
    else if(p.limits?.five?.remaining===0||p.limits?.week?.remaining===0) msg='Salah satu kuota sudah habis.';
    else if (ms && ms < Date.now() && !manual) msg='Tanggal sudah lewat. Periksa tagihan ChatGPT.';
  } else if (pending) {
    msg='Lanjutkan login di browser.';action='Lihat login';fn=waiting;
  } else if (p.status==='signedOut') {
    msg='Sesi belum aktif. Masuk lewat browser.';action='Login ChatGPT';fn=()=>login(p);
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
function drawAccounts() {
  const list=$('#accounts');
  const before=document.activeElement, id=before.closest('.profile')?.dataset.id;
  list.replaceChildren(...state.profiles.map(profileCard));
  if(id) {
    const card=Array.from(list.children).find(c=>c.dataset.id===id);
    card?.querySelector(before.classList.contains('ctrl')?'.ctrl':'.select')?.focus({preventScroll:true});
  }
  const busy=state.profiles.some(p=>p.busy&&state.login?.id!==p.id);
  $('#count').textContent=state.profiles.length;
  $('#refresh').classList.toggle('busy',busy);
  const missing=current().status==='missing';
  $('#refresh').disabled=busy||missing;
  if(missing) {
    $('#sync span').textContent='Codex CLI belum terpasang';
    $('#sync').title='Antigravity dan Claude Code tetap tersedia.';
  }
  $('#add').replaceChildren(svg(state.login?'log-in':'plus'),state.login?'Lihat login':'Tambah akun');
  if(dialog.open && dialogKey==='compare') drawComparison();
}
function compare() {
  modal('Bandingkan kuota',{key:'compare'});
  drawComparison();
}
function drawComparison() {
  const body=$('#body');
  const focus=document.activeElement.dataset.account;
  const row=el('div','compare-row compare-label');
  for(const name of ['Akun','Sisa 5 jam','Sisa mingguan','Akhir periode','']) row.append(el('span','',name));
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
      item.append(el('small','',w?.reset?date(w.reset)+' · '+clock(w.reset):'—'));
      b.append(item);
    }
    const end=p.manualDate?Date.parse(p.manualDate):p.period;
    const period=el('span','',end?date(end,true):'—');
    if (p.manualDate)period.append(el('small','','Manual'));
    b.append(period,svg(active?'check':'arrow-right'));
    body.append(b);
    if (p.id===focus) b.focus({preventScroll:true});
  }
  paragraph(body,'Pilih baris untuk pindah akun. Waktu di bawah persentase menunjukkan jadwal reset dalam WIB.');
}
function drawStatus() {
  const p=current(),tab=selected();
  $('.led').className='led '+(p.error?'warn':p.status==='ready'?'on':'');
  $('#identity').textContent=p.name;
  const pwd=tab?.dir||state.folder;
  $('#pwd').textContent=pwd;
  $('#pwd').title=pwd;
  $('#folder span').textContent=state.folder.split(/[\\/]/).filter(Boolean).pop()||state.folder;
  $('#folder').title='Folder terminal baru · '+state.folder;
  const cap=$('#capacity');
  if (updateLauncher(p,tab,codexVersion) && p.limits) {
    for(const [key,label] of [['five','5 jam'],['week','Mingguan']]) {
      const w=p.limits[key];
      cap.append(el('span',severity(w),label+' '+percent(w)));
    }
    cap.title=p.error?'Data lama. Refresh gagal.':'Sisa kuota '+p.name;
    if (p.error) cap.append(svg('triangle-alert'));
  }
}
async function switchTo(id) {
  if (id!==state.active) await api.choose(id);
  focusTerminal();
}

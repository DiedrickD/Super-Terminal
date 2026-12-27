'use strict';
// Every account in one list. The provider matters only when signing in.
const loginMethods={
  codex:[
    ['chatgpt','ChatGPT di browser','Plus, Pro, Business dan paket lain'],
    ['device','Kode perangkat','Masukkan kode di browser atau perangkat lain'],
    ['key','Kunci API OpenAI','Tagihan sesuai pemakaian'],
    ['token','Access token','Untuk ruang kerja yang menyediakannya']
  ],
  claude:[
    ['claude-login','Langganan Claude','Pro, Max, Team atau Enterprise'],
    ['claude-login-console','Anthropic Console','Tagihan API sesuai pemakaian'],
    ['claude-login-sso','SSO organisasi','Lewat penyedia identitas kantor']
  ],
  antigravity:[
    ['antigravity-login','Google di browser','Akun Google di browser ini'],
    ['antigravity-login-code','Tautan dan kode','Buka tautan di perangkat lain, lalu tempel kodenya']
  ]
};
function login(p) {
  if (state.login) return waiting();
  const open=p?forProfile(p.id).filter(t=>!t.exited):[];
  let method,provider=p?.provider||'codex';
  const body=modal(p?'Masuk ke '+accountName(p):'Tambah akun',{
    key:'login',ok:'Lanjut',submit:async()=>{
      const name=input.value;
      for(const t of open){if(!t.exited)await api.close(t.id);dispose(t);}
      if(method==='chatgpt')return api.login({id:p?.id,name,privateWindow:box.checked});
      if(method==='key'||method==='token') {
        const value=key.value;
        key.value='';
        await api.keyLogin({id:p?.id,name,key:value,token:method==='token'});
        return notice('Akun terhubung.');
      }
      const id=provider==='antigravity'?'antigravity':p?.id||await api.addAccount({provider,name});
      dialog.close();
      fire(openTab)({kind:method==='device'?'codex-login-code':method,account:id});
    }
  });
  const tabs=el('div','choices');
  tabs.setAttribute('role','group');
  if(!p) {
    for(const [id,info] of Object.entries(providers)) {
      const b=button(info.name,info.icon,()=>{provider=id;draw();},'btn');
      b.dataset.provider=id;
      tabs.append(b);
    }
    body.append(tabs);
  }
  if(open.length)body.append(el('p','warning',open.length+' terminal akun ini akan ditutup saat kamu melanjutkan.'));
  const list=el('div','methods');
  body.append(list);
  const named=el('div');
  const input=field(named,'nickname','Nama akun (opsional)','');
  input.placeholder='Contoh: Pribadi';
  const secret=el('div');
  const key=field(secret,'secret','Kunci','','password');
  const box=el('input'),privacy=el('label','check');
  box.type='checkbox';
  box.checked=edge;
  privacy.append(box,'Buka di Edge InPrivate untuk memilih akun lain');
  const info=el('p','note');
  body.append(named,secret,privacy,info);
  function sync() {
    const keyed=method==='key'||method==='token';
    secret.hidden=!keyed;
    key.required=keyed;
    named.hidden=!!p||provider==='antigravity';
    privacy.hidden=method!=='chatgpt'||!edge;
    info.textContent=keyed?'Kunci dikirim langsung ke Codex CLI dan disimpan Codex di folder profil ini, bukan oleh Super Terminal.':
      provider==='antigravity'?'Antigravity menyimpan satu akun untuk setiap pengguna Windows. Masuk lagi akan menggantikan akun sebelumnya.':
      method==='claude-login-console'?'Sebagian login Console disimpan Claude untuk seluruh pengguna Windows, jadi bisa berlaku di akun Claude lain.':
      'Masukkan kata sandi dan OTP hanya di halaman resmi.'+(p?.id==='default'||p?.id==='claude'?' Akun Utama juga dipakai oleh CLI di luar aplikasi ini.':'');
  }
  function draw() {
    for(const b of tabs.children)b.setAttribute('aria-pressed',String(b.dataset.provider===provider));
    let options=loginMethods[provider];
    if(p?.provider==='codex')options=options.filter(([id])=>['key','token'].includes(id)===!!p.api);
    method=options[0][0];
    list.replaceChildren(...options.map(([id,title,note])=>{
      const row=el('label','method'),radio=el('input');
      radio.type='radio';radio.name='method';radio.value=id;radio.checked=id===method;
      radio.onchange=()=>{method=id;sync();};
      const text=el('span','',title);
      text.append(el('small','',note));
      row.append(radio,text);
      return row;
    }));
    sync();
  }
  draw();
}
function waiting() {
  if (!state.login || (dialog.open && dialogKey==='waiting')) return;
  const body=modal('Menunggu login',{key:'waiting',ok:'Sembunyikan'});
  paragraph(body,'Selesaikan login untuk '+state.login.name+' di browser. Akun langsung muncul di daftar setelah terhubung.');
  const id=state.login.id;
  if(state.login.draft) paragraph(body,'Kalau login dibatalkan, akun ini hilang dari daftar.');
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
  const input=field(body,'nickname','Nama akun',p.name);
  input.required=true;
  input.focus();input.select();
  const manual=field(body,'period','Tanggal akhir periode manual (opsional)',p.manualDate,'date');
  if (p.provider==='claude') manual.previousSibling.remove(),manual.remove();
  else paragraph(body,p.period ?
    'Sesi Codex mencatat akhir periode pada '+date(p.period,true)+' pukul '+clock(p.period)+' WIB. Kosongkan tanggal manual untuk memakai tanggal ini.' :
    'Tanggal otomatis tidak tersedia. Kamu bisa mengisi tanggal dari pengaturan tagihan ChatGPT.');
  if (p.id==='default') paragraph(body,'Akun ini memakai login yang sama dengan Codex di luar aplikasi ini.');
  else if (p.id!=='claude') body.append(button('Keluar dari akun','log-out',()=>remove(p),'link danger'));
}
/** Sign out keeps the profile. Delete is only for extra accounts that are already signed out. */
function remove(p,drop=false) {
  p=account(p.id);
  if(!p||p.removing)return;
  const name=accountName(p),count=p.running,pending=state.login?.id===p.id;
  drop=drop||p.draft;
  const [title,ok]=p.draft?['Batalkan login '+name+'?','Batalkan login']:drop?['Hapus '+name+' dari aplikasi?','Hapus akun']:
    ['Keluar dari '+name+'?',count?'Tutup terminal dan keluar':'Keluar'];
  const body=modal(title,{key:'remove',ok,negative:true,submit:async()=>{
    await api.remove({id:p.id,closeTabs:count>0,keep:!drop});
    for(const tab of forProfile(p.id))dispose(tab);
    if(state.last===p.id&&usable().length)choose(usable()[0].id);
    notice(drop?name+' dihapus.':'Kamu sudah keluar dari '+name+'.');
  }});
  if(pending)paragraph(body,'Login di browser akan dibatalkan.');
  if(count)body.append(el('p','warning',count+' terminal akun ini akan ditutup.'));
  if(drop&&!p.draft)paragraph(body,'Percakapan akun ini tidak lagi muncul di daftar Pekerjaan. Akun di '+providers[p.provider].name+' tidak ikut terhapus.');
  else if(!drop)paragraph(body,(isBuiltin(p)?'CLI di luar aplikasi ini ikut keluar, karena memakai login yang sama. ':'')+'Percakapan tetap tersimpan. Untuk masuk lagi, klik + di samping Akun lalu pilih profil ini.');
  $('#buttons button')?.focus();
}
const isBuiltin=p=>['default','claude','antigravity'].includes(p.id);
const expiryGraceMs=48*60*60*1000;
const freshnessMs=5*60*1000;
function manualReset(p,now) {
  const {count,expiresAt}=p.limits?.resets||{};
  if(p.status!=='ready'||p.provider!=='codex'||p.error||!p.checked||now>=p.checked+freshnessMs||
    !Number.isSafeInteger(count)||count<0||(expiresAt&&expiresAt<=now))return null;
  // Only an estimate. The official usage screen confirms redemption. Plans other than these share just the weekly limit.
  const covered=p.plan==='plus'?[p.limits.five,p.limits.week]:[p.limits.week];
  const threshold=expiresAt && expiresAt-now<=expiryGraceMs?100:80;
  const usable=count>0 && covered.some(w=>
    w && (!w.reset||w.reset>now) && Number.isFinite(w.remaining) && w.remaining<threshold);
  return {count,usable,expiresAt};
}
function severity(w) {return !w?'':w.remaining<=10?'critical':w.remaining<=25?'low':'';}
function percent(w) {return w ? w.remaining.toLocaleString('id-ID',{maximumFractionDigits:1})+'%' : '?';}
const soon=(ms,now)=>ms<=now?'…':ms-now<86400000?clock(ms):date(ms);
function bar(name,w,now) {
  const row=el('span','bar '+severity(w),name),track=el('span','track'),fill=el('span');
  fill.style.width=(w?.remaining||0)+'%';
  track.append(fill);
  row.append(track,el('b','',percent(w)),el('em','',w?.reset?soon(w.reset,now):''));
  return row;
}
const planName=p=>!p.plan||p.plan==='unknown'?'':p.plan==='api'?'API':p.plan[0].toUpperCase()+p.plan.slice(1);
const liveTabs=id=>forProfile(id).filter(t=>!t.exited);
const signedOut=p=>p.status==='signedOut'&&!p.busy;

/** One click: the account becomes active and its latest terminal appears, or a new one opens. */
function useAccount(p) {
  if(p.draft||state.login?.id===p.id)return waiting();
  if(p.removing)return;
  if(signedOut(p)&&!liveTabs(p.id).length)return login(p);
  choose(p.id);
  const last=liveTabs(p.id).sort((a,b)=>b.seen-a.seen)[0];
  return last?showTab(last):spawn(p.id);
}
function choose(id) {
  if(state.last===id)return;
  state.last=id;
  drawAccounts();
  api.choose(id).catch(failed);
}
function spawn(id=state.last) {
  const p=usable().find(p=>p.id===id)||usable().find(p=>p.status==='ready')||usable()[0];
  if(!p)return login();
  choose(p.id);
  return openTab({kind:'agent',account:p.id,model:modelOf(p.id),...takeProof()});
}
/** Redeeming stays in the official screens, because it spends something that cannot be returned. */
async function redeem(p) {
  await spawn(p.id);
  notice('Di terminal '+accountName(p)+', ketik /usage lalu pilih Redeem reset.');
}
function accountMenu(p,anchor) {
  const reset=manualReset(p,Date.now());
  popup(anchor,[
    ['Terminal baru dengan pilihan…','plus',()=>newTerminal(p.id)],
    reset?.usable&&['Pakai reset ('+reset.count+' tersedia)…','rotate-cw',()=>redeem(p)],
    ['Perbarui kuota','refresh-cw',()=>api.refresh(p.id)],
    p.provider!=='antigravity'&&(p.id!=='claude')&&['Pengaturan akun','settings-2',()=>edit(p)],
    p.provider==='codex'&&['Penggunaan di web','arrow-up-right',()=>api.usage()],
    p.provider==='codex'&&['Langganan di web','arrow-up-right',()=>api.billing()],
    p.status!=='missing'&&['Masuk ulang','log-in',()=>login(p)],
    p.status!=='missing'&&['Keluar','log-out',()=>remove(p),'danger']
  ]);
}
/** Only accounts that can be used right now, or that are busy signing in or out. */
const listed=()=>state.accounts.filter(p=>usable().includes(p)||p.draft||p.removing||state.login?.id===p.id||liveTabs(p.id).length);
function addAccount() {
  if(state.login)return waiting();
  const rows=listed();
  const saved=state.accounts.filter(p=>p.status==='signedOut'&&!rows.includes(p));
  if(!saved.length)return login();
  const entries=[['Tambah akun baru','plus',()=>login()]];
  for(const p of saved) {
    const name=accountName(p),provider=providers[p.provider].name;
    const label=name===provider?name:name+' · '+provider;
    entries.push(['Masuk ke '+label,'log-in',()=>login(p)]);
    // A rejected session can still have credentials that the CLI needs to clear.
    if(p.reason)entries.push(['Keluar dari '+label,'log-out',()=>remove(p),'danger']);
    if(!isBuiltin(p))entries.push(['Hapus '+label,'x',()=>remove(p,true),'danger']);
  }
  popup($('#add'),entries);
}
function accountRow(p,n,now) {
  const row=el('div','acct'+(state.last===p.id?' on':'')+(p.error||p.status==='offline'?' stale':'')+(p.status==='signedOut'||p.status==='missing'?' off':''));
  row.dataset.id=p.id;
  const b=button('','',()=>useAccount(p),'pick'),who=el('span','who'),name=accountName(p),tabs=liveTabs(p.id);
  who.append(el('span','',name));
  const blocked=p.limits?.blocked,pending=state.login?.id===p.id;
  const note=p.removing?'sedang keluar…':pending?'menunggu login':p.status==='signedOut'?(p.busy?'memeriksa…':'belum masuk'):p.status==='missing'?'CLI belum terpasang':
    p.status==='checking'?'memeriksa…':p.status==='offline'?'tidak terhubung':p.status==='other'?'belum didukung':blocked?(p.provider==='codex'?'dibatasi OpenAI':'kuota habis'):planName(p);
  if(name!==providers[p.provider].name&&p.provider!=='codex')who.append(el('small','',providers[p.provider].name));
  if(note)who.append(el('small',blocked?'bad':'',note));
  b.append(who);
  const lines=[];
  if(p.limits&&p.status!=='signedOut') {
    b.append(bar('5 jam',p.limits.five,now),bar('Minggu',p.limits.week,now));
    const reset=manualReset(p,now),end=p.manualDate?Date.parse(p.manualDate):p.period;
    if(end){lines.push('Periode sampai '+date(end));if(!blocked&&p.status==='ready')who.append(el('small','','s.d. '+date(end)));}
    if(reset?.count){lines.push(reset.count+(reset.usable?' reset bisa dipakai sekarang (klik kanan → Pakai reset)':' reset tersimpan, belum bisa dipakai')+(reset.expiresAt?', berlaku sampai '+date(reset.expiresAt)+' '+clock(reset.expiresAt):''));who.append(el('small','saved'+(reset.usable?' usable':''),'↻'+reset.count));}
  }
  b.setAttribute('aria-pressed',String(state.last===p.id));
  const resets=[['5 jam',p.limits?.five],['Mingguan',p.limits?.week]].filter(([,w])=>w?.reset).map(([k,w])=>k+' reset '+date(w.reset)+' '+clock(w.reset));
  b.title=[name+(n<9?' (Alt+'+(n+1)+')':''),p.email,...resets,...lines,p.checked&&'Dicek '+clock(p.checked),p.provider==='claude'&&p.limits&&p.error,
    signedOut(p)?'Klik untuk masuk':tabs.length?'Klik: buka terminal terakhirnya':'Klik: buka terminal baru'].filter(Boolean).join('\n');
  row.oncontextmenu=e=>{e.preventDefault();accountMenu(p,row);};
  row.append(b);
  const side=el('span','side');
  if(pending)side.append(button('Lihat','',waiting,'enter'));
  else if(signedOut(p))side.append(button('Masuk','',()=>login(p),'enter'));
  else if(!p.removing&&p.status!=='missing') {
    side.append(hint(button('','plus',()=>spawn(p.id),'icon'),'Terminal baru di '+name));
    const more=hint(button('','ellipsis',()=>accountMenu(p,more),'icon menu'),'Menu '+name);
    side.append(more);
  }
  row.append(side);
  return row;
}
/** Every quota stays in view: when the full rows do not fit, each account takes one line. */
let densityKey='';
function density() {
  const side=$('#side'),box=$('#accounts'),key=[innerHeight,innerWidth,panes.size,box.childElementCount,box.querySelectorAll('.bar').length].join();
  if(key===densityKey||!box.childElementCount)return;
  densityKey=key;
  side.style.setProperty('--least',Math.min(panes.size,2.5)*42+'px');
  side.classList.remove('dense');
  side.classList.toggle('dense',box.scrollHeight>box.clientHeight+1);
}
addEventListener('resize',density);
function drawAccounts() {
  if(!state)return;
  const now=Date.now(),box=$('#accounts');
  const key=JSON.stringify([state.accounts,state.last,state.login?.id,Math.floor(now/60000),state.accounts.map(p=>liveTabs(p.id).length)]);
  $('#refresh').classList.toggle('busy',state.accounts.some(p=>p.busy&&state.login?.id!==p.id));
  $('#folder .two span').textContent=shortPath(state.folder)||state.folder;
  $('#folder').title='Terminal baru dibuka di '+state.folder;
  if(box.dataset.key===key)return density();
  box.dataset.key=key;
  const active=document.activeElement?.closest?.('.acct'),which=active&&(document.activeElement.classList.contains('pick')?'.pick':'.side button');
  const top=box.scrollTop;
  const rows=listed();
  box.replaceChildren(...rows.map((p,n)=>accountRow(p,n,now)));
  if(!rows.length)box.append(el('p','none',state.accounts.some(p=>p.status==='checking'||p.busy)?'Memeriksa akun…':'Belum ada akun yang masuk. Klik + untuk menambah akun.'));
  density();
  box.scrollTop=top;
  if(active)[...box.children].find(r=>r.dataset.id===active.dataset.id)?.querySelector(which)?.focus({preventScroll:true});
}
$('#add').onclick=fire(addAccount);
$('#refresh').onclick=fire(()=>api.refresh());
$('#folder').onclick=()=>popup($('#folder'),[...new Set([state.folder,...work.folders])].slice(0,10).map(p=>[shortPath(p)||p,p===state.folder?'check':'folder',()=>api.useFolder(p)])
  .concat([['Pilih folder lain…','folder-open',()=>api.folder()]]));

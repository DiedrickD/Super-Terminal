'use strict';
// One list for every conversation. A row opens details, and details have one main button.
let work={rows:[],folders:[]}, loaded=false, query='', filter='', only='', picked='', choiceOf={};
const open=new Set(), closed=new Map(), starting=new Set();
const groups=[['block','Terblokir'],['need','Butuh kamu'],['new','Hasil baru'],['run','Berjalan'],['later','Lanjut nanti'],['stop','Dihentikan'],['recent','Baru dikerjakan'],['open','Belum selesai'],['done','Selesai'],['chat','Obrolan']];
const groupName=new Map(groups),pageSize=40;
const rowOf=key=>work.rows.find(r=>r.key===key);
const named=r=>r.project==='Lainnya'?'':r.project;
const tabOf=key=>[...panes.values()].find(t=>t.session===key&&!t.exited);

const crashOf=key=>[...panes.values()].find(t=>t.session===key&&t.exited&&t.activity==='error');
const recentMs=3*3600000;
const recent=r=>r.answered&&r.seen&&Date.now()-r.seen<recentMs;
/** Tell the app that a result was read. It then stays under "Baru dikerjakan" for three hours. */
const saw=(id,fresh=false)=>{if(id)api.seen({id,fresh}).catch(()=>{});};
/** Where a conversation belongs: what the user or an interruption decided comes before the usual state. */
function standing(r) {
  const found=position(r),[kind]=found,t=tabOf(r.key);
  if(['run','new'].includes(kind)||kind==='need'&&t&&(t.why||['waiting','error'].includes(t.activity)))return found;
  if(r.later)return ['later','Kamu mau melanjutkan ini nanti'];
  if(['need','block'].includes(kind))return found;
  if(r.stopped)return ['stop','Dihentikan sebelum selesai'];
  if(kind==='done'&&recent(r))return ['recent','Baru dikerjakan'];
  return found;
}
/** Running comes only from a live process or a transcript that is still growing, never from a model. */
function position(r) {
  const t=tabOf(r.key),settled=r.fresh||r.manual;
  if(t) {
    let live=t.activity||'open';
    // Antigravity reports nothing, so its transcript is the only signal.
    if(live==='open'&&t.provider==='antigravity'&&r.at>t.started)live=r.answered?'done':'running';
    if(live==='running')return t.why?['need',t.why]:['run','Sedang berjalan'];
    if(live==='waiting')return ['need',t.why||'Menunggu jawabanmu'];
    if(live==='error')return ['need',t.why||'Berhenti karena error'];
    if(r.status==='blocked')return ['block',r.blocker||'Terblokir'];
    if(r.ask)return ['need',r.ask];
    if(live==='done'&&!t.read)return ['new','Baru selesai menjawab'];
  } else if(!r.answered&&!r.manual&&Date.now()-r.at<180000&&!(Math.max(closed.get(r.key)||0,r.stopped||0)>r.at-5000))return ['run','Berjalan di jendela lain'];
  if(!t&&crashOf(r.key))return ['need','Terminalnya berhenti karena error'];
  if(r.status==='blocked')return ['block',r.blocker||'Terblokir'];
  if(r.ask&&Date.now()-r.at<3*86400000)return ['need',r.ask];
  if(r.status==='done')return ['done',r.note||'Selesai'];
  if(r.status==='chat')return ['chat','Obrolan'];
  if(r.status==='waiting'&&Date.now()-r.at<3*86400000)return ['need','Menunggu jawabanmu'];
  return ['open',r.answered||r.manual?'Belum selesai':'Terputus di tengah'];
}
const rank=r=>({tinggi:0,sedang:1,rendah:2})[r.level]??1;
const levelName={tinggi:'Penting',sedang:'',rendah:'Tidak mendesak'};
const blocked=()=>work.rows.filter(r=>standing(r)[0]==='block');
const inProject=r=>!filter||(filter==='chat'?r.status==='chat':filter==='Lainnya'?(!r.project||r.project==='Lainnya')&&r.status!=='chat':r.project===filter);
/** Whether `word` is the start of `text` with at most `limit` typos: a wrong, missing, extra or swapped letter. */
function near(word,text,limit) {
  let old=[],row=Array.from({length:word.length+1},(_,i)=>i);
  for(let j=1;j<=Math.min(text.length,word.length+limit);j++) {
    const next=[j];
    for(let i=1;i<=word.length;i++) {
      next[i]=Math.min(row[i]+1,next[i-1]+1,row[i-1]+(word[i-1]!==text[j-1]));
      if(i>1&&j>1&&word[i-1]===text[j-2]&&word[i-2]===text[j-1])next[i]=Math.min(next[i],old[i-2]+1);
    }
    if(next[word.length]<=limit)return true;
    if(Math.min(...next)>limit)return false;
    [old,row]=[row,next];
  }
  return false;
}
/** Items that contain every word. Only when there are none, words with a typo count too. */
function search(items,input,textOf) {
  const words=input.toLowerCase().split(/\s+/).filter(Boolean),texts=items.map(i=>textOf(i).toLowerCase());
  const exact=items.filter((_,n)=>words.every(w=>texts[n].includes(w)));
  if(exact.length||!words.some(w=>w.length>3))return exact;
  return items.filter((_,n)=>{
    const parts=[...new Set(texts[n].split(/[^\p{L}\p{N}]+/u))];
    return words.every(w=>texts[n].includes(w)||w.length>3&&parts.some(p=>(w[0]===p[0]||w[1]===p[0]||w[0]===p[1])&&near(w,p,w.length>7?2:1)));
  });
}
const rowText=r=>[r.blocker,r.ask,r.title,r.project,r.prompt,r.now,r.next,r.folder,proofs[r.key]?.code].join(' ');
function drawChips(room=4) {
  const last=new Map();
  for(const r of work.rows)if(r.project&&r.project!=='Lainnya'&&r.status!=='chat'&&!last.has(r.project))last.set(r.project,r.at);
  const names=[...last.keys()],shown=names.slice(0,room);
  if(filter&&!['chat','Lainnya'].includes(filter)&&!shown.includes(filter)&&names.includes(filter))shown[Math.max(0,room-1)]=filter;
  const rest=names.filter(n=>!shown.includes(n));
  const chip=(text,on,run,cls='')=>{
    const b=button(text,'',()=>{run();open.clear();drawWork();},'chip '+cls);
    b.setAttribute('aria-pressed',String(on));
    return b;
  };
  // What waits for the user narrows the chosen project. A second click clears it.
  const here=work.rows.filter(inProject),waits=(kind,name,cls,extra=0)=>{
    const count=here.filter(r=>standing(r)[0]===kind).length+extra;
    return count||only===kind?[chip(name+' '+count,only===kind,()=>{only=only===kind?'':kind;},cls)]:[];
  };
  const more=button('Lainnya','chevron-down',()=>popup(more,[...rest,'Lainnya','chat'].map(id=>
    [id==='chat'?'Obrolan':id==='Lainnya'?'Tanpa proyek':id,'',()=>{filter=id;open.clear();drawWork();}])),'chip');
  more.setAttribute('aria-pressed',String(['chat','Lainnya'].includes(filter)));
  if(filter==='chat')more.firstChild.nextSibling.textContent='Obrolan';
  const box=$('#chips');
  box.replaceChildren(chip('Semua',!filter&&!only,()=>{filter=only='';}),...waits('block','Terblokir','stuck'),...waits('need','Butuh kamu','wait',filter?0:accountAlerts().length),
    ...waits('later','Lanjut nanti',''),...waits('stop','Dihentikan',''),...waits('recent','Baru dikerjakan',''),
    ...shown.map(n=>chip(n,filter===n,()=>{filter=filter===n?'':n;})),more);
  // Whole names only: what does not fit moves into the menu.
  if(room>1&&box.scrollWidth>box.clientWidth)drawChips(room-1);
}
function workRow(r,kind,label) {
  const b=button('','',()=>pick(r.key),'row '+kind);
  b.dataset.key=r.key;
  b.title=groupName.get(kind);
  b.setAttribute('aria-pressed',String(r.key===picked));
  const text=['run','new','block','stop'].includes(kind)||kind==='need'&&label!=='Menunggu jawabanmu'?label:kind==='done'?r.note||r.now:r.next||r.now||label;
  const time=el('time','',ago(r.at));
  time.title=date(r.at,true)+' '+clock(r.at);
  const note={recent:['dibuka',r.seen],later:['ditunda',r.later],stop:['berhenti',r.stopped],open:recent(r)&&['dibuka',r.seen]}[kind];
  const tag=kind==='block'&&levelName[r.level]?[el('em','level '+r.level,levelName[r.level])]:note?[el('em','level',note[0]+' '+ago(note[1]))]:[];
  b.append(mark(kind),two(r.title||'Tanpa judul',...(named(r)?[el('b','',r.project),' · ']:[]),text),...tag,time);
  b.ondblclick=fire(()=>resume(r));
  return b;
}
/** Account problems that stop work, each with the one click that solves it. */
function accountAlerts() {
  const now=Date.now(),list=[],ready=state.accounts.filter(p=>p.status==='ready'&&!p.limits?.blocked);
  const best=ready.filter(p=>p.limits?.five).sort((a,b)=>Math.min(b.limits.five.remaining,b.limits.week?.remaining??100)-Math.min(a.limits.five.remaining,a.limits.week?.remaining??100))[0];
  for(const p of state.accounts) {
    if(p.removing||p.draft||state.login?.id===p.id)continue;
    const used=p.id===state.last||liveTabs(p.id).length>0,name=accountName(p),reset=manualReset(p,now);
    if(signedOut(p)&&liveTabs(p.id).length)list.push([name+' perlu masuk lagi','Klik untuk masuk',()=>login(p)]);
    else if(p.status==='other'&&used)list.push([name+' belum didukung',p.error||'Periksa cara masuk akun ini',()=>login(p)]);
    else if(p.limits?.blocked&&used)list.push([name+' sedang dibatasi',reset?.usable?'Ada reset yang bisa dipakai. Klik untuk membukanya di web':best?'Klik untuk pindah ke '+accountName(best)+', sisa '+percent(best.limits.five):'Tunggu sampai kuotanya kembali',
      reset?.usable?()=>api.usage():best?()=>useAccount(best):()=>api.refresh(p.id)]);
  }
  return list;
}
function alertRow([title,sub,run]) {
  const b=button('','',run,'row alert need');
  b.append(mark('need'),two(title,sub));
  return b;
}
function drawWork() {
  const chip=[...$('#chips').children].indexOf(document.activeElement);
  drawChips();
  if(chip>=0)$('#chips').children[Math.min(chip,$('#chips').childElementCount-1)]?.focus();
  const rows=(query?search(work.rows,query,rowText):work.rows).filter(inProject);
  const shown=[];
  for(const r of rows) {
    const [kind,label]=standing(r);
    if(only?kind!==only:kind==='chat'&&!query&&filter!=='chat')continue;
    shown.push([r,kind,label]);
  }
  // Newest first, under one heading per day. The icon and the filters above show the status.
  shown.sort(([a],[b])=>b.at-a.at);
  const list=$('#list'),nodes=[];
  const alerts=query||filter||only&&only!=='need'?[]:accountAlerts();
  const heading=(name,count)=>{const head=el('h2','',name);head.append(el('span','',count));return head;};
  if(alerts.length)nodes.push(heading('Akun',alerts.length),...alerts.map(alertRow));
  const now=Date.now(),today=date(now,true),yesterday=date(now-86400000,true),perDay=new Map();
  const dayOf=r=>date(r.at,true);
  for(const [r] of shown)perDay.set(dayOf(r),(perDay.get(dayOf(r))||0)+1);
  const full=query||only||open.has('all');
  let last='';
  for(const row of full?shown:shown.slice(0,pageSize)) {
    const day=dayOf(row[0]);
    if(day!==last)nodes.push(heading(day===today?'Hari ini':day===yesterday?'Kemarin':date(row[0].at),perDay.get(day)));
    last=day;
    nodes.push(workRow(...row));
  }
  if(!full&&shown.length>pageSize)nodes.push(button('Tampilkan '+(shown.length-pageSize)+' lagi','',()=>{open.add('all');drawWork();},'link more'));
  if(!nodes.length) {
    const p=el('p','empty',!loaded?'Membaca riwayat…':only&&!query?(only==='block'?'Tidak ada yang terblokir. ':only==='need'?'Tidak ada yang menunggu kamu. ':'Tidak ada pekerjaan dengan status ini. '):query||filter?'Tidak ditemukan. ':'Belum ada pekerjaan. Klik akun di kiri untuk mulai.');
    if(loaded&&(query||filter||only))p.append(button('Hapus filter','',()=>{query=filter=only='';$('#search').value='';drawWork();},'link'));
    nodes.push(p);
  }
  const focus=document.activeElement?.closest?.('.row')?.dataset.key,top=list.scrollTop;
  list.replaceChildren(...nodes);
  list.scrollTop=top;
  if(focus)[...list.querySelectorAll('.row')].find(n=>n.dataset.key===focus)?.focus({preventScroll:true});
  const box=$('#writer');
  box.replaceChildren();
  if(state.writer==null)box.append(button('Aktifkan rekap otomatis','',()=>settings(true),'link'));
  else if(work.error)box.append(button('Rekap gagal diperbarui','triangle-alert',()=>settings(),'link'));
  else if(state.writer&&work.left)box.append('Merapikan '+work.left+' judul…');
  drawDetail();
  drawSide();
}
function pick(key) {
  if(rowOf(key))saw(key,standing(rowOf(key))[0]==='new');
  picked=key;
  document.body.classList.toggle('reading',!!key);
  for(const n of document.querySelectorAll('.row'))n.setAttribute('aria-pressed',String(n.dataset.key===key));
  drawDetail();
  if(key)$('#detail').scrollTop=0;
}
/** The original account when it is signed in, otherwise the active one. */
const ableFor=r=>[r.account,state.last].find(id=>usable().some(p=>p.id===id))||usable()[0]?.id||'';
function projectBrief(list) {
  const box=el('div','brief'),count=new Map();
  for(const r of list){const k=standing(r)[0];count.set(k,(count.get(k)||0)+1);}
  box.append(el('h1','',filter),el('p','standing',groups.filter(g=>count.has(g[0])).map(g=>count.get(g[0])+' '+g[1].toLowerCase()).join(' · ')));
  const stuck=list.filter(r=>standing(r)[0]==='block').sort((a,b)=>rank(a)-rank(b));
  if(stuck.length)box.append(el('h3','stuck','Yang menghalangi'),...stuck.map(r=>button(r.blocker,'',()=>pick(r.key),'link')));
  const next=list.filter(r=>r.next&&['need','new','open'].includes(standing(r)[0])).slice(0,6);
  if(next.length)box.append(el('h3','','Langkah berikutnya'),...next.map(r=>button(r.next,'',()=>pick(r.key),'link')));
  return box;
}
function drawDetail() {
  const pane=$('#detail'),r=rowOf(picked);
  if(!r) {
    document.body.classList.remove('reading');
    const list=filter&&filter!=='chat'?work.rows.filter(r=>(named(r)||'Lainnya')===filter):[];
    const key='idle'+!work.rows.length+JSON.stringify(list.map(r=>[r.key,r.next,standing(r)]));
    if(pane.dataset.key!==key) {
      pane.dataset.key=key;
      pane.classList.add('idle');
      const nodes=[el('div','sky'),el('p','empty',work.rows.length?'Pilih pekerjaan untuk melihat posisi terakhirnya.':'Klik akun di kiri untuk mulai.')];
      if(list.length)nodes.unshift(projectBrief(list));
      pane.replaceChildren(...nodes);
    }
    if(view==='home')space.show(pane.querySelector('.sky'));
    return;
  }
  const [kind,label]=standing(r),live=tabOf(r.key);
  const age=pane.querySelector('.standing');
  if(age&&pane.dataset.row===r.key)age.lastChild.textContent=age.dataset.short+[named(r),ago(r.at)].filter(Boolean).map(x=>' · '+x).join('');
  // Keep the account and model being chosen while other work changes.
  const key=JSON.stringify([r,kind,label,!!live,proofs[r.key],state.accounts.map(p=>[p.id,p.name,p.email,p.status])]);
  if(pane.dataset.key===key)return;
  pane.dataset.key=key;
  pane.dataset.row=r.key;
  pane.classList.remove('idle');
  const nodes=[button('Pekerjaan','arrow-left',()=>pick(''),'link back'),el('h1','',r.title||'Tanpa judul')];
  const line=el('div','standing');
  const short=kind==='need'?'Butuh kamu':kind==='block'?['Terblokir',levelName[r.level]?.toLowerCase()].filter(Boolean).join(', '):label;
  line.dataset.short=short;
  line.append(mark(kind),[short,named(r),ago(r.at)].filter(Boolean).join(' · '));
  nodes.push(line);
  if(kind==='need') {
    const box=el('div','needs');
    box.append(el('h3','','Yang perlu kamu lakukan'),el('p','',label));
    nodes.push(box);
  }
  const say=(title,text,cls='')=>text&&nodes.push(el('h3','',title),el('p',cls,text));
  if(kind==='block') {
    const box=el('div','needs block');
    box.append(el('h3','','Yang menghalangi'),el('p','',label));
    nodes.push(box);
    say('Yang perlu kamu lakukan',r.ask);
    say('Yang tertunda',r.impact);
  }
  say('Terakhir kamu minta',r.prompt,'prompt');
  say('Posisi terakhir',r.now||(r.answered?'':'Agen belum menjawab.'));
  say('Berikutnya',r.next);
  const evidence=proofBox(r);
  if(evidence)nodes.push(evidence);
  const go=el('div','go');
  if(live&&kind==='block')go.append(button('Sudah beres, lanjutkan','',()=>unblock(live),'btn primary'),button('Buka terminal','square-terminal',()=>showTab(live),'btn'));
  else if(live)go.append(button('Buka terminal','square-terminal',()=>showTab(live),'btn primary'));
  else {
    if(choiceOf.key!==r.key)choiceOf={key:r.key,account:ableFor(r)};
    const from=ableFor(r);
    const info=el('p','note');
    const main=button('Lanjutkan','',()=>resume(r),'btn primary');
    const chooser=picker(go,{value:choiceOf.account||from,model:choiceOf.model,change:sync});
    function sync() {
      choiceOf={key:r.key,account:chooser.account(),model:chooser.model()};
      const p=account(choiceOf.account),same=choiceOf.account===r.account&&!r.gone;
      info.classList.toggle('warn',kind==='run');
      info.textContent=kind==='run'?'Percakapan ini masih aktif di jendela lain. Lanjutkan di sana supaya tidak bentrok.':
        same?'Melanjutkan percakapan aslinya.':
        (r.gone&&choiceOf.account===r.account?'Folder asalnya sudah dihapus. ':'')+'Membuka percakapan baru. Ringkasan, prompt terakhir, dan kondisi folder ikut dibawa.';
      const old=account(r.account);
      if(p&&old&&old!==p&&signedOut(old))info.textContent=accountName(old)+' belum masuk, jadi pekerjaan ini dilanjutkan dengan '+accountName(p)+' di percakapan baru.';
      main.textContent=!p?'Masuk dulu':kind==='block'?'Sudah beres, lanjutkan':'Lanjutkan';
      main.title=kind==='block'?'Agen diminta mengecek lagi, lalu meneruskan pekerjaannya':'';
      main.onclick=fire(()=>p?resume(r,kind==='block'):login(old));
    }
    sync();
    go.append(info,main);
  }
  const tools=el('div','tools');
  const done=r.status==='done';
  if(kind!=='run')tools.append(button(done?'Buka lagi':'Tandai selesai',done?'rotate-cw':'check',()=>api.mark({id:r.key,status:done?'open':'done'}),'link'));
  if(kind!=='run')tools.append(laterButton(r));
  tools.append(button('Ganti proyek','folder',()=>renameProject(r),'link'));
  go.append(tools);
  const info=el('details');
  info.append(el('summary','','Akun dan folder asal'),el('p','',(account(r.account)?accountLabel(account(r.account)):providers[r.provider].name)+'\n'+r.folder+(r.gone?' (sudah dihapus)':'')));
  const past=el('details');
  past.append(el('summary','','Semua prompt dan hasil'));
  past.ontoggle=fire(async()=>{
    if(!past.open)return pastOpen===r.key&&(pastOpen='');
    pastOpen=r.key;
    if(past.dataset.ready)return;
    past.dataset.ready='1';
    let rows;
    try{rows=await api.history({id:r.key});}
    catch(e){delete past.dataset.ready;past.open=false;throw e;}
    past.append(...rows.map(({turn:t},i)=>{
      const box=el('div','past');
      box.append(el('time','',date(t.at)+' '+clock(t.at)),turnText(t,!i));
      return box;
    }));
    if(!rows.length)past.append(el('p','','Transkripnya tidak terbaca.'));
  });
  // Stay open while the agent keeps working.
  past.open=pastOpen===r.key;
  go.append(past,info);
  pane.replaceChildren(...nodes,go);
}
let pastOpen='';
function laterButton(r) {
  const b=button(r.later?'Hapus pengingat':'Lanjut nanti','clock-3',async()=>{
    await api.later({id:r.key,on:!r.later});
    notice(r.later?'Pengingat dihapus.':'Disimpan di Lanjut nanti. Kamu diingatkan tiap 4 jam.');
  },'link');
  b.title=r.later?'Keluarkan dari Lanjut nanti':'Simpan di Lanjut nanti dan ingatkan saya';
  return b;
}
/** Same text as UNBLOCKED in core.rs, for a terminal that is already open. */
const unblockedText='Penghalang yang terakhir kamu sebut sudah saya bereskan. Cek lagi aksesnya, lalu lanjutkan pekerjaan yang tertahan. Kalau masih terhalang, sebutkan persisnya apa yang kurang.';
function unblock(t) {
  showTab(t);
  if(t.activity==='running')return notice('Agen masih bekerja.');
  t.term.paste(unblockedText);
  setTimeout(()=>{if(!t.exited)api.input({id:t.id,chunk:'\r'});},200);
}
async function resume(r,unblocked=false) {
  const live=tabOf(r.key);
  if(live)return showTab(live);
  if(choiceOf.key!==r.key)choiceOf={key:r.key,account:ableFor(r)};
  const {account:id,model}=choiceOf,p=account(id);
  if(standing(r)[0]==='run')return notice('Percakapan ini masih aktif di jendela lain.');
  await openTab({kind:'agent',account:id,model:model??modelOf(id),session:r.key,name:r.title,unblocked});
}
function renameProject(r) {
  const body=modal('Ganti proyek',{key:'rename',ok:'Simpan',submit:()=>api.rename({id:r.key,name:input.value,all:all.checked})});
  const input=field(body,'project-name','Nama proyek',r.project);
  input.maxLength=36;
  input.required=true;
  const names=[...new Set(work.rows.map(x=>x.project))].filter(n=>n&&n!==r.project).slice(0,6),box=el('div','tools');
  for(const n of names)box.append(button(n,'',()=>{input.value=n;},'chip'));
  body.append(box);
  const all=check(body,'Ganti untuk semua pekerjaan '+(r.project||'tanpa proyek'),'',false);
  all.parentElement.hidden=!r.project;
  input.focus();input.select();
}
async function newTerminal(id) {
  if(!usable().length)return login();
  const first=id||(account(state.last)?.status==='ready'?state.last:usable().find(p=>p.status==='ready')?.id||usable()[0].id);
  const body=modal('Terminal baru',{key:'new',ok:'Buka',submit:async()=>{
    const p=account(chooser.account());
    dialog.close();
    if(signedOut(p))return login(p);
    // Errors after this point belong in a notice, because the dialog is gone.
    fire(openTab)({kind:'agent',account:p.id,model:chooser.model(),folder:folder.select.value,...(evidence.checked?{proof:true,pdf:paper.checked}:{})});
    wantProof({on:false,pdf:false});
  }});
  const chooser=picker(body,{value:first});
  const paths=()=>[...new Set([state.folder,...work.folders])].map(p=>[p,shortPath(p)]);
  const folder=choice('Folder',[...paths(),['?','Pilih folder lain…']],state.folder,true);
  let before=folder.select.value;
  folder.select.title=before;
  folder.select.onchange=fire(async()=>{
    if(folder.select.value==='?') {
      folder.select.value=before;
      const path=await api.folder();
      if(!path)return;
      if(![...folder.select.options].some(o=>o.value===path))folder.select.add(new Option(shortPath(path),path),0);
      folder.select.value=path;
    }
    before=folder.select.title=folder.select.value;
  });
  body.append(folder.label);
  const evidence=check(body,'Minta bukti','Hasil yang diharapkan, screenshot, dan benchmark. Hanya untuk chat ini.',wanted.on);
  const paper=check(body,'Buat PDF','Dibuat otomatis dari bukti itu.',wanted.pdf);
  evidence.onchange=()=>{if(!evidence.checked)paper.checked=false;};
  paper.onchange=()=>{if(paper.checked)evidence.checked=true;};
  $('#buttons').prepend(button('PowerShell saja','',()=>{dialog.close();return openShell(folder.select.value);},'btn left'));
}
const openShell=folder=>openTab({kind:'shell',account:account(state.last)?.provider==='codex'?state.last:'default',folder});
/** Two lines per exchange: what was asked and what came back. Click to read all of it. */
function turnText(t,latest=true) {
  const box=el('dl');
  for(const [name,text] of [['Prompt',t.prompt],['Hasil',t.result||(t.finished?'Tidak ada teks jawaban.':latest?'Belum ada jawaban.':'Tidak ada jawaban terpisah, dilanjutkan di prompt berikutnya.')]]) {
    const body=el('dd','',text);
    body.onclick=()=>{if(!String(getSelection()))body.classList.toggle('full');};
    box.append(el('dt','',name),body);
    requestAnimationFrame(()=>{
      if(body.scrollHeight<=body.clientHeight+1)return;
      body.tabIndex=0;
      body.style.cursor='pointer';
      body.onkeydown=e=>{if(e.key==='Enter')body.onclick();};
    });
  }
  return box;
}
let day=0, journalAt=0;
const dayStart=n=>{const d=new Date();return new Date(d.getFullYear(),d.getMonth(),d.getDate()-n).getTime();};
async function drawJournal(quiet) {
  if(quiet&&(day||Date.now()-journalAt<4000))return;
  journalAt=Date.now();
  const shown=day,from=dayStart(day),box=$('#turns');
  $('#day').textContent=day===0?'Hari ini':day===1?'Kemarin':new Intl.DateTimeFormat('id-ID',{weekday:'long',day:'numeric',month:'short'}).format(from);
  $('#day-next').disabled=!day;
  if(!quiet){$('#day-note').textContent='Membaca…';box.replaceChildren();}
  let rows;
  try{rows=await api.history({from,to:dayStart(day-1)});}
  catch(e) {
    if(!quiet&&shown===day)$('#day-note').replaceChildren('Riwayat gagal dibaca. ',button('Coba lagi','',()=>drawJournal(),'link'));
    throw e;
  }
  if(shown!==day||view!=='journal')return;
  const names=new Set(rows.map(r=>r.project).filter(n=>n&&n!=='Lainnya')),talks=new Set(rows.map(r=>r.key));
  $('#day-note').textContent=rows.length?rows.length+' prompt di '+talks.size+' percakapan'+(names.size?' · '+[...names].join(', '):''):'Tidak ada pekerjaan di hari ini.';
  const top=box.scrollTop;
  const met=new Set();
  box.replaceChildren(...rows.map(r=>{
    const latest=!met.has(r.key);
    met.add(r.key);
    const node=el('article','turn'),title=el('h3','',r.title);
    if(r.project&&r.project!=='Lainnya')title.append(el('span','',' · '+r.project));
    node.append(el('time','',clock(r.turn.at)),title,button('Buka','',()=>{showHome();pick(r.key);},'link'),turnText(r.turn,latest));
    return node;
  }));
  box.scrollTop=top;
}
$('#log').onclick=()=>show('journal');
$('#day-back').onclick=fire(()=>{day++;return drawJournal();});
$('#day-next').onclick=fire(()=>{day--;return drawJournal();});

/** Type a few letters, press Enter: terminals first, then accounts, then every conversation. */
function jump() {
  const body=modal('Lompat cepat',{key:'jump'});
  const input=el('input'),list=el('div');
  input.type='text';input.placeholder='Lompat ke terminal, akun, atau pekerjaan';
  input.setAttribute('aria-label','Lompat cepat');
  list.id='jump-list';
  body.append(input,list);
  let at=0,items=[];
  const find=()=>{
    const all=[
      ...[...panes.values()].sort((a,b)=>b.seen-a.seen).map(t=>[mark(tabStanding(t)[0]),tabTitle(t),tabStanding(t)[1]+' · '+accountName(account(t.profile)),'Terminal',()=>showTab(t)]),
      ...usable().map(p=>[svg(providers[p.provider].icon),accountName(p),[p.limits&&'5 jam '+percent(p.limits.five),p.limits&&'minggu '+percent(p.limits.week),p.email].filter(Boolean).join(' · '),'Akun',()=>useAccount(p)]),
      ...work.rows.filter(r=>!tabOf(r.key)).map(r=>[mark(standing(r)[0]),r.title,[named(r),r.next||r.now].filter(Boolean).join(' · '),'Lanjutkan',()=>{showHome();pick(r.key);return resume(r);}])
    ],found=search(all,input.value,i=>i[1]+' '+i[2]+' '+i[3]);
    // A match in the name comes before one in the description.
    const titled=new Set(search(found,input.value,i=>i[1]));
    items=[...found.filter(i=>titled.has(i)),...found.filter(i=>!titled.has(i))].slice(0,30);
    at=0;
    draw();
  };
  const run=i=>{dialog.close();fire(items[i][4])();};
  const draw=()=>{
    list.replaceChildren(...items.map(([icon,title,sub,kind],i)=>{
      const b=button('','',()=>run(i),i===at?'on':'');
      b.tabIndex=-1;
      b.append(icon,two(title,sub),el('em','',kind));
      return b;
    }));
    if(!items.length)list.append(el('p','note','Tidak ditemukan.'));
    list.children[at]?.scrollIntoView({block:'nearest'});
  };
  input.oninput=find;
  input.onkeydown=e=>{
    if(e.key==='Enter'){e.preventDefault();if(items[at])run(at);}
    if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();at=Math.max(0,Math.min(items.length-1,at+(e.key==='ArrowDown'?1:-1)));draw();}
  };
  find();
  input.focus();
}
$('#jump').onclick=jump;
$('#search').oninput=e=>{query=e.target.value.trim();drawWork();};
$('#search').onkeydown=e=>{if(e.key==='ArrowDown'){e.preventDefault();$('#list .row')?.focus();}};
$('#list').onkeydown=e=>{
  const rows=[...document.querySelectorAll('.row[data-key]')],i=rows.indexOf(document.activeElement);
  if(i<0)return;
  const next=e.key==='ArrowDown'?rows[i+1]:e.key==='ArrowUp'?rows[i-1]:null;
  // On a narrow window the details replace the list, so arrows only move there.
  if(next){e.preventDefault();next.focus();if(innerWidth>1040)pick(next.dataset.key);}
  if(e.key==='Enter'){e.preventDefault();fire(()=>resume(rowOf(rows[i].dataset.key)))();}
};
api.listen('work',next=>{work=next;loaded=true;if(state)drawWork();if(view==='journal')drawJournal(true);});
setInterval(()=>{if(document.hidden)return;if(state&&view==='home')drawWork();drawAccounts();},30000);

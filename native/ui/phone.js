'use strict';
// The phone sees the same work list as this window and asks for the same actions.
// While this window is minimised, timers are slow, so everything here runs on messages.
let mobile={on:false,online:false,devices:[]}, phoneView='', phoneSent=new Map(), phoneInfo='', phoneTimer=0, phoneLive='';
const phonePairing=()=>!!(mobile.offer||mobile.waiting);
const phoneText=(text,max)=>text&&text.length>max?text.slice(0,max)+'…':text||'';

/** One work row, reduced to what a phone shows. */
function phoneRow(r,t) {
  const [kind,label]=r?standing(r):tabStanding(t);
  const base=t&&!t.exited?{tab:t.id,run:t.runAt||0,choices:kind==='need'?screenChoices(t):[]}:{};
  if(!r)return {key:'tab:'+t.id,kind:kind==='idle'?'open':kind,label,title:tabTitle(t),project:'',provider:t.provider,account:accountName(account(t.profile)),folder:t.dir,
    prompt:phoneText(t.options.say,300),at:t.started,...base};
  const own=account(r.account),able=ableFor(r);
  // The agent reports the end of a turn before its answer is read. The previous answer must not pass for the new one.
  const early=kind==='new'&&t?.began&&(!r.answered||r.at<t.began-2000);
  return {key:r.key,kind,label,title:r.title||'Tanpa judul',project:named(r),provider:r.provider,account:own?accountName(own):'',folder:r.folder,
    now:early?'':r.now,next:early?'':r.next,ask:r.ask,blocker:r.blocker,impact:r.impact,level:r.level,prompt:phoneText(r.prompt,300),at:r.at,later:r.later||0,
    // Another account answers when the original one is signed out.
    ...(!t&&able!==r.account&&account(able)?{via:accountName(account(able))}:{}),...base};
}
function phoneBoard() {
  const list=work.rows.filter(r=>r.status!=='chat'||tabOf(r.key)).slice(0,250).map(r=>phoneRow(r,tabOf(r.key)));
  for(const t of panes.values())if(!t.exited&&t.kind!=='shell'&&!isLogin(t)&&!rowOf(t.session))list.push(phoneRow(null,t));
  return list;
}
function phoneSync(reset=false) {
  clearTimeout(phoneTimer);
  phoneTimer=0;
  if(!mobile.on||!state||!loaded)return;
  if(reset){phoneSent=new Map();phoneInfo='';}
  const now=new Map(phoneBoard().map(r=>[r.key,JSON.stringify(r)]));
  const rows=[...now].filter(([key,text])=>phoneSent.get(key)!==text).map(([,text])=>JSON.parse(text));
  const gone=[...phoneSent.keys()].filter(key=>!now.has(key));
  const info={accounts:usable().map(p=>({id:p.id,name:accountName(p),provider:p.provider,blocked:!!p.limits?.blocked,model:modelOf(p.id)||''})),
    last:usable().some(p=>p.id===state.last)?state.last:'',folder:state.folder,
    folders:[...new Set([state.folder,...work.folders])].map(p=>({path:p,name:shortPath(p),project:work.rows.find(r=>r.folder===p&&named(r))?.project||''}))};
  const text=JSON.stringify(info),news=text!==phoneInfo;
  phoneSent=now;
  phoneInfo=text;
  if(reset||rows.length||gone.length||news)api.mobileBoard({reset,rows,gone,...(news?{info}:{})});
}
/** Many changes arrive together. One update a second is enough for a phone. */
function phoneSoon() {
  if(mobile.on&&!phoneTimer)phoneTimer=setTimeout(phoneSync,700);
}

// ---- The terminal of the work a phone is reading ----

function screenLines(t,count) {
  const b=t.term.buffer.active,end=b.baseY+t.term.rows,lines=[];
  for(let i=Math.max(0,end-count);i<end;i++)lines.push(b.getLine(i)?.translateToString(true)||'');
  return lines;
}
/** The question on screen with its numbered answers, or null. */
function screenMenu(t) {
  if(!t.ready||t.exited||t.opening)return null;
  const lines=screenLines(t,t.term.rows),found=[];
  let top=0;
  for(const [i,line] of lines.entries()) {
    const m=/^[\s│|]*([❯›>])?\s*(\d)[.)]\s+(.+?)[\s│|]*$/.exec(line);
    if(!m)continue;
    // The list starts again at 1 when an older menu is still on screen.
    if(m[2]==='1'){found.length=0;top=i;}
    if(Number(m[2])===found.length+1)found.push({n:m[2],text:phoneText(m[3],120),on:!!m[1]});
  }
  const on=found.find(c=>c.on);
  return found.length>1&&on?{on:on.n,choices:found.map(({n,text})=>({n,text})),about:lines.slice(Math.max(0,top-12),top).join('\n').trim()}:null;
}
/** The same answers, so a phone can show them as buttons. */
const screenChoices=t=>screenMenu(t)?.choices||[];
/**
 * Gives one answer and makes sure the agent took it. Many menus accept a number at once. Codex wants Enter
 * before it trusts a folder. Few timers, because a minimised window may get only one a minute in a long chain.
 */
async function phoneChoose(t,name,text) {
  const asked=screenMenu(t);
  if(!asked?.choices.some(c=>c.n===name&&c.text===text))throw Error('Pilihannya sudah berubah di PC. Lihat pilihan yang baru.');
  // A clock or spinner above the question may move while it still waits.
  const question=m=>JSON.stringify([m.about.replace(/\d+\s*[smh]\b|[✢✳✶✻✽•◦\u2800-\u28ff]/g,''),m.choices]);
  /** The same question after a moment, or null once the agent has moved on. */
  const waiting=async ms=>{
    await new Promise(done=>setTimeout(done,ms));
    const now=screenMenu(t);
    return now&&question(now)===question(asked)?now:null;
  };
  const failed=()=>Error('Agen belum menerima jawaban ini. Buka tampilan terminal, lalu pilih dengan panah dan Enter.');
  t.term.input(name,true);
  let now=await waiting(1000);
  if(!now)return;
  if(t.provider==='claude') {
    // Claude Code always accepts the number. It is only slow, and Enter could answer its next question.
    if(await waiting(1500))throw failed();
    return;
  }
  const steps=Number(name)-Number(now.on);
  if(steps) {
    for(let i=0;i<Math.abs(steps);i++)t.term.input(steps>0?'\x1b[B':'\x1b[A',true);
    now=await waiting(400);
    if(!now)return;
  }
  if(now.on!==name)throw failed();
  t.term.input('\r',true);
  if(await waiting(900))throw failed();
}
const phoneTab=key=>key.startsWith('tab:')?panes.get(key.slice(4)):tabOf(key);
function phoneScreen() {
  const t=phoneView&&phoneTab(phoneView);
  if(!t?.ready||t.exited||t.opening)return;
  const text=screenLines(t,140).join('\n').trimEnd().slice(-30000);
  if(text===phoneLive)return;
  phoneLive=text;
  api.mobileLive({key:phoneView,text});
}

// ---- What a phone can ask for ----

const phoneActions={
  /** Continue a conversation: in its open terminal, or by opening it with this message. */
  async reply({key,text,unblocked}) {
    if(unblocked)text=unblockedText;
    text=String(text||'').replace(/\r\n?/g,'\n').replace(/[\u0000-\u0009\u000b-\u001f\u007f-\u009f]/g,'').trim();
    if(!text)throw Error('Tulis pesan dulu.');
    const t=phoneTab(key),r=rowOf(t?.session||key);
    if(t) {
      if(t.opening||!t.ready)throw Error('Terminalnya masih dibuka. Coba lagi sebentar.');
      if(!t.exited) {
        if(screenChoices(t).length)throw Error('Agen menunggu pilihan. Pilih salah satu jawabannya dulu.');
        if(r?.later)api.later({id:r.key,on:false}).catch(()=>{});
        t.term.paste(text);
        await new Promise(done=>setTimeout(done,200));
        if(t.exited)throw Error('Terminalnya berhenti sebelum pesan terkirim.');
        api.input({id:t.id,chunk:'\r'});
        return {live:true};
      }
    }
    if(!r)throw Error('Percakapan ini sudah tidak ada di PC.');
    if(standing(r)[0]==='run')throw Error('Percakapan ini masih aktif di jendela lain di PC.');
    const id=ableFor(r),p=account(id);
    if(!p)throw Error('Belum ada akun yang masuk di PC.');
    if(t)dispose(t);
    await phoneOpen({kind:'agent',account:id,model:modelOf(id),session:r.key,name:r.title,say:text});
    return {opened:true,account:accountName(p)};
  },
  async start({account:id,folder,text}) {
    const p=usable().find(a=>a.id===id);
    if(!p)throw Error('Akun ini sudah tidak masuk di PC. Pilih akun lain.');
    if(!String(text||'').trim())throw Error('Tulis tugasnya dulu.');
    const tab=await phoneOpen({kind:'agent',account:id,model:modelOf(id),folder,name:phoneText(String(text).trim().split('\n')[0],60),say:text});
    return {key:'tab:'+tab.id};
  },
  /** Single keys for menus. Text goes through reply. */
  async key({key,name,text}) {
    const t=phoneTab(key),code={enter:'\r',escape:'\x1b',up:'\x1b[A',down:'\x1b[B',tab:'\t'}[name]??(/^[1-9]$/.test(name)?name:'');
    if(!t||t.exited||t.opening)throw Error('Terminalnya sudah tidak terbuka.');
    if(!code)throw Error('Tombol tidak dikenal.');
    // An answer names its text, because by now the terminal may ask something else.
    if(text)return phoneChoose(t,name,text);
    // Through the terminal, so the status here follows as if it was typed on the PC.
    t.term.input(code,true);
  },
  mark:({key,done})=>api.mark({id:key,status:done?'done':'open'}),
  later:({key,on})=>api.later({id:key,on:!!on}),
  async seen({key}) {
    const t=phoneTab(key);
    if(t&&!t.read&&t.activity==='done'){t.read=true;drawWork();}
    if(rowOf(key))saw(key,true);
  },
  async history({key,count=20}) {
    const id=phoneTab(key)?.session||key;
    if(!rowOf(id))return [];
    const rows=await api.history({id});
    return rows.slice(0,Math.min(60,Math.max(1,count))).reverse().map(({turn:t})=>({at:t.at,done:t.done,finished:t.finished,prompt:phoneText(t.prompt,6000),result:phoneText(t.result,16000)}));
  },
  async view({key=''}) {phoneView=key;phoneLive='';phoneScreen();}
};
/** Opens without taking over the screen of whoever sits at the PC. */
async function phoneOpen(options) {
  const before=new Set(panes.keys());
  await openTab({...options,quiet:true});
  const t=[...panes.values()].find(t=>!before.has(t.id)&&t.options.say===options.say);
  if(!t)throw Error('Terminal sedang dibuka. Tunggu sebentar.');
  if(t.exited){const why=t.node.querySelector('.ended')?.firstChild?.textContent;dispose(t);throw Error(why||'Terminal gagal dibuka di PC.');}
  phoneSync();
  return t;
}
api.listen('phone',async({id,op,data})=>{
  if(op==='tick')return phoneScreen();
  try {
    if(!loaded||!state)throw Error('Super Terminal di PC masih membaca pekerjaan. Coba lagi sebentar.');
    const value=await phoneActions[op](data||{});
    if(id)api.mobileDone({id,value:value??null});
    if(!['history','view'].includes(op))phoneSync();
  } catch(e) {if(id)api.mobileDone({id,error:e.message});}
});

// ---- Settings on the PC ----

function onMobile(next) {
  const fresh=next.on&&!mobile.on,paired=next.devices.length>mobile.devices.length&&phonePairing();
  mobile=next;
  if(!mobile.on)phoneView='';
  if(fresh)phoneSync(true);
  if(paired)notice(mobile.devices.at(-1).name+' terhubung. Mulai sekarang HP ini tersambung sendiri selama Super Terminal terbuka.');
  const label=$('#settings span'),linked=mobile.devices.some(d=>d.linked);
  label.textContent=mobile.offer?'QR untuk HP':linked?'Pengaturan · HP terhubung':'Pengaturan';
  const box=$('#mobile-panel');
  if(box?.childElementCount)phonePanel(box);
}
api.listen('mobile',onMobile);
function phonePanel(box) {
  const ask=(action,data)=>async()=>onMobile(await api.mobile(action,data));
  box.replaceChildren();
  if(mobile.offer) {
    box.append(el('h3','','Pindai QR ini dengan HP'),qrCanvas(mobile.offer.pixels,'QR untuk menghubungkan HP'),el('strong','pin','PIN '+mobile.offer.pin),
      el('p','note','Pakai aplikasi Super Terminal di HP, atau kamera HP jika belum terpasang: halamannya menyediakan unduhan. QR berlaku 5 menit untuk satu HP.'),
      button('Batal','',ask('cancel')));
    return;
  }
  if(mobile.waiting) {
    box.append(el('h3','','Menyiapkan QR…'),el('p','note',mobile.error||'Menghubungkan PC lewat ngrok. Biasanya beberapa detik.'),button('Batal','',ask('cancel')));
    return;
  }
  for(const d of mobile.devices) {
    const row=el('div','device');
    row.append(two(d.name,d.linked?'Terhubung sekarang':'Dihubungkan '+date(d.at)),button('Putuskan','',()=>{
      notice('Putuskan '+d.name+'? HP ini tidak bisa membuka pekerjaanmu lagi.',button('Ya, putuskan','',ask('revoke',{id:d.id}),'btn'),true);
    }));
    box.append(row);
  }
  if(mobile.error)box.append(el('p','note warn',mobile.error));
  if(mobile.devices.length) {
    const awake=check(box,'Jaga PC tetap menyala','PC tidak tidur sendiri selama ada HP terpasang, supaya bisa diakses kapan saja. Menutup layar laptop tetap bisa menidurkannya.',mobile.awake);
    awake.onchange=fire(()=>ask('awake',{on:awake.checked})());
    const startup=check(box,'Buka saat Windows menyala','Setelah PC restart dan kamu masuk ke Windows, Super Terminal terbuka sendiri di taskbar, jadi HP bisa tersambung lagi.',mobile.startup);
    startup.onchange=fire(()=>ask('startup',{on:startup.checked})());
  } else box.append(el('p','note','Pantau semua pekerjaan, balas agen, dan mulai tugas baru dari HP. Cukup dihubungkan sekali.'));
  box.append(el('p','note','HP yang terhubung bisa memberi instruksi ke agen, dan agen punya akses penuh ke PC ini. Isinya dienkripsi dari PC sampai HP, jadi ngrok hanya meneruskan.'),
    button(mobile.devices.length?'Hubungkan HP lain':'Hubungkan HP','',async()=>{try{onMobile(await api.mobile('pair'));}catch(e){box.querySelector('.warn')?.remove();throw e;}},mobile.devices.length?'btn':'btn primary'));
}

'use strict';
// Evidence for a chat: off by default, chosen for the next new chat only, then off again.
let proofs={}, wanted={on:false,pdf:false};
const proofCache=new Map();
function wantProof(next) {
  wanted=next;
  const b=$('#proof');
  b.textContent=wanted.pdf?'Bukti, PDF':'Bukti';
  b.classList.toggle('on',wanted.on);
  hint(b,wanted.on?'Chat baru berikutnya memakai bukti'+(wanted.pdf?' dan PDF':'')+'. Klik untuk mengubah.':'Minta bukti di chat baru berikutnya. Sekarang mati.');
}
$('#proof').onclick=()=>popup($('#proof'),[['Tanpa bukti',false,false],['Dengan bukti',true,false],['Bukti dan PDF',true,true]].map(([name,on,pdf])=>
  [name,wanted.on===on&&wanted.pdf===pdf?'check':'',()=>wantProof({on,pdf})]).map(([name,icon,fn])=>[name,icon,fn,icon?'':'blank']));
wantProof(wanted);
/** Options for a new chat. The choice is used up here. */
function takeProof() {
  const {on,pdf}=wanted;
  wantProof({on:false,pdf:false});
  return on?{proof:true,pdf}:{};
}
/** What the header of an open terminal says about it. */
function proofLabel(t) {
  const p=proofs[t.session]||proofs['tab:'+t.id],o=t.options;
  if(!p&&!(o.proof&&!o.session))return '';
  return (p?.at?'Bukti siap':(p?p.pdf:o.pdf)?'Bukti dan PDF diminta':'Bukti diminta')+(p?.code?' '+p.code:'');
}
const outcomes={lulus:['check','Lulus'],gagal:['x','Gagal'],belum:['minus','Belum diperiksa']};
const stages={sebelum:'Sebelum',sesudah:'Sesudah',hasil:'Hasil'};
const amount=(n,unit)=>n.toLocaleString('id-ID',{maximumFractionDigits:2})+(unit?' '+unit:'');
async function proofData(key) {
  const p=proofs[key],old=proofCache.get(key);
  if(old?.at===p.at)return old;
  const data={at:p.at,report:await api.proof({id:key}),images:new Map()};
  if(proofCache.size>4)proofCache.delete(proofCache.keys().next().value);
  proofCache.set(key,data);
  return data;
}
function viewShot(src,shot) {
  const body=modal(stages[shot.tahap]+(shot.judul?': '+shot.judul:''),{key:'shot'});
  const img=el('img');
  img.src=src;
  img.alt=shot.judul||stages[shot.tahap];
  body.append(img);
}
/** The evidence of one conversation, or nothing when it was never asked for. */
function proofBox(r) {
  const p=proofs[r.key];
  if(!p)return null;
  const box=el('section','proof');
  const head=el('h3','','Bukti ');
  if(p.code)head.append(hint(button(p.code,'',()=>{api.copy(p.code);notice(p.code+' disalin.');},'link'),'ID bukti chat ini. Sama dengan yang ditulis agen di akhir jawabannya. Klik untuk menyalin.'));
  box.append(head);
  if(p.error)box.append(el('p','note warn',p.error));
  if(!p.at) {
    if(!p.error)box.append(el('p','','Diminta. Hasilnya muncul di sini setelah agen menyelesaikan tugas.'));
    return box;
  }
  const slot=el('div');
  box.append(slot);
  const fill=async()=>{
    const data=await proofData(r.key),{report:v}=data,nodes=[];
    const pass=v.diharapkan.filter(c=>c.hasil==='lulus').length;
    nodes.push(el('p','',pass+' dari '+v.diharapkan.length+' yang diharapkan terpenuhi'+(v.ringkasan?'. '+v.ringkasan:'.')));
    const goals=el('ul','goals');
    for(const c of v.diharapkan) {
      const [icon,word]=outcomes[c.hasil],row=el('li',c.hasil),text=el('span','',c.kriteria);
      const sign=hint(svg(icon),word);
      sign.removeAttribute('aria-hidden');
      sign.setAttribute('role','img');
      if(c.hasil!=='lulus')text.append(el('b','',word));
      if(c.bukti)text.append(el('small','',c.bukti));
      row.append(sign,text);
      goals.append(row);
    }
    nodes.push(goals);
    if(v.gambar.length) {
      const shots=el('div','shots');
      for(const shot of v.gambar) {
        const img=el('img'),b=button('','',()=>img.src&&viewShot(img.src,shot),'shot');
        img.alt=shot.judul||stages[shot.tahap];
        b.append(img,el('span','',stages[shot.tahap]+(shot.judul?': '+shot.judul:'')));
        hint(b,'Perbesar gambar '+stages[shot.tahap].toLowerCase()+(shot.judul?': '+shot.judul:''));
        shots.append(b);
        const known=data.images.get(shot.file);
        if(known)img.src=known;
        else api.proof({id:r.key,image:shot.file}).then(src=>{data.images.set(shot.file,src);img.src=src;}).catch(e=>b.replaceChildren(e.message));
      }
      nodes.push(shots);
    }
    for(const m of v.benchmark) {
      const row=el('div','measure'),top=Math.max(m.sebelum||0,m.sesudah);
      row.append(el('b','',m.ukuran));
      for(const [name,n] of [['Sebelum',m.sebelum],['Sesudah',m.sesudah]]) {
        if(n==null)continue;
        const line=el('div'),track=el('span','track'),part=el('span');
        part.style.width=(top>0?Math.max(.5,n/top*100):.5)+'%';
        track.append(part);
        line.append(el('span','',name),track,el('span','',amount(n,m.satuan)));
        row.append(line);
      }
      row.append(el('small','',m.cara||'Cara mengukurnya tidak ditulis.'));
      nodes.push(row);
    }
    for(const [title,list] of [['Yang berubah',v.perubahan],['Yang belum diperiksa',v.belum_dicek],['Catatan',v.catatan]]) {
      if(!list.length)continue;
      const ul=el('ul');
      ul.append(...list.map(t=>el('li','',t)));
      nodes.push(el('h3','',title),ul);
    }
    const tools=el('div','tools');
    const pdf=button(p.file?'Buka PDF':'Buat PDF','',async()=>{
      pdf.disabled=true;
      if(!p.file)pdf.textContent='Membuat PDF…';
      try{await api.proofPdf({id:r.key});}
      finally{pdf.disabled=false;pdf.textContent=p.file?'Buka PDF':'Buat PDF';}
    });
    tools.append(pdf,button('Salin ringkasan','',()=>{api.copy(v.blok);notice('Ringkasan bukti disalin.');}),button('Buka folder','',()=>api.proofFolder({id:r.key})));
    nodes.push(tools,el('p','note','Ditulis oleh agen. Lihat gambarnya untuk memastikan sendiri.'));
    slot.replaceChildren(...nodes);
  };
  fill().catch(e=>slot.replaceChildren(el('p','note warn',e.message)));
  return box;
}
api.listen('proof',next=>{
  proofs=next;
  if(apiReady)drawWork();
});
api.listen('proofReady',({key,title,problem,show:go})=>{
  const see=()=>{showHome();if(rowOf(key))pick(key);};
  if(go)return see();
  notice('Bukti siap: '+title+(problem?'. '+problem:''),button('Lihat','',see,'btn'));
});

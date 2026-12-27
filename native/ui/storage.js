'use strict';
// How much of the SSD this app uses, and the cache that can go.
let stored;
async function readStorage(clean=false) {
  stored=await api.storage({clean});
  $('#storage small').textContent=stored.free==null?ramSize(stored.total):'sisa '+ramSize(stored.free);
  $('#storage').title='Super Terminal memakai '+ramSize(stored.total)+' di SSD, '+ramSize(stored.cache)+' di antaranya cache';
  return stored;
}
async function showStorage() {
  paragraph(modal('Penyimpanan',{key:'storage'}),'Mengukur…');
  const mine=turn,s=await readStorage(),live=[...panes.values()].filter(t=>!t.exited&&!t.opening);
  await Promise.all(live.map(t=>readMemory(t).catch(()=>{})));
  // Another dialog may have opened, or this one was closed, while the disk was read.
  if(turn!==mine||!dialog.open)return;
  const body=modal('Penyimpanan',{key:'storage',ok:s.cache?'Bersihkan cache '+ramSize(s.cache):'Tutup',submit:s.cache?async()=>{
    const {freed}=await readStorage(true);
    notice(freed?ramSize(freed)+' dibersihkan.':'Tidak ada yang bisa dibersihkan sekarang.');
  }:undefined});
  const table=rows=>{
    const box=el('div','usage');
    for(const [name,value] of rows)box.append(el('span','',name),el('b','',value));
    body.append(box);
  };
  if(s.disk) {
    const bar=el('div','disk'+(s.free<s.disk*.1?' low':'')),fill=el('span');
    fill.style.width=100-s.free/s.disk*100+'%';
    bar.append(fill);
    body.append(el('h3','','SSD'),bar);
    table([['Kosong',ramSize(s.free)+' dari '+ramSize(s.disk)]]);
  }
  body.append(el('h3','','Super Terminal'));
  table([['Total',ramSize(s.total)],['Cache yang bisa diunduh ulang',ramSize(s.cache)],
    ...s.accounts.map(a=>[account(a.id)?accountName(account(a.id)):'Akun',ramSize(a.bytes)]),
    ...(s.removed?[['Akun yang sudah dihapus',ramSize(s.removed)]]:[])]);
  if(live.length) {
    body.append(el('h3','','Ditulis terminal yang terbuka'));
    table(live.map(t=>[tabTitle(t),t.memory?.written==null?'—':ramSize(t.memory.written)]));
  }
  body.append(el('p','note','Login, pengaturan, dan percakapan tidak ikut dihapus. Akun yang terminalnya terbuka dilewati. Folder .codex, .claude, dan .gemini milik CLI utama tidak dihitung dan tidak disentuh.'));
}
$('#storage').onclick=fire(showStorage);

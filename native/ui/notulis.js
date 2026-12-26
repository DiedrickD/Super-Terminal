'use strict';
const notulis=(()=>{
  const trigger=$('#notulis');
  let book,seen,filter='';
  const time=new Intl.DateTimeFormat('id-ID',{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'});
  function update(next) {
    book=next;
    const last=book.last??book.notes?.[0]?.at;
    if(seen===undefined)seen=last||0;
    if(book.notes && dialog.open && dialogKey==='notes'){
      seen=last||0;
      draw();
    }
    const status=book.busy?'Merangkum…':last && last>seen?'Ringkasan baru':book.config.account?'Aktif':'Atur akun';
    trigger.dataset.active=String(!!book.config.account);
    trigger.querySelector('span').textContent=book.busy?'Merangkum…':'Notulis';
    trigger.querySelector('b').hidden=!(last && last>seen);
    hint(trigger,'Notulis · '+status+' (Ctrl+Shift+N)');
  }
  function select(parent,id,label,options,value){
    const caption=el('label','',label),input=el('select');
    caption.htmlFor=input.id=id;
    for(const [id,name] of options)input.add(new Option(name,id));
    input.value=value;
    parent.append(caption,input);
    return input;
  }
  function check(body,id,text,checked){
    const label=el('label','checkbox');
    const box=el('input');
    box.type='checkbox';box.id=id;box.checked=checked;
    label.append(box,text);body.append(label);
    return box;
  }
  function configure(){
    const cfg=book.config;
    const body=modal(cfg.account?'Pengaturan Notulis':'Aktifkan Notulis',{key:'notes-config',ok:'Simpan',submit:async()=>{
      const next={account:account.value,model:model.value.trim(),effort:effort.value,desktop:desktop.checked,
        claude:claude.checked,agy:!!account.value && agy.checked};
      await api.configureNotes(next);
      notice(next.account?'Notulis aktif. Buka tab baru untuk mulai mencatat.':'Notulis dinonaktifkan.');
    }});
    $('#heading').prepend(svg('notebook-text'));
    paragraph(body,'Setiap kali jawaban selesai, Notulis mencatat hasil, keputusan, dan pertanyaan yang masih terbuka.');
    const accounts=state.profiles.filter(p=>!p.draft && !p.removing && (p.status==='ready'||p.id===cfg.account));
    const account=select(body,'notes-account','Akun Notulis',[['',cfg.account?'Nonaktif':'Pilih akun Codex'],...accounts.map(p=>[p.id,p.name+(p.status!=='ready'?' · perlu login':'')])],cfg.account);
    if(!accounts.some(p=>p.status==='ready'))paragraph(body,'Masuk ke akun Codex terlebih dahulu, lalu buka kembali pengaturan ini.');
    const save=$('#buttons [type=submit]');
    account.onchange=()=>{
      save.textContent=cfg.account?(account.value?'Simpan':'Nonaktifkan'):'Aktifkan';
      save.disabled=!cfg.account && !account.value;
    };
    account.onchange();
    const line=el('div','notes-tools notes-alert');
    const desktop=check(line,'notes-desktop','Notifikasi Windows berisi prompt dan kesimpulan',cfg.account?cfg.desktop:true);
    const test=button('Uji notifikasi','monitor',async()=>{
      try{await api.testNotes();test.lastChild.textContent='Terkirim';}
      catch{test.lastChild.textContent='Gagal mengirim';}
      setTimeout(()=>test.lastChild.textContent='Uji notifikasi',3000);
    });
    line.append(test);
    const extra=el('details','notes-more');
    extra.append(el('summary','','Model dan terminal lain'));
    extra.open=!!(cfg.model||cfg.effort||cfg.claude||cfg.agy);
    body.append(line,extra);
    const fields=el('div','notes-fields');
    const left=el('div'),right=el('div');
    fields.append(left,right);extra.append(fields);
    const model=field(left,'notes-model','Model (opsional)',cfg.model);
    model.maxLength=100;model.placeholder='Bawaan Codex CLI';
    const effort=select(right,'notes-effort','Penalaran',[['','Bawaan'],['low','Low'],['medium','Medium'],['high','High'],['xhigh','Extra high']],cfg.effort);
    const claude=check(extra,'notes-claude','Sertakan Claude Code',cfg.claude);
    const agy=check(extra,'notes-agy','Sertakan Antigravity',cfg.agy);
    const desc=el('p','warning','Antigravity memakai hook Stop di ~/.gemini/config/hooks.json dan mode --no-server. Menonaktifkannya menghapus hook Notulis.');
    const toggle=()=>{desc.hidden=!agy.checked;};
    agy.onchange=toggle;toggle();extra.append(desc);
    body.append(el('p','notes-privacy','Semua tab Codex baru dan terminal yang dicentang mengirim prompt dan jawaban ke akun ini, termasuk dari profil lain. Setiap rangkuman memakai kuota. Hindari data rahasia. Sebanyak 100 catatan terakhir tersimpan di komputer ini.'));
    account.focus();
  }
  function draw(){
    const {config,notes,busy,queued}=book;
    const list=$('#notes-list');
    const who=state.profiles.find(p=>p.id===config.account);
    $('#notes-status').textContent=!config.account?'Nonaktif':(who?.name||'Akun tidak tersedia')+' · '+(config.model||'Model bawaan')+(config.effort?' · '+config.effort:'')+' · '+(book.watching?book.watching+' tab dipantau':'Menunggu tab baru');
    const prior=new Map([...list.querySelectorAll('.notes-entry')].map(row=>[row.dataset.key,row]));
    const content=document.createDocumentFragment();
    if(busy){
      const job=el('div','notes-job');
      job.append(el('strong','','Merangkum '+busy.source+(queued?' · '+queued+' menunggu':'')),el('p','',busy.prompt));
      content.append(job);
    }
    const rows=notes.filter(n=>!filter||n.tab===filter);
    if(!rows.length && !busy)paragraph(content,!config.account?'Pilih akun Notulis di Pengaturan untuk mulai mencatat.':filter?'Belum ada catatan untuk tab ini.':'Catatan akan muncul setelah jawaban pertama selesai di tab baru.');
    for(const [index,n] of rows.entries()){
      const key=JSON.stringify([n.at,n.tab,n.turn]);
      if(prior.has(key)){content.append(prior.get(key));continue;}
      const row=el('details','notes-entry');
      row.dataset.key=key;
      row.open=index===0;
      const head=el('summary'),meta=el('span','notes-meta');
      const icon=n.source.startsWith('Claude')?'code-xml':n.source.startsWith('Antigravity')?'orbit':'square-terminal';
      meta.append(svg(icon),n.source,el('time','',time.format(n.at)),svg('chevron-down'));
      const long=n.prompt.length>210||n.prompt.split('\n').length>3;
      const subject=long?n.prompt.replace(/\s+/g,' ').slice(0,140)+'…':n.prompt;
      head.append(meta,el('strong','',subject));
      row.append(head);
      if(long){
        const prompt=el('details','notes-prompt');
        prompt.append(el('summary','','Lihat prompt tersimpan'),el('p','',n.prompt));
        row.append(prompt);
      }
      if(n.fallback)row.append(el('p','warning','Cuplikan jawaban. Ringkasan gagal dibuat. Periksa akun, kuota, dan model Notulis.'));
      for(const part of n.summary.split(/\n(?=(?:Kesimpulan|Konteks|Pertanyaan)\s*[—:-])/i)){
        const label=part.match(/^(Kesimpulan|Konteks|Pertanyaan)\s*[—:-]\s*/i);
        const text=el('p','note-summary');
        if(label){
          const kind=label[1].toLowerCase();
          const title=el('b','',label[1]);
          title.prepend(svg({kesimpulan:'circle-check',konteks:'history',pertanyaan:'circle-help'}[kind]));
          text.dataset.kind=kind;
          text.append(title);
        }
        text.append(part.slice(label?.[0].length||0));
        row.append(text);
      }
      const buttons=el('div','notes-tools');
      const copy=button('Salin konteks','copy',()=>{
        const ok=api.copy('Prompt\n'+n.prompt+'\n\n'+n.summary);
        copy.lastChild.textContent=ok?'Tersalin':'Gagal menyalin';
        setTimeout(()=>copy.lastChild.textContent='Salin konteks',2000);
      });
      buttons.append(copy);
      if(panes.has(n.tab))buttons.append(button('Buka tab asal','arrow-up-right',async()=>{
        const tab=panes.get(n.tab);
        if(!tab)return;
        dialog.close();
        await switchTo(tab.profile);
        selectTab(tab);
      }));
      row.append(buttons);
      content.append(row);
    }
    list.replaceChildren(content);
  }
  async function open(){
    if(dialog.open && dialogKey!=='notes')return notice('Tutup dialog ini untuk membuka Notulis.');
    show(await api.notes());
  }
  function show(data){
    update(data);
    if(!book.config.account && !book.notes.length)return configure();
    const body=modal('Notulis',{key:'notes'});
    $('#heading').prepend(svg('notebook-text'));
    const line=el('div','notes-tools');
    const status=el('span');status.id='notes-status';
    line.append(status,button('Pengaturan','settings-2',configure));
    filter='';
    const tab=selected();
    if(tab){
      const only=check(body,'notes-only','Hanya tab aktif',false);
      only.onchange=()=>{filter=only.checked?tab.id:'';draw();};
    }
    const list=el('div');list.id='notes-list';
    body.prepend(line);body.append(list);
    $('#buttons').prepend(button('Hapus catatan','',()=>{
      const content=modal('Hapus semua catatan?',{key:'notes-clear',ok:'Hapus',negative:true,submit:()=>api.clearNotes()});
      paragraph(content,'Ringkasan, prompt tersimpan, dan antrean Notulis akan dihapus. Riwayat percakapan di CLI tetap ada.');
    },'btn danger'));
    update(book);
  }
  trigger.onclick=fire(open);
  api.listen('notulis',fire(async status=>{
    update(dialog.open && dialogKey==='notes'?await api.notes():status);
  }));
  api.listen('openNotes',fire(open));
  api.notes('status').then(update).catch(e=>notice(e.message));
  return {show};
})();

'use strict';
window.runSmokeTest=async testAgents=>{
  const hours=3600000;
  const delay=ms=>new Promise(ok=>setTimeout(ok,ms));
  const report={pass:false};
  let step='initialize';
  const must=(ok,what)=>{if(!ok)throw new Error(what);};
  async function until(name,test,ms=5000){
    step=name;
    const start=performance.now();
    while(!test()){
      if(performance.now()-start>ms)throw new Error('timeout');
      await delay(25);
    }
  }
  const pressText=async(root,text)=>{
    const b=[...root.querySelectorAll('button')].find(n=>n.textContent.trim()===text);
    must(b,'button '+text);
    b.click();
    await delay(5); // Buttons run their action in a microtask.
  };
  const codex=()=>state.accounts.filter(p=>p.provider==='codex');
  const kinds=()=>[...new Set([...document.querySelectorAll('#list .row:not(.alert)')].map(n=>n.classList[1]))].join();
  const headings=()=>[...document.querySelectorAll('#list h2')].map(n=>n.firstChild.textContent).join();
  try {
    await until('isolated accounts',()=>codex().length===2&&codex().every(p=>['signedOut','missing'].includes(p.status)&&!p.busy));
    const other=codex()[1].id,original=state,savedWork=work;
    must(view==='home'&&$('#terminal').hidden&&$('#list .empty'),'empty home');

    await until('first scan',()=>loaded);
    await until('black hole '+($('.space').dataset.error??''),()=>$('.space').dataset.ready,8000);
    must($('#accounts .none')&&!$('.acct')&&!$('#signed-out'),'empty account list');
    step='two signed-out built-ins';
    const mixed=original.accounts.map(p=>({...p,status:['default','antigravity'].includes(p.id)?'signedOut':'ready'}));
    onState({...original,accounts:mixed});
    must(document.querySelectorAll('.acct').length===2&&!$('#side').textContent.includes('akun belum masuk'),'no signed-out counter');
    $('#add').click();
    await delay(5);
    must(pop.children.length===3&&!pop.querySelector('.danger'),'shared profiles cannot be deleted');
    await pressText(pop,'Masuk ke Antigravity');
    must(dialogKey==='login'&&$('.method input').value==='antigravity-login','reuse Antigravity');
    dialog.close();
    onState({...original,accounts:mixed.map(p=>p.id==='default'?{...p,reason:'reauth'}:p)});
    $('#add').click();
    await delay(5);
    await pressText(pop,'Keluar dari Codex');
    must(dialogKey==='remove'&&$('#heading').textContent==='Keluar dari Codex?','expired session logout');
    dialog.close();
    onState({...original,accounts:original.accounts.map(p=>({...p,status:'ready'}))});
    step='work list';
    const listTime=Date.now(),fiveDaysAgo=listTime-5*86400000;
    const row=(id,status,more={})=>({key:'claude:'+id,provider:'claude',account:'claude',title:'Judul '+id,project:'Toko',status,
      now:'Posisi '+id,next:'',fresh:true,manual:false,note:'',prompt:'prompt '+id,answered:true,at:listTime-600000,folder:'C:\\x',gone:false,...more});
    work={...savedWork,rows:[row('a','waiting'),row('b','open',{next:'Uji bayar'}),row('c','done'),row('d','chat',{project:'Lainnya',title:'Sapaan unik'}),
      row('e','open',{answered:false,at:listTime,fresh:false}),row('f','waiting',{at:fiveDaysAgo,project:'Laporan'}),
      ...Array.from({length:9},(_,i)=>row('z'+i,'open'))]};
    loaded=true;
    drawWork();
    must(kinds()==='run,need,open,done','newest first '+kinds());
    must(headings().startsWith('Hari ini,')&&headings().endsWith(','+date(fiveDaysAgo))&&[...document.querySelectorAll('.row')].at(-1).dataset.key==='claude:f','day headings '+headings());
    must($('.badge:not(.stuck)').textContent==='1','badge');
    rowOf('claude:c').ask='Izinkan debug Chrome';
    drawWork();
    must($('.badge:not(.stuck)').textContent==='2'&&$('#list .row.need').parentNode.textContent.includes('Izinkan debug Chrome'),'needs the user');
    rowOf('claude:c').ask='';
    drawWork();
    Object.assign(rowOf('claude:c'),{status:'blocked',blocker:'Sesi Teleport habis',level:'tinggi'});
    drawWork();
    must($('.badge.stuck').textContent==='1'&&$('#list .row.block .level')?.textContent==='Penting','blocked work is separate');
    pick('claude:c');
    must($('#detail .btn.primary').textContent==='Sudah beres, lanjutkan','unblock button');
    pick('');
    Object.assign(rowOf('claude:c'),{status:'done',blocker:'',level:''});
    drawWork();
    const few=work.rows;
    work.rows=[...few,...Array.from({length:40},(_,i)=>row('y'+i,'open'))];
    drawWork();
    must(document.querySelectorAll('.row:not(.alert)').length===40,'list limit');
    await pressText($('#list'),'Tampilkan 14 lagi');
    must(document.querySelectorAll('.row:not(.alert)').length===54,'list expansion');
    work.rows=few;
    drawWork();
    await pressText($('#chips'),'Laporan');
    must(document.querySelectorAll('.row').length===1,'project filter');
    only='need';drawWork();
    must([...document.querySelectorAll('.row')].every(r=>r.classList.contains('need')),'waiting filter inside a project');
    await pressText($('#chips'),'Semua');
    $('#search').value='sapaan UNIK';$('#search').oninput({target:$('#search')});
    must(kinds()==='chat','search');
    $('#search').value='';$('#search').oninput({target:$('#search')});

    step='recent, stopped and postponed work';
    Object.assign(rowOf('claude:c'),{seen:Date.now()});
    Object.assign(rowOf('claude:b'),{later:Date.now()});
    Object.assign(rowOf('claude:z0'),{stopped:Date.now()});
    drawWork();
    must(kinds()==='run,need,later,recent,stop,open','identifiers '+kinds());
    must($('.row.recent .level').textContent.startsWith('dibuka')&&$('.row.recent').dataset.key==='claude:c','recent work');
    pick('claude:b');
    must($('#detail .tools').textContent.includes('Hapus pengingat'),'reminder can be dismissed');
    pick('');
    rowOf('claude:c').seen=Date.now()-3*hours-1;
    rowOf('claude:b').later=rowOf('claude:z0').stopped=0;
    drawWork();
    must(kinds()==='run,need,open,done','recent work expires');
    step='storage';
    const usage=await readStorage();
    must(usage.total>0&&usage.free>0&&$('#storage small').textContent.includes('sisa'),'disk usage');
    await showStorage();
    must(dialogKey==='storage'&&$('#body .usage'),'storage dialog');
    dialog.close();

    step='details';
    pick('claude:b');
    must($('#detail h1').textContent==='Judul b'&&$('#detail').textContent.includes('Uji bayar'),'detail');
    must(document.querySelectorAll('#detail .btn.primary').length===1,'one main button');
    must($('#detail .note').textContent.includes('aslinya'),'native resume');
    const chooser=$('#detail select');
    must(chooser.options.length===4,'accounts in one list');
    chooser.value='antigravity';chooser.onchange();
    must($('#detail .note').textContent.includes('percakapan baru'),'handoff note');
    drawWork();
    must($('#detail select').value==='antigravity','choice was reset');
    pick('claude:e');
    must($('#detail .note').classList.contains('warn'),'running elsewhere');
    must(document.documentElement.scrollWidth<=innerWidth,'home overflow');
    pick('');

    step='phone board';
    const board=phoneBoard(),sentTo=key=>board.find(r=>r.key==='claude:'+key);
    must(board.length===work.rows.length-1&&!sentTo('d'),'chats stay on the PC');
    must(sentTo('a').kind==='need'&&sentTo('e').kind==='run'&&sentTo('c').kind==='done'&&sentTo('b').next==='Uji bayar','same status on the phone');
    const menu=lines=>screenChoices({ready:true,term:{rows:lines.length,buffer:{active:{baseY:0,getLine:i=>({translateToString:()=>lines[i]})}}}}).map(c=>c.n+c.text).join('|');
    must(menu(['Pakai yang mana?','❯ 1. Staging','     server uji','  2. Produksi','Enter to select'])==='1Staging|2Produksi','menu becomes buttons');
    must(menu(['1. Baca file','2. Ubah file','3. Uji'])==='','a numbered list is not a menu');
    must(menu(['❯ 1. Lama','  2. Lama','','│ ❯ 1. Ya │','│   2. Tidak │'])==='1Ya|2Tidak','only the latest menu');
    const turn={began:500000,started:0,id:'x',options:{}},answer=(at,answered)=>{const old=standing;standing=()=>['new','Baru selesai menjawab'];try{return phoneRow({...work.rows[0],now:'Jawaban',at,answered},turn).now;}finally{standing=old;}};
    must(answer(400000,true)===''&&answer(500100,false)===''&&answer(500100,true)==='Jawaban','an older answer is not sent as the new one');
    // Menus of agents differ: a number answers at once, only moves the cursor, or does nothing until Enter.
    const answered=async(way,name,provider='codex')=>{
      let on=1,taken='',keys='';
      const draw=()=>taken?['Baik, '+taken]:['Percaya folder ini?',...['Ya','Tidak','Nanti'].map((c,i)=>(on===i+1?'› ':'  ')+(i+1)+'. '+c)];
      const term={rows:6,buffer:{active:{baseY:0,getLine:i=>({translateToString:()=>draw()[i]||''})}},input:k=>{
        keys+=k==='\r'?'E':k==='\x1b[B'?'v':k==='\x1b[A'?'^':k;
        if(taken)return;
        if(k==='\r'&&way!=='deaf')taken=String(on);
        else if(k==='\x1b[B')on++;
        else if(k==='\x1b[A')on--;
        else if(/\d/.test(k)){if(way==='number')taken=k;if(way==='cursor')on=Number(k);}
      }};
      const error=await phoneChoose({ready:true,provider,term},name,['Ya','Tidak','Nanti'][name-1]).then(()=>'',e=>e.message);
      return [taken,keys,error?'gagal':''].join('/');
    };
    must((await Promise.all([answered('number','2'),answered('cursor','3'),answered('ignored','1'),answered('ignored','3'),answered('deaf','1'),answered('ignored','1','claude')])).join(' ')===
      '2/2/ 3/3E/ 1/1E/ 3/3vvE/ /1E/gagal /1/gagal','every kind of menu gets the chosen answer');
    let refused='';
    await phoneActions.reply({key:'claude:e',text:'halo'}).catch(e=>{refused=e.message;});
    must(refused.includes('jendela lain'),'work in another window is left alone');
    await phoneActions.reply({key:'claude:a',text:' \u001b '}).catch(e=>{refused=e.message;});
    must(refused==='Tulis pesan dulu.','control characters are not a message');
    work=savedWork;
    drawWork();
    report.work=true;

    step='accounts';
    const now=Date.now(),hour=3600000;
    const sample=(remaining,count,expiry)=>({...codex()[0],status:'ready',plan:'plus',checked:now,limits:{
      five:{remaining,reset:now+hour},week:{remaining:100,reset:now+96*hour},resets:{count,expiresAt:expiry}}});
    const limited=sample(0,1,now+hour);
    const elapsed=sample(0,1,null);
    elapsed.limits.five.reset=now;
    for(const [p,expected] of [
      [sample(79,2,now+72*hour),true],[sample(80,1,now+72*hour),false],[limited,true],[elapsed,false],[sample(100,1,now+hour),false],
      [sample(99,1,now+48*hour),true],[sample(99,1,now+48*hour+1),false],[sample(0,0,null),false],[sample(79,2,null),true],[sample(20,1,now),false],
      [{...limited,error:'offline'},false],[{...limited,checked:now-5*60000},false],[{...limited,status:'signedOut'},false],[{...limited,plan:'unknown'},false],[{...limited,plan:'pro',limits:{...limited.limits,week:{remaining:50,reset:now+hour}}},true]
    ])if(!!manualReset(p,now)?.usable!==expected)throw new Error('wrong eligibility');
    onState({...original,accounts:original.accounts.map((p,i)=>i?{...p,status:'ready'}:sample(20,2,null))});
    must(document.querySelectorAll('.acct').length===4,'account count');
    must($('.acct .low b').textContent==='20%'&&$('.acct .usable'),'quota');
    $('#side').classList.add('dense');
    must($('.acct .usable').offsetWidth>0&&$('.acct .usable').textContent==='↻2','reset stays visible in the compact list');
    densityKey='';density();
    $('.acct:has(.usable)').oncontextmenu({preventDefault(){}});
    must(pop.textContent.includes('Pakai reset (2 tersedia)'),'reset in the account menu');
    pop.hidden=true;
    const bars=$('#accounts').getBoundingClientRect();
    must(bars.height>80&&bars.right<=$('#side').getBoundingClientRect().right,'accounts are visible');
    $('#add').click();
    await delay(5);
    for(const [id,count] of [['codex',4],['claude',3],['antigravity',2]]) {
      $('.choices [data-provider='+id+']').click();
      await delay(5);
      must(document.querySelectorAll('.method').length===count,id);
    }
    dialog.close();
    onState(original);
    report.accounts=true;

    step='settings';
    settings();
    $('#body .phone').open=true;
    await until('phone panel',()=>$('#mobile-panel .btn.primary')?.textContent==='Hubungkan HP');
    onMobile({...mobile,on:false,offer:{pixels:'1'.repeat(441),pin:'012345'}});
    must($('#mobile-panel .pin').textContent==='PIN 012345'&&$('#mobile-panel canvas'),'phone QR and PIN');
    onMobile({...mobile,offer:null,devices:[{id:'a',name:'HP Uji',at:now,linked:true}]});
    must($('#mobile-panel .device').textContent.includes('Terhubung sekarang')&&$('#settings span').textContent.includes('HP terhubung'),'paired phone');
    onMobile({...mobile,devices:[]});
    $('.ntfy').open=true;
    await until('phone pairing',()=>$('#body .phone canvas'));
    const firstTopic=$('#body .phone code').textContent;
    must(/^st-[a-f0-9]{32}$/.test(firstTopic)&&$('.phone canvas').width>150,'phone QR');
    await pressText($('.phone'),'Aktifkan notifikasi');
    await until('phone enabled',()=>$('.phone').textContent.includes('Notifikasi HP aktif'));
    await pressText($('.phone'),'Matikan notifikasi');
    await until('phone disabled',()=>$('.phone').textContent.includes('Notifikasi HP mati'));
    must($('.phone code').textContent===firstTopic,'same subscription');
    $('.phone').open=false;
    report.phone=true;
    must($('#body select').options.length===1&&$('#body select').value==='','writer is off by default');
    $('#body input[type=checkbox]').checked=false;
    $('#blocked-since').value='2026-12-24';
    $('#buttons [type=submit]').click();
    await until('save settings',()=>!dialog.open&&state.alerts===false&&state.writer===''&&state.blockedSince==='2026-12-24');
    report.settings=true;

    step='new terminal dialog';
    must(!window.Terminal&&!window.FitAddon&&!runtime,'eager terminal');
    await newTerminal();
    must(dialogKey==='login','nobody is signed in, so sign in first');
    dialog.close();
    onState({...original,accounts:original.accounts.map(p=>({...p,status:'ready'}))});
    await newTerminal();
    must(document.querySelectorAll('#body select').length===3,'new terminal fields');
    dialog.close();
    onState(original);

    // Optional real CLI check. Do not submit input or log terminal contents.
    if(testAgents) {
      report.agents=[];
      for(const provider of ['antigravity','claude']) {
        step='start '+provider;
        openTab({kind:'agent',account:provider}).catch(e=>{report.agentError=e.message;});
        await until('render '+provider,()=>{
          const tab=selected();
          must(!report.agentError&&!tab?.exited,'CLI exited');
          if(tab?.provider!==provider||tab.opening||account(provider).running!==1)return false;
          const buffer=tab.term.buffer.active;
          for(let n=0;n<buffer.length;n++)if(buffer.getLine(n)?.translateToString(true).trim().length>=5)return true;
          return false;
        },10000);
        await delay(900);
        const tab=selected();
        showHome();
        must(!$('#home .badge').textContent||!tab.exited,'agent tab lost');
        await api.close(tab.id);
        dispose(tab);
        await until('stop '+provider,()=>!account(provider).running&&!selected());
        report.agents.push(provider);
      }
    }

    step='open shell';
    const start=performance.now();
    await openShell();
    const t=selected();
    must(window.Terminal&&t?.ready,'runtime load');
    const screenSize=()=>{
      const rect=t.node.querySelector('.xterm-screen').getBoundingClientRect();
      return [t.term.cols,t.term.rows,rect.width,rect.height].join('/');
    };
    const initialSize=screenSize();
    must(t.gpu||t.noGpu||!window.WebglAddon,'renderer chosen on open');
    function has(needle){
      const b=t.term.buffer.active;
      for(let n=0;n<b.length;n++)if(b.getLine(n)?.translateToString(true).includes(needle))return true;
      return false;
    }
    await until('shell ready',()=>has('PS ')&&account('default').running===1&&$('.term.on'),8000);
    report.shellMs=Math.round(performance.now()-start);
    step='terminal memory';
    must(t.samples.length===3&&durationText(3723000)==='1:02:03'&&ramSize(1250000000)==='1,25 GB','sample schedule and formatting');
    const previousSample=t.memory;
    $('#term-bar .ram').click();
    await until('private RAM available',()=>t.memory!==previousSample&&t.memory?.bytes>0&&t.memory.processes>=1);
    must($('.term.on .side-ram').textContent===ramSize(t.memory.bytes)&&$('#term-bar .age').textContent.includes('Dibuka')&&$('#term-bar .ssd').textContent===('SSD '+ramSize(t.memory.written)),'usage labels');
    report.terminalMemory=true;
    step='roundtrip';
    const io=performance.now();
    t.term.input("Write-Output ('RUST'+'PTY731')\r",true);
    await until('verify shell output',()=>has('RUSTPTY731'));
    report.echoMs=Math.round(performance.now()-io);

    // Read both keys through ConPTY without submitting anything to a model.
    t.kind='agent';
    t.term.input("Write-Output ('KEY'+'READY'); $a=[Console]::ReadKey($true); $b=[Console]::ReadKey($true); 'KEYS='+[int]$a.KeyChar+','+[int]$b.KeyChar+','+$a.Modifiers+','+$a.Key\r",true);
    await until('keyboard ready',()=>has('KEYREADY'));
    for(const shiftKey of [true,false]) {
      for(const type of ['keydown','keyup']) {
        t.term.textarea.dispatchEvent(new KeyboardEvent(type,{key:'Enter',keyCode:13,shiftKey,bubbles:true,cancelable:true}));
      }
    }
    await until('Shift+Enter produces Ctrl+J followed by plain Enter',()=>has('KEYS=10,13,Control,J'));
    report.shiftEnter=true;

    step='copy and paste keys';
    // Stand-ins, so the clipboard of the user stays as it is.
    const real=[copySelected,pasteSelected],used=[],sent=[];
    copySelected=()=>{used.push('copy');t.term.clearSelection();};
    pasteSelected=()=>used.push('paste');
    const watch=t.term.onData(s=>sent.push(s));
    const press=(key,keyCode,more)=>t.term.textarea.dispatchEvent(new KeyboardEvent('keydown',{key,keyCode,bubbles:true,cancelable:true,...more}));
    press('v',86,{ctrlKey:true});
    press('Insert',45,{shiftKey:true});
    t.term.select(0,0,3);
    press('c',67,{ctrlKey:true});
    press('c',67,{ctrlKey:true,repeat:true});
    must(used.join()==='paste,paste,copy'&&!sent.length,'keys '+used+' '+JSON.stringify(sent));
    press('c',67,{ctrlKey:true});
    must(used.length===3&&sent.length===1,'Ctrl+C without a selection stops the program');
    watch.dispose();
    [copySelected,pasteSelected]=real;
    report.clipboardKeys=true;

    // Send the same signals as Codex through real ConPTY, without a model call.
    const signal=status=>t.term.input("[Console]::Write([string][char]27+']7501;state="+status+":app=codex'+[char]7)\r",true);
    const header=$('.term.on');
    signal('working');
    await until('turn started',()=>$('.term.run .mark.run')&&$('#term-bar .mark.run'));
    let stale='';
    await phoneActions.key({key:'tab:'+t.id,name:'1',text:'Ya'}).catch(e=>{stale=e.message;});
    must(stale.includes('sudah berubah'),'an answer to an older question is refused');
    const turnStart=t.runAt;
    must(turnStart&&t.turnClock&&turnStart>=t.started,'turn starts independently of tab');
    must(header===$('.term.on'),'status replaced the row');
    step='switch views';
    const times=[];
    for(let i=0;i<20;i++){
      const begin=performance.now();
      if(i%2)showTab(t);else showHome();
      times.push(performance.now()-begin);
    }
    times.sort((a,b)=>a-b);
    report.switchMedianMs=Number(((times[9]+times[10])/2).toFixed(2));
    must(selected()===t&&has('RUSTPTY731'),'tab lost');
    step='terminal size after restoring chat';
    showHome();
    dropGpu();
    showTab(t);
    must(screenSize()===initialSize,'grid shifted on restore');
    await delay(450);
    must(screenSize()===initialSize,'terminal changed size after first paint');
    must(turnStart===t.runAt&&t.turnClock.textContent===t.timer.textContent,'clock survives switching');
    report.stableGrid=true;
    signal('done');
    await until('turn completed',()=>$('.term.on')?.textContent.toLowerCase().includes('selesai menjawab'));
    must(!t.runAt&&!t.turnClock&&!clockTimer,'turn clock stopped');
    const frozen=$('.term.on time').textContent;
    must(frozen===durationText(t.ran),'final time is shown');
    await delay(1300);
    drawWork();
    must($('.term.on time').textContent===frozen,'clock keeps moving after the turn');
    signal('blocked');
    await until('waiting',()=>$('.term.need')?.textContent.includes('jawabanmu'));
    signal('error');
    await until('turn failed',()=>$('.term.need')?.textContent.includes('error'));
    must(!t.exited,'turn closed the terminal');
    report.turnStatus=true;
    t.kind='shell';
    step='confirm closing';
    await closeTab(t);
    must(dialog.open&&dialogKey==='close','missing confirmation');
    dialog.close();
    t.term.input("exit\r",true);
    await until('natural exit',()=>t.exited&&!account('default').running&&$('.term')?.textContent.includes('Sudah berhenti'));
    must(!t.samples&&!clockTimer&&!$('#term-bar .ram'),'usage stops with terminal');
    dispose(t);
    must(!$('.term')&&!$('#no-terminals').hidden&&view==='home','closed terminal remains');

    if(codex()[0].status==='missing'){
      report.codex='not installed';
      report.pass=true;
      return api.smokeResult(report);
    }
    // Smoke mode starts the login flow without launching a browser.
    step='sign in to an existing account';
    $('#add').click();
    await delay(5);
    must(pop.querySelectorAll('.danger').length===1,'only the extra profile can be deleted');
    await pressText(pop,'Masuk ke Uji kedua · Codex');
    $('#buttons [type=submit]').click();
    await until('existing account login',()=>state.login?.id===other&&dialogKey==='waiting');
    must(!state.login.draft&&codex().length===2,'duplicate account');
    await delay(800);
    must(state.login?.id===other,'login ended early');
    await api.cancel(other);
    await until('cancel sign-in',()=>!state.login&&!dialog.open&&!account(other).busy);
    report.relogin=true;
    await api.login({name:'Uji batal',privateWindow:false});
    await until('pending',()=>state.login?.draft&&dialog.open);
    const draft=state.accounts.find(p=>p.draft);
    await delay(800);
    must(state.login&&draft,'login stopped before removal');
    remove(draft);
    $('#buttons [type=submit]').click();
    await until('remove pending',()=>codex().length===2&&!state.login&&!dialog.open);
    step='remove default must fail';
    let kept=false;
    try{await api.remove({id:'default'})}catch{kept=true}
    must(kept,'default removed');
    await openTab({kind:'shell',account:other});
    await until('second shell',()=>account(other).running===1);
    let blocked=false;
    try{await api.remove({id:other,closeTabs:false})}catch{blocked=true}
    must(blocked,'missing confirmation');
    remove(account(other),true);
    $('#buttons [type=submit]').click();
    await until('remove running',()=>codex().length===1&&!dialog.open&&panes.size===0,8000);
    must(document.documentElement.scrollWidth<=innerWidth,'layout');
    report.pass=true;
  }catch(e){report.error=step+' '+e.message;report.form=$('#form-error').textContent;report.status=state?.accounts.map(p=>p.status)}
  api.smokeResult(report);
};

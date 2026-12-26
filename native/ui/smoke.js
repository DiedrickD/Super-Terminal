'use strict';
window.runSmokeTest=async(testAgents,testNotification)=>{
  const delay=ms=>new Promise(ok=>setTimeout(ok,ms));
  const report={pass:false};
  let step='initialize';
  async function until(name,test,ms=5000){
    step=name;
    const start=performance.now();
    while(!test()){
      if(performance.now()-start>ms)throw new Error('timeout');
      await delay(25);
    }
  }
  try {
    await until('isolated profiles',()=>state.profiles.length===2&&state.profiles.every(p=>['signedOut','missing'].includes(p.status)&&!p.busy));
    const other=state.profiles[1].id;
    step='ready accounts do not auto-start Codex';
    const original=state;
    const ready=original.profiles.map(p=>({...p,status:'ready',plan:'plus'}));
    for(const active of ['default',other,'default']){
      onState({...original,profiles:ready,active});
      await Promise.resolve();
      if(panes.size||!$('#empty-buttons').textContent.includes('Codex hemat')||
        !$('#empty-buttons').textContent.includes('Codex lengkap'))throw new Error('auto launch or missing choices');
    }
    step='notulis opt-in';
    const initialNotes=await api.notes();
    if(initialNotes.config.account||initialNotes.notes.length)throw new Error('Notulis defaults');
    $('#notulis').click();
    await until('Notulis options',()=>dialog.open && dialogKey==='notes-config');
    if($('#notes-account').options.length!==3||$('#notes-account').value||$('#notes-claude').checked||
       $('#notes-agy').checked||!$('#notes-desktop').checked||!$('#notes-model')||!$('#notes-effort'))throw new Error('Notulis form');
    const account=$('#notes-account'),save=$('#buttons [type=submit]');
    if(!save.disabled||$('.notes-more').open)throw new Error('Notulis initial settings');
    account.selectedIndex=1;
    account.onchange();
    if(save.disabled||save.textContent!=='Aktifkan')throw new Error('Notulis activation');
    account.selectedIndex=0;
    account.onchange();
    dialog.close();
    await api.configureNotes({...initialNotes.config,model:'test-model',effort:'high'});
    const savedNotes=await api.notes();
    if(savedNotes.config.account||savedNotes.config.model!=='test-model'||savedNotes.config.effort!=='high')throw new Error('Notulis persistence');
    const example={at:Date.now(),source:'Codex · Uji',tab:'test',turn:'1',prompt:'contoh '.repeat(70),
      summary:'Kesimpulan — Berhasil.\nKonteks — CSV.\nPertanyaan — Lanjutkan?'};
    notulis.show({...savedNotes,notes:[example]});
    if(document.querySelectorAll('.note-summary b').length!==3||!$('.notes-prompt')||
      $('.notes-prompt p').textContent!==example.prompt)throw new Error('Notulis content');
    $('#body .notes-tools button').click();
    await until('Notulis edit',()=>dialogKey==='notes-config');
    if(!$('.notes-more').open||$('#notes-effort').value!=='high'||$('#notes-model').value!=='test-model')throw new Error('Notulis advanced options');
    dialog.close();
    report.notulis=true;
    if(testNotification){await api.testNotes();report.notificationAccepted=true;}
    onState({...original,profiles:ready,active:'default'});
    step='terminal menu with Codex';
    $('#menu').click();
    for(const title of ['Codex hemat','Codex lengkap','Riwayat · lengkap','Antigravity','Claude Code','PowerShell']) {
      if(![...pop.children].some(b=>b.textContent.trim()===title))throw new Error('missing '+title);
    }
    if(pop.getBoundingClientRect().bottom>innerHeight)throw new Error('menu overflow');
    pop.hidden=true;
    step='manual resets and automatic schedules';
    const now=Date.now(), hour=3600000;
    const sample=(remaining,count,expiry)=>({...ready[0],checked:now,limits:{
      five:{remaining,reset:now+hour},week:{remaining:100,reset:now+96*hour},
      resets:{count,expiresAt:expiry}
    }});
    const usable=sample(79,2,now+72*hour);
    const saved={...sample(80,1,now+72*hour),id:other,name:ready[1].name};
    const limited=sample(0,1,now+hour);
    limited.limits.blocked=true;
    const elapsed=sample(0,1,null);
    elapsed.limits.five.reset=now;
    for(const [p,expected] of [
      [usable,true],[saved,false],[limited,true],[elapsed,false],[sample(100,1,now+hour),false],
      [sample(99,1,now+48*hour),true],[sample(99,1,now+48*hour+1),false],
      [sample(0,0,null),false],[sample(79,2,null),true],[sample(20,1,now),false],
      [{...usable,error:'offline'},false],[{...usable,checked:now-5*60000},false],
      [{...usable,status:'signedOut'},false],[{...usable,plan:'unknown'},false],
      [{...usable,limits:{...usable.limits,resets:null}},false],
      [{...usable,limits:{...usable.limits,five:null,week:{remaining:1}}},true]
    ])if(!!manualReset(p,now)?.usable!==expected)throw new Error('wrong eligibility');
    if(scheduledReset(elapsed.limits.five,now)!=='Menunggu data'||scheduledReset(null,now)!=='—'||
       scheduledReset({reset:Date.UTC(2026,11,31,17,5)},0)!=='1 Jan 00:05')throw new Error('reset schedule in WIB');
    onState({...original,profiles:[usable,saved],active:'default'});
    const resetTimes=[...document.querySelectorAll('#accounts .reset')];
    const badge=$('#accounts .selected .manual-reset.usable');
    if(resetTimes.length!==4||resetTimes.some(t=>!t.getClientRects().length||t.scrollWidth>t.clientWidth+1)||
      !badge?.textContent.includes('Bisa reset (2)')||!badge.textContent.includes(clock(usable.limits.resets.expiresAt))||
      !$('#accounts .profile:not(.selected) .manual-reset:not(.usable)'))
      throw new Error('missing schedules or manual status');
    compare();
    if(!$('#body .manual-reset.usable')||!$('#body').textContent.includes('Reset manual'))throw new Error('comparison');
    onState({...original,profiles:[sample(99,1,now+48*hour+60000),saved],active:'default'});
    drawAccounts(now+60000);
    if(!$('#accounts .selected .manual-reset.usable')||!$('#body .is-active .manual-reset.usable'))
      throw new Error('expiry window did not update');
    drawAccounts(now+freshnessMs);
    if($('#accounts .manual-reset')||$('#body .manual-reset'))throw new Error('old reset still visible');
    onState({...original,profiles:[sample(0,0,null),{...saved,error:'offline'}],active:'default'});
    if($('#body .manual-reset')||$('#body .is-active .reset-none')?.textContent!=='Tidak ada'||
       $('#body .compare-row:not(.is-active) .reset-none')?.textContent!=='—')throw new Error('zero or unavailable resets');
    dialog.close();
    if($('#accounts .manual-reset')||panes.size)throw new Error('stale reset or unintended tab');
    report.resetUsage=true;
    onState(original);
    report.autoStart=false;
    step='deferred terminal';
    if(window.Terminal || window.FitAddon || runtime)throw new Error('eager terminal');
    if(!$('#shell') || $('#shell').disabled)throw new Error('PowerShell unavailable');
    report.lazyTerminal=true;
    step='independent agent choices';
    $('#menu').click();
    for(const {kind,name} of agents){
      if(!document.querySelector('#agent-buttons [data-kind="'+kind+'"]')||
         !pop.textContent.includes('Lanjutkan '+name)||!pop.textContent.includes('Masuk ke '+name))throw new Error('missing '+name);
    }
    pop.hidden=true;
    // Optional real CLI check. Do not submit input or log terminal contents.
    if(testAgents) {
      report.agents=[];
      for(const {kind,name} of agents) {
        step='start '+name;
        $('#agent-buttons [data-kind="'+kind+'"]').click();
        await until('render '+name,()=>{
          const tab=selected();
          if(tab?.exited)throw new Error('CLI exited');
          if(tab?.kind!==kind||tab.opening||current().running!==1)return false;
          const buffer=tab.term.buffer.active;
          for(let n=0;n<buffer.length;n++)if(buffer.getLine(n)?.translateToString(true).trim().length>=5)return true;
          return false;
        },10000);
        await delay(900);
        const tab=selected();
        if(tab.exited||!$('#access').hidden||!$('#version').hidden||
           $('#identity').textContent!==name||!$('#capacity').textContent.includes('/usage')||
           tab.light||newKind()!==kind||!$('.tab.on').textContent.includes(name))throw new Error('agent tab');
        await switchTo(other);
        await switchTo('default');
        if(selected()!==tab||tab.exited)throw new Error('agent tab lost');
        await api.close(tab.id);
        dispose(tab);
        await until('stop '+name,()=>!current().running&&!selected());
        report.agents.push(name);
      }
    }
    step='open shell';
    const start=performance.now();
    await openTab('shell');
    const t=selected();
    if(!window.Terminal || !t?.ready)throw new Error('runtime load');
    function has(needle){
      const b=t.term.buffer.active;
      for(let n=0;n<b.length;n++)if(b.getLine(n)?.translateToString(true).includes(needle))return true;
      return false;
    }
    await until('shell ready',()=>has('PS ') && current().running===1 && !!$('.selected .live.open'),8000);
    report.shellMs=Math.round(performance.now()-start);
    step='roundtrip';
    const io=performance.now();
    t.term.input("Write-Output ('RUST'+'PTY731')\r",true);
    await until('verify shell output',()=>has('RUSTPTY731'));
    report.echoMs=Math.round(performance.now()-io);
    const echo=[];
    for(let i=0;i<6;i++){
      const mark='ACK'+i;
      const begin=performance.now();
      await new Promise((resolve,reject)=>{
        const timer=setTimeout(()=>{subscription.dispose();reject(new Error('PowerShell timeout'));},3000);
        const subscription=t.term.onWriteParsed(()=>{
          if(has(mark)){clearTimeout(timer);subscription.dispose();resolve()}
        });
        t.term.input("Write-Output ('ACK'+'"+i+"')\r",true);
      });
      echo.push(performance.now()-begin);
    }
    echo.sort((a,b)=>a-b);
    report.warmEchoMedianMs=Number(((echo[2]+echo[3])/2).toFixed(2));
    // Send the same signals as Codex through real ConPTY, without a model call.
    const signal=status=>t.term.input("[Console]::Write([string][char]27+']7501;state="+status+":app=codex'+[char]7)\r",true);
    const header=$('.tab.on'),card=$('.profile.selected');
    signal('working');
    await until('turn started',()=>$('.tab.on .running') && $('.selected .live.running'));
    if(header!==$('.tab.on') || card!==$('.profile.selected'))throw new Error('status replaced tab or profile');
    step='switch accounts';
    const times=[];
    for(let i=0;i<20;i++){
      const now=performance.now();
      await switchTo(i%2?'default':other);
      times.push(performance.now()-now);
      if(state.active!==(i%2?'default':other)||document.querySelectorAll('.profile .running').length!==1)throw new Error('status');
    }
    times.sort((a,b)=>a-b);
    report.switchMedianMs=Number(((times[9]+times[10])/2).toFixed(2));
    report.switchP95Ms=Number(times[18].toFixed(2));
    if(header!==$('.tab.on') || selected()!==t||!has('RUSTPTY731'))throw new Error('tab lost');
    signal('done');
    await until('turn completed',()=>$('.tab.on .done')?.textContent==='Selesai' && $('.selected .live.done'));
    if(current().running!==1 || t.exited || selected()!==t)throw new Error('turn closed session');
    compare();
    if(!$('#body .is-active .live.done'))throw new Error('comparison missing completion');
    dialog.close();
    signal('working');
    await until('next turn',()=>$('.selected .live.running') && !$('.tab .done'));
    signal('blocked');
    await until('waiting',()=>$('.selected .live.waiting') && $('.tab .waiting'));
    signal('error');
    await until('turn failed',()=>$('.selected .live.error') && $('.tab .error'));
    report.turnStatus=true;
    step='close naturally';
    t.term.input("exit\r",true);
    await until('natural exit',()=>t.exited&&!current().running&&$('.selected .live.done')&&$('.tab .done'));
    dispose(t);
    if(!$('.selected .live.none'))throw new Error('status retained after tab closed');
    if(current().status==='missing'){
      report.codex='not installed';
      report.pass=true;
      return api.smokeResult(report);
    }
    // Repeat the actual menu and submit sequence on an existing signed-out
    // profile. Smoke mode starts the login flow without launching a browser.
    step='re-login existing profile';
    $('#accounts').children[1].querySelector('.ctrl').click();
    await until('profile menu',()=>!pop.hidden);
    [...pop.children].find(b=>b.textContent.trim()==='Login ulang').click();
    await until('login dialog',()=>dialog.open && dialogKey==='login');
    $('#buttons [type=submit]').click();
    await until('existing profile login',()=>state.login?.id===other && dialogKey==='waiting');
    if(state.login.draft || state.profiles.length!==2)throw new Error('duplicate profile');
    await delay(800);
    if(state.login?.id!==other)throw new Error('login ended early');
    await api.cancel(other);
    await until('cancel re-login',()=>!state.login && !dialog.open && !state.profiles[1].busy);
    if(state.profiles[1].id!==other || state.active!=='default')throw new Error('profile changed');
    report.relogin=true;
    await api.login({name:'Uji batal',privateWindow:false});
    await until('pending',()=>state.login?.draft&&dialog.open);
    const draft=state.profiles.find(p=>p.draft);
    await delay(800);
    if(!state.login||!draft||!state.profiles.some(p=>p.id===draft.id))throw new Error('login stopped before removal');
    remove(draft);
    $('#buttons [type=submit]').click();
    await until('remove pending',()=>state.profiles.length===2&&!state.login&&!dialog.open);
    step='remove default must fail';
    let protectedDefault=false;
    try{await api.remove({id:'default'})}catch{protectedDefault=true}
    if(!protectedDefault)throw new Error('default removed');
    await switchTo(other);
    await openTab('shell');
    await until('second shell',()=>current().running===1);
    let blocked=false;
    try{await api.remove({id:other,closeTabs:false})}catch{blocked=true}
    if(!blocked)throw new Error('missing confirmation');
    await api.refresh(other);
    remove(current());
    $('#buttons [type=submit]').click();
    await until('remove running',()=>state.profiles.length===1&&state.active==='default'&&!dialog.open&&panes.size===0,8000);
    if(document.documentElement.scrollWidth>innerWidth)throw new Error('layout');
    report.pass=true;
  }catch(e){report.error=step+' '+e.message;report.form=$('#form-error').textContent;report.status=state?.profiles.map(p=>p.status)}
  api.smokeResult(report);
};

'use strict';
window.runSmokeTest=async(testAgents)=>{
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
    step='manual resets and automatic schedules';
    const now=Date.now(), hour=3600000;
    const sample=(remaining,count,expiry)=>({...ready[0],checked:now,limits:{
      five:{remaining,reset:now+hour},week:{remaining:100,reset:now+96*hour},
      resets:{count,expiresAt:expiry}
    }});
    const usable=sample(79,2,now+72*hour);
    const saved={...sample(80,1,now+72*hour),id:other,name:ready[1].name};
    for(const [p,expected] of [
      [usable,true],[saved,false],[sample(100,1,now+hour),false],
      [sample(99,1,now+48*hour),true],[sample(99,1,now+48*hour+1),false],
      [sample(0,0,null),false],[sample(79,2,null),true],[sample(20,1,now),false],
      [{...usable,error:'offline'},false],[{...usable,checked:now-6*60000},false],
      [{...usable,limits:{...usable.limits,resets:null}},false],
      [{...usable,limits:{...usable.limits,five:null,week:{remaining:1}}},true]
    ])if(!!manualReset(p,now)?.usable!==expected)throw new Error('wrong eligibility');
    onState({...original,profiles:[usable,saved],active:'default'});
    const resetTimes=[...document.querySelectorAll('#accounts .reset')];
    if(resetTimes.length!==4||resetTimes.some(t=>!t.getClientRects().length||t.scrollWidth>t.clientWidth+1)||
      !$('#accounts .selected .manual-reset.usable')||!$('#accounts .profile:not(.selected) .manual-reset:not(.usable)'))
      throw new Error('missing schedules or manual status');
    compare();
    if(!$('#body .manual-reset.usable')||!$('#body').textContent.includes('Reset manual'))throw new Error('comparison');
    dialog.close();
    onState({...original,profiles:[sample(0,0,null),{...saved,error:'offline'}],active:'default'});
    if($('#accounts .manual-reset')||panes.size)throw new Error('stale reset or unintended tab');
    report.resetUsage=true;
    onState(original);
    report.autoStart=false;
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
    function has(needle){
      const b=t.term.buffer.active;
      for(let n=0;n<b.length;n++)if(b.getLine(n)?.translateToString(true).includes(needle))return true;
      return false;
    }
    await until('shell ready',()=>has('PS ') && current().running===1 && !!$('.selected .running'),8000);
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
    if(selected()!==t||!has('RUSTPTY731'))throw new Error('tab lost');
    step='close naturally';
    t.term.input("exit\r",true);
    await until('natural exit',()=>t.exited&&!current().running&&!$('.profile .running'));
    dispose(t);
    if(current().status==='missing'){
      report.codex='not installed';
      report.pass=true;
      return api.smokeResult(report);
    }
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

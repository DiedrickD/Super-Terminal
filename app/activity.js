'use strict';

// A Codex turn can finish while its PTY is still open. Only an exit event
// changes the lifetime of a tab. Status reports are for display only.
const activity=(()=>{
  const labels={
    running:'Berjalan',waiting:'Menunggu',error:'Gagal',done:'Selesai',
    stopped:'Dihentikan',ready:'Siap',open:'Terbuka',none:'Berhenti'
  };
  const priority=Object.keys(labels);
  const states=new Map([
    ['working','running'],['blocked','waiting'],['error','error'],
    ['done','done'],['idle','ready'],['clear','open']
  ]);

  function watch(tab,reply,change) {
    tab.activity='open';
    // xterm handles split reads and both BEL and ST terminators. Ignore
    // subtask records: a child finishing does not finish the parent turn.
    return tab.term.parser.registerOscHandler(7501,data=>{
      if(tab.exited)return true;
      if(data==='?') {
        reply('\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\');
        return true;
      }
      if(data.length>8192 || /(?:^|:)id=/.test(data))return true;
      const next=states.get(/(?:^|:)state=([^:]+)/.exec(data)?.[1]);
      if(!next || next===tab.activity)return true;
      // Reading the result may produce idle. Keep the outcome visible
      // until the next turn. An idle event alone never implies success.
      if(next==='ready' && ['done','error'].includes(tab.activity))return true;
      tab.why=next==='waiting'&&{permission:'Beri izin di terminal',auth:'Masuk lagi ke layanan yang diminta',question:'Jawab pertanyaan agen'}[/(?:^|:)kind=([^:]+)/.exec(data)?.[1]]||'';
      tab.activity=next;
      change();
      return true;
    });
  }

  function finish(tab,code) {
    tab.exited=true;
    // Windows reports STATUS_CONTROL_C_EXIT as either a signed or unsigned DWORD.
    const stopped=code==null || code===130 || (code>>>0)===0xc000013a;
    tab.activity=code===0?'done':stopped?'stopped':'error';
    const message=code===0?'Sesi selesai':stopped?'Sesi dihentikan':'Sesi gagal';
    return message+(code==null?'':' (kode '+code+')');
  }

  function summary(tabs) {
    // A successful tab must not hide work or requests on other tabs.
    const counts=new Map();
    for(const tab of tabs) {
      const key=tab.activity||'open';
      counts.set(key,(counts.get(key)||0)+1);
    }
    const key=priority.find(k=>counts.has(k))||'none';
    const count=counts.get(key)||0;
    return {key,label:labels[key]+(count>1?' · '+count:'')};
  }

  return {watch,finish,summary,labels};
})();
if(typeof module!=='undefined')module.exports=activity;

// Both renderers own the same tab map and keep hidden PTYs attached.
function watchActivity(tab,onChange) {
  activity.watch(tab,chunk=>api.input({id:tab.id,chunk}),()=>{
    if(!panes.has(tab.id))return;
    if(onChange)return onChange(tab);
    if(tab.profile===state.active)drawTabs();
    drawAccounts();
  });
}

function liveStatus(profile) {
  const tabs=forProfile(profile.id);
  const {key,label}=activity.summary(tabs);
  const node=el('span','live '+key,label);
  const open=tabs.filter(t=>!t.exited).length;
  node.title=label+' · '+open+' terminal terbuka';
  return node;
}

function tabCaption(button,tab,name) {
  const key=tab.activity||'open';
  button.append(el('span','',name));
  if(key!=='open')button.append(el('small','activity '+key,activity.labels[key]));
  const title=name+' · '+activity.labels[key];
  button.title=title+' · '+tab.dir;
  return title;
}

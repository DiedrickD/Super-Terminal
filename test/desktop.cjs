'use strict';
// Run in Electron. The mock profile gets an empty Codex home, never a copy of the real session.
const { app, BrowserWindow,dialog }=require('electron');
const path=require('node:path'),fs=require('node:fs'),os=require('node:os'),crypto=require('node:crypto');
const assert=require('node:assert/strict');
const out=path.resolve(__dirname,'../build');
fs.mkdirSync(out,{recursive:true});
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'st-ui-'));
const dir=path.join(tmp,'SuperTerminal'),other=crypto.randomUUID();
fs.mkdirSync(path.join(dir,'profiles',other),{recursive:true});
fs.writeFileSync(path.join(dir,'profiles.json'),JSON.stringify({profiles:[{id:'default',name:'Utama'},{id:other,name:'Pengujian'}]}));
process.env.LOCALAPPDATA=tmp;
const log=(...args)=>fs.appendFileSync(path.join(out,'desktop.log'),args.join(' ')+'\n');
fs.writeFileSync(path.join(out,'desktop.log'),'Testing in '+tmp+'\n');
dialog.showErrorBox=(_t,message)=>{log('error box',message);app.exit(1);};
BrowserWindow.prototype.show=function(){};
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
function finish(code) {
  if(code) return app.exit(code);
  // Follow the production close path, including the open terminal confirmation.
  dialog.showMessageBox=async()=>({response:1});
  for(const win of BrowserWindow.getAllWindows())win.close();
}
setTimeout(()=>{log('TIMEOUT');finish(1);},60000);
app.on('browser-window-created',(_event,win)=>{
  const web=win.webContents;
  web.on('console-message',evt=>{if(evt.message)log('console',evt.message.slice(0,185));});
  web.on('render-process-gone',(_evt,reason)=>log('crash',reason.reason));
  web.once('did-finish-load',async()=>{
    const js=s=>web.executeJavaScript(s,true);
    const inTerminal=text=>'Array.from({length:selected().term.buffer.active.length},(_,i)=>selected().term.buffer.active.getLine(i)?.translateToString(true)).some(line=>line?.includes('+JSON.stringify(text)+'))';
    const until=async(s,ms=15000)=>{
      for(let i=0;i<ms/200;i++) { if(await js('!!('+s+')'))return; await sleep(200); }
      throw new Error('Condition failed '+s+' view '+await js('JSON.stringify({empty:document.querySelector("#empty-note").textContent,notice:document.querySelector("#notice").textContent,status:state?.profiles.map(p=>p.status),tabs:panes.size})'));
    };
    const snap=async(name)=>{
      await js('document.querySelectorAll(".email").forEach(e=>{ if(e.textContent.includes("@"))e.textContent="Akun pribadi"; })');
      await sleep(270);
      fs.writeFileSync(path.join(out,name+'.png'),(await web.capturePage()).toPNG());
    };
    try {
      log('loaded');
      await until('window.desktop && typeof state!=="undefined" && state?.profiles?.length===2');
      log('state received');
      await until('current()?.limits?.week && current()?.limits?.five && selected()?.ready');
      await sleep(3600);
      log('ready',await js('JSON.stringify({five:current().limits.five.remaining,week:current().limits.week.remaining,date:!!current().period,rows:selected().term.rows,cols:selected().term.cols,hasCodex:document.querySelector(".xterm-rows")?.innerText.includes("Codex")})'));
      await snap('desktop');
      await js('document.querySelector("#compare").click()');
      await until('dialog.open && document.querySelectorAll("button.compare-row").length===2');
      await snap('compare');
      await js('document.querySelector("#dismiss").click()');
      await sleep(300);
      await js('document.querySelector("#add").click()');
      await until('dialog.open && !!document.getElementById("nickname")');
      await snap('login');
      await js('document.querySelector("#dismiss").click()');
      await sleep(280);
      await js('document.querySelector("#compare").click()');
      await until('dialog.open && dialogKey==="compare"');
      await js('document.querySelectorAll("button.compare-row")[1].click()');
      await until('current().status==="signedOut" && !selected()');
      await js('document.querySelector("#shell").click()');
      await until('selected()?.kind==="shell" && selected().ready');
      await until(inTerminal('PS '));
      await js('selected().term.input("Write-Output (\'SUPER\' + \'CHECK42\')\\r",true)');
      await until(inTerminal('SUPERCHECK42'));
      log('powershell input accepted');
      win.setSize(860,580);
      await sleep(550);await snap('small');
      await js('document.querySelector(".select").click()');
      await until('state.active==="default" && selected()?.kind==="codex"');
      await js('document.querySelectorAll(".select")[1].click()');
      await until('selected()?.kind==="shell" && !selected().exited && '+inTerminal('SUPERCHECK42'));
      log('terminal retained across switch');
      const signal=state=>js('Array.from(panes.values()).find(t=>t.kind==="shell").term.write("\\x1b]7501;state='+state+':app=codex\\x07")');
      await signal('working');
      await until('$(".selected .live.running") && $(".tab .running")');
      await js('document.querySelector(".select").click()');
      await until('state.active==="default" && selected()?.kind==="codex"');
      await signal('done');
      await until('$(".profile:not(.selected) .live.done") && selected().kind==="codex"');
      await js('document.querySelectorAll(".select")[1].click()');
      await until('$(".selected .live.done") && $(".tab .done")?.textContent==="Selesai" && !selected().exited');
      await signal('working');
      await until('$(".selected .live.running") && !$(".tab .done")');
      await signal('done');
      await until('$(".tab .done") && !selected().exited');
      await js('document.querySelector(".tab .icon").click()');
      await until('dialog.open && dialogKey==="close"');
      await js('document.querySelector("#buttons [type=submit]").click()');
      await until('!selected() && !dialog.open');
      await js('document.querySelector(".select").click()');
      await until('selected()?.kind==="codex" && !selected().exited');
      assert(await js('document.documentElement.scrollWidth===innerWidth'));
      log('PASS');
      finish(0);
    } catch(e){log('FAIL',String(e).slice(0,430));try{await snap('failed');}catch{}finish(1);}
  });
});
require('../app/main.cjs');

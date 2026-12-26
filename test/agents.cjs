'use strict';
// Opt-in, no prompts or screenshots of CLI output. Run with npm run test:agents.
const {app, BrowserWindow, dialog}=require('electron');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {agentCommand}=require('../app/agents.cjs');
const base=fs.mkdtempSync(path.join(os.tmpdir(),'st-agents-'));
const work=path.join(base,'Workspace with spaces');
const data=path.join(base,'SuperTerminal');
const out=path.resolve(__dirname,'../build');
for(const dir of [work,data,out]) fs.mkdirSync(dir,{recursive:true});
fs.writeFileSync(path.join(data,'profiles.json'),JSON.stringify({folder:work}));
// Exercise the missing-Codex path without touching the user's actual profiles.
require('../app/codex.cjs').findCodex=()=>null;
process.env.Path=[path.dirname(agentCommand('antigravity').exe),process.env.Path].join(path.delimiter);
process.env.LOCALAPPDATA=base;
BrowserWindow.prototype.show=function(){};
dialog.showErrorBox=(_title,error)=>{console.error(error);app.exit(1);};
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
setTimeout(()=>app.exit(1),45000).unref();
app.once('browser-window-created',(_event,win)=>{
  const web=win.webContents;
  const js=src=>web.executeJavaScript(src,true);
  const until=async condition=>{
    for(let i=0;i<100;i++) {
      if(await js('!!('+condition+')'))return;
      await delay(120);
    }
    throw new Error('Timeout waiting for '+condition);
  };
  web.once('did-finish-load',async()=>{
    try {
      await until('apiReady && current()?.status==="missing"');
      assert.equal(await js('state.folder'),work);
      assert(await js('!$("#new").disabled && $("#access").hidden && !panes.size'));
      win.setSize(840,550);
      await delay(300);
      fs.writeFileSync(path.join(out,'agents.png'),(await web.capturePage()).toPNG());
      for(const kind of ['antigravity','claude']){
        assert(await js('!!document.querySelector("#agent-buttons [data-kind='+kind+']")'));
      }
      await js('$("#new").click()');
      await until('!pop.hidden && pop.textContent.includes("Lanjutkan Antigravity") && pop.textContent.includes("Lanjutkan Claude Code")');
      assert(await js('pop.textContent.includes("Masuk ke Antigravity") && pop.textContent.includes("Masuk ke Claude Code")'));
      assert(await js('pop.getBoundingClientRect().bottom<=innerHeight && document.documentElement.scrollWidth<=innerWidth'));
      await delay(120);
      fs.writeFileSync(path.join(out,'agents-menu.png'),(await web.capturePage()).toPNG());
      await js('pop.firstElementChild.click()');
      for(const [kind,name] of [['antigravity','Antigravity'],['claude','Claude Code']]){
        if(kind==='claude')await js('document.dispatchEvent(new KeyboardEvent("keydown",{ctrlKey:true,shiftKey:true,key:"K"}))');
        await until('selected()?.kind==="'+kind+'" && selected().ready && !selected().exited');
        await until('Array.from({length:selected().term.rows},(_,i)=>selected().term.buffer.active.getLine(i)?.translateToString(true).trim().length).some(n=>n>=5)');
        await delay(900);
        assert.equal(await js('selected().dir'),work);
        assert.equal(await js('$("#identity").textContent'),name);
        assert(await js('!selected().exited && $("#access").hidden && $("#version").hidden && $("#capacity").textContent.includes("/usage")'));
        assert.equal(await js('newKind()'),kind);
        console.log(name+' rendered without Codex');
      }
      await js('cycle()');
      assert(await js('selected().kind==="antigravity" && !selected().exited'));
      for(let left=1;left>=0;left--){
        await js('closeTab(selected())');
        await js('$("#buttons [type=submit]").click()');
        await until('!dialog.open && panes.size==='+left);
      }
      win.once('closed',()=>console.log('PASS agent tabs and window shutdown'));
      win.close();
    } catch(error) {
      console.error(error);
      app.exit(1);
    }
  });
});
require('../app/main.cjs');

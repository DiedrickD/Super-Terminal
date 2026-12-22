'use strict';
const { app, BrowserWindow, Menu, dialog, ipcMain, shell, powerMonitor } = require('electron');
const { spawn, execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const pty = require('node-pty');
const { Profiles, protect } = require('./profiles.cjs');
const { findCodex, terminalCommand, environment, closeClients } = require('./codex.cjs');

const data=path.join(process.env.LOCALAPPDATA,'SuperTerminal');
const page=pathToFileURL(path.join(__dirname,'index.html')).href;
const edge=[process.env['ProgramFiles(x86)'],process.env.ProgramFiles].filter(Boolean)
  .map(p=>path.join(p,'Microsoft','Edge','Application','msedge.exe')).find(f=>fs.existsSync(f));
let win, accounts, bin, version='', closing=false, checkingClose=false;
const terminals=new Map();

app.setName('Super Terminal');
app.setAppUserModelId('Local.SuperTerminal');
app.setPath('userData',path.join(data,'runtime'));
app.setPath('sessionData',path.join(data,'runtime'));
app.commandLine.appendSwitch('disable-http-cache');
if (!app.requestSingleInstanceLock()) app.quit();
else {
  app.on('second-instance',()=>{if(win){if(win.isMinimized()) win.restore(); win.show(); win.focus();}});
  app.whenReady().then(start).catch(error=>{
    const msg=error.message?.startsWith('Codex CLI') ? error.message :
      'Gagal menyiapkan berkas lokal. Cek izin folder %LOCALAPPDATA%\\SuperTerminal dan instalasi Codex CLI.';
    dialog.showErrorBox('Super Terminal',msg);
    app.quit();
  });
}
function send(name,value) {
  if (!closing && win && !win.isDestroyed() && !win.webContents.isDestroyed()) win.webContents.send(name,value);
}
function fatalClose() {
  closing=true;
  closeClients();
  for(const {term} of terminals.values()) {try{term.kill();}catch{}}
  terminals.clear();
}
function requestClose(event) {
  if (closing || (!terminals.size && !accounts?.login)) return;
  event.preventDefault();
  if (checkingClose) return;
  checkingClose=true;
  dialog.showMessageBox(win,{
    type:'question',buttons:['Kembali','Tutup aplikasi'],cancelId:0,defaultId:0,
    title:'Super Terminal',message:'Tutup Super Terminal?',
    detail:'Semua terminal dan proses login di jendela ini akan berhenti. Akun yang sudah masuk tetap tersimpan.'
  }).then(({response})=>{
    checkingClose=false;
    if (response===1) {fatalClose();win.close();}
  });
}
function isOwner(event) {
  return !closing && win && !win.isDestroyed() && event.sender===win.webContents &&
    event.senderFrame===win.webContents.mainFrame && event.senderFrame.url===page;
}
function active(id) {
  if (accounts.active!==id) throw new Error('Pilih akun ini terlebih dahulu.');
  return accounts.row(id);
}
function hasTerminal(id) {
  return Array.from(terminals.values()).some(t=>t.profile===id);
}
function dims(cols,rows) {
  return [Math.min(600,Math.max(10,Number.isInteger(cols)?cols:80)),
    Math.min(300,Math.max(3,Number.isInteger(rows)?rows:24))];
}
function openTerminal({id,profile,kind,cols,rows}) {
  active(profile);
  if (!/^[0-9a-f-]{36}$/.test(id) || terminals.has(id)) throw new Error('ID terminal tidak valid.');
  if (accounts.login?.id===profile || accounts.removing.has(profile)) throw new Error('Profil sedang diubah.');
  if (kind!=='shell' && accounts.runtime.get(profile)?.status!=='ready') throw new Error('Masuk dengan akun Plus terlebih dahulu.');
  const home=accounts.home(profile);
  const dir=accounts.folder;
  if (!fs.existsSync(dir)) throw new Error('Pilih folder kerja yang masih tersedia.');
  const {exe,args}=terminalCommand(bin,kind);
  const [w,h]=dims(cols,rows);
  const term=pty.spawn(exe,args,{name:'xterm-256color',cols:w,rows:h,cwd:dir,
    env:environment(home,bin),useConpty:true,useConptyDll:true});
  const entry={term,profile};
  terminals.set(id,entry);
  term.onData(chunk=>{if(terminals.get(id)===entry) send('output',{id,chunk});});
  term.onExit(({exitCode})=>{
    if (terminals.get(id)!==entry) return;
    terminals.delete(id);
    send('exit',{id,exitCode});
    if (!closing) void accounts.refresh(profile);
  });
  return dir;
}
function closeTerm(id) {
  const t=terminals.get(id);
  if (t) {
    active(t.profile);
    t.term.kill();
    terminals.delete(id);
  }
}
function openBrowser(url,privateWindow) {
  if (!privateWindow || !edge) return shell.openExternal(url);
  return new Promise((resolve,reject)=>{
    const browser=spawn(edge,['--inprivate','--new-window',url],{stdio:'ignore',detached:true});
    browser.once('error',reject);
    browser.once('spawn',()=>{browser.unref();resolve();});
  });
}
function bindIPC() {
  const actions={
    state:()=>({state:accounts.snapshot(),version,edge:!!edge}),
    refresh:id=>id?accounts.refresh(id):accounts.refreshAll(),
    choose:id=>accounts.choose(id),
    edit:({id,name,date})=>accounts.edit(id,name,date),
    login:params=>{
      if (params.id && hasTerminal(params.id)) throw new Error('Tutup terminal profil ini sebelum login ulang.');
      if (params.id && !['other','signedOut','offline'].includes(accounts.runtime.get(params.id)?.status)) {
        throw new Error('Gunakan Tambah akun untuk masuk ke akun lain.');
      }
      return accounts.startLogin(params,openBrowser);
    },
    cancel:()=>accounts.cancelLogin(),
    remove:id=>{
      if (hasTerminal(id)) throw new Error('Tutup terminal akun ini sebelum mengeluarkannya.');
      return accounts.remove(id);
    },
    folder:async()=>{
      const {canceled,filePaths}=await dialog.showOpenDialog(win,{
        title:'Pilih folder untuk terminal baru',defaultPath:accounts.folder,properties:['openDirectory','createDirectory']
      });
      if (!canceled && filePaths[0]) { accounts.changeFolder(filePaths[0]); return true; }
      return false;
    },
    billing:()=>shell.openExternal('https://chatgpt.com/#settings/Subscription'),
    usage:()=>shell.openExternal('https://chatgpt.com/codex/settings/usage'),
    open:openTerminal,
    close:closeTerm
  };
  for(const [name,action] of Object.entries(actions)) {
    ipcMain.handle('st-'+name,async(event,payload)=>{
      if (!isOwner(event)) return {error:'Jendela tidak dikenali.'};
      try {return {value:await action(payload)};}
      catch(error){
        const known=/^(Pilih |Akun |Login |ID terminal |Masuk |Profil |Selesaikan |Tutup |Gunakan |Nama profil |Tanggal |Tunggu |Layanan Codex )/;
        return {error:known.test(error.message) ? error.message :
          (name==='open'?'Terminal tidak bisa dibuka. Periksa folder dan instalasi Codex.':'Perintah gagal. Silakan coba lagi.')};
      }
    });
  }
  ipcMain.on('input',(event,{id,chunk})=>{
    const t=terminals.get(id);
    if (!isOwner(event) || !t || t.profile!==accounts.active || typeof chunk!=='string' || chunk.length>1048576) return;
    try {t.term.write(chunk);} catch {}
  });
  ipcMain.on('resize',(event,{id,cols,rows})=>{
    const t=terminals.get(id);
    if (!isOwner(event) || !t || t.profile!==accounts.active) return;
    try { t.term.resize(...dims(cols,rows)); } catch {}
  });
}
async function start() {
  protect(data);
  bin=findCodex();
  version=execFileSync(bin,['--version'],{windowsHide:true,encoding:'utf8',timeout:6000}).match(/[\d.]+/)?.[0] || '';
  accounts=new Profiles(data,bin,state=>send('state',state));
  accounts.onNotice=msg=>send('notice',msg);
  bindIPC();
  Menu.setApplicationMenu(null);
  win=new BrowserWindow({
    title:'Super Terminal',show:false,width:1280,height:810,minWidth:840,minHeight:550,
    backgroundColor:'#111315',titleBarStyle:'hidden',
    titleBarOverlay:{color:'#191b1e',symbolColor:'#d0d3d5',height:49},
    icon:path.join(__dirname,'logo.ico'),
    webPreferences:{
      preload:path.join(__dirname,'preload.cjs'),sandbox:true,nodeIntegration:false,contextIsolation:true,
      webSecurity:true,webviewTag:false,devTools:false,spellcheck:false,backgroundThrottling:false
    }
  });
  const web=win.webContents;
  web.on('will-navigate',e=>e.preventDefault());
  web.on('will-attach-webview',e=>e.preventDefault());
  web.setWindowOpenHandler(()=>({action:'deny'}));
  web.session.setPermissionRequestHandler((_wc,_permission,callback)=>callback(false));
  web.session.setPermissionCheckHandler(()=>false);
  web.on('before-input-event',(event,key)=>{
    if (key.key==='F5') event.preventDefault();
  });
  win.on('close',requestClose);
  win.on('closed',()=>{win=null;app.quit();});
  app.on('will-quit',fatalClose);
  win.once('ready-to-show',()=>win?.show());
  await win.loadURL(page);
  void accounts.refreshAll();
  const refresh=()=>{if(!closing) void accounts.refreshAll();};
  setInterval(refresh,180000).unref();
  powerMonitor.on('resume',refresh);
  win.on('focus',()=>{
    const a=accounts.runtime.get(accounts.active);
    if (a?.checked && Date.now()-a.checked>60000) void accounts.refresh(accounts.active);
  });
}

'use strict';
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFileSync } = require('node:child_process');
const { Client, accountInfo, quota, periodEnd, validLoginURL } = require('./codex.cjs');
const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;
const isDate = s => typeof s === 'string' && /^\d{4}-\d\d-\d\d$/.test(s) &&
  Number.isFinite(Date.parse(s)) && new Date(s).toISOString().slice(0,10) === s;

function protect(root) {
  fs.mkdirSync(root,{recursive:true});
  if (fs.lstatSync(root).isSymbolicLink()) throw new Error('Folder data tidak boleh berupa tautan.');
  const system = path.join(process.env.SystemRoot,'System32');
  const run = (file,args) => execFileSync(path.join(system,file),args,{windowsHide:true,encoding:'utf8',timeout:8000});
  const sid = run('whoami.exe',['/user','/fo','csv','/nh']).match(/S-1-[0-9-]+/)?.[0];
  if (!sid) throw new Error('Pengguna Windows tidak terdeteksi.');
  run('icacls.exe',[root,'/inheritance:r','/grant:r','*'+sid+':(OI)(CI)F','*S-1-5-18:(OI)(CI)F','/Q']);
}

function label(value) {
  if (typeof value !== 'string') return '';
  return value.replace(/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g,'').trim().slice(0,36);
}

class Profiles {
  constructor(root, bin, publish, {makeClient, standardHome}={}) {
    this.root=root;
    this.bin=bin;
    this.publish=publish;
    this.makeClient=makeClient || (dir => new Client(this.bin,dir));
    this.standardHome=standardHome || path.join(os.homedir(),'.codex');
    this.file=path.join(root,'profiles.json');
    this.runtime=new Map();
    this.pending=new Map();
    this.login=null;
    this.removing=new Set();
    const data=fs.existsSync(this.file) ? JSON.parse(fs.readFileSync(this.file,'utf8')) : {};
    const rows = data.profiles || [{id:'default',name:'Utama'}];
    if (!Array.isArray(rows) || rows[0]?.id !== 'default' || new Set(rows.map(a=>a.id)).size !== rows.length) {
      throw new Error('Daftar akun tidak bisa dibaca.');
    }
    this.rows=rows.map(p=>{
      this.home(p.id);
      return {id:p.id,name:label(p.name) || 'Profil',manualDate:isDate(p.manualDate) ? p.manualDate : '',
        owner:typeof p.owner === 'string' ? p.owner : ''};
    });
    this.active=this.rows.find(p=>p.id === data.active)?.id || 'default';
    this.folder=os.homedir();
    try {
      if (typeof data.folder==='string' && path.isAbsolute(data.folder) && fs.statSync(data.folder).isDirectory())
        this.folder=data.folder;
    } catch {}
    this.save();
  }
  home(id) {
    if (id === 'default') return this.standardHome;
    if (typeof id !== 'string' || !uuid.test(id)) throw new Error('Profil tidak valid.');
    const dir=path.join(this.root,'profiles',id);
    const parent=path.dirname(dir);
    if (fs.existsSync(parent) && fs.lstatSync(parent).isSymbolicLink()) throw new Error('Folder profil tidak valid.');
    if (fs.existsSync(dir) && fs.lstatSync(dir).isSymbolicLink()) throw new Error('Folder profil tidak valid.');
    return dir;
  }
  row(id) {
    const p=this.rows.find(p=>p.id === id);
    if (!p) throw new Error('Akun tidak ditemukan.');
    return p;
  }
  save() {
    const tmp=this.file+'.tmp';
    fs.writeFileSync(tmp,JSON.stringify({active:this.active,folder:this.folder,profiles:this.rows},null,2));
    fs.renameSync(tmp,this.file);
  }
  snapshot() {
    return {
      active:this.active, folder:this.folder,
      login:this.login ? {id:this.login.id,name:this.row(this.login.id).name} : null,
      profiles:this.rows.map(p=>{
        const info=this.runtime.get(p.id) || {status:this.bin?'checking':'missing'};
        return {id:p.id,name:p.name,manualDate:p.manualDate,...info,
          busy:this.pending.has(p.id) || this.removing.has(p.id) || this.login?.id===p.id};
      })
    };
  }
  emit() { this.publish(this.snapshot()); }
  choose(id) {
    this.row(id);
    this.active=id;
    this.save();
    this.emit();
    const s=this.runtime.get(id);
    if (!s?.checked || s.error || Date.now()-s.checked>30000) void this.refresh(id);
  }
  changeFolder(dir) {
    if (!path.isAbsolute(dir) || !fs.statSync(dir).isDirectory()) throw new Error('Folder tidak ditemukan.');
    this.folder=dir;
    this.save();
    this.emit();
  }
  edit(id,name,date) {
    const row=this.row(id);
    if (!label(name)) throw new Error('Nama profil harus diisi.');
    if (date && !isDate(date)) throw new Error('Tanggal tidak valid.');
    row.name=label(name);
    row.manualDate=date || '';
    this.save();
    this.emit();
  }
  async refreshAll() {
    const queue=this.rows.map(p=>p.id);
    const worker=async()=>{
      while(queue.length) {
        const id=queue.shift();
        if (this.rows.some(p=>p.id===id)) await this.refresh(id);
      }
    };
    await Promise.all([worker(),worker()]);
  }
  refresh(id) {
    this.row(id);
    if (!this.bin) return Promise.resolve();
    if (this.login?.id===id || this.removing.has(id)) return Promise.resolve();
    if (this.pending.has(id)) return this.pending.get(id);
    const task=this.check(id).catch(()=>{
      this.runtime.set(id,{...this.runtime.get(id),status:'offline',error:'Profil belum bisa dibaca. Coba lagi.'});
    }).finally(()=>{this.pending.delete(id); this.emit();});
    this.pending.set(id,task);
    this.emit();
    return task;
  }
  async check(id,renew=false) {
    const row=this.row(id), home=this.home(id);
    if (!fs.existsSync(home)) {
      this.runtime.set(id,{status:'signedOut'});
      return;
    }
    let previous=this.runtime.get(id);
    const client=this.makeClient(home);
    try {
      await client.init();
      const account=accountInfo(await client.request('account/read',{refreshToken:renew}));
      if (account.status!=='ready') {
        this.runtime.set(id,account);
        return;
      }
      const owner=account.email ? crypto.createHash('sha256').update(account.email.toLowerCase()).digest('hex') : '';
      if (owner && owner !== row.owner) {
        if (row.owner) row.manualDate='';
        row.owner=owner;
        this.save();
      }
      const needsLogin=previous?.status==='signedOut';
      if (previous?.email!==account.email || previous?.status!=='ready') previous={};
      if (!needsLogin && !renew) {
        this.runtime.set(id,{...previous,...account,period:periodEnd(home,account),error:''});
        this.emit();
      }
      const result=await client.request('account/rateLimits/read');
      const limits=quota(result);
      if (limits.plan && limits.plan!=='plus' && limits.plan!=='unknown') {
        this.runtime.set(id,{status:'other',email:account.email,plan:limits.plan});
        return;
      }
      this.runtime.set(id,{...account,limits,period:periodEnd(home,account,result.accountId),checked:Date.now()});
    } catch(e) {
      // Codex normally refreshes the managed session itself. Ask it once if the
      // server reports an authentication failure. Never rotate on every poll.
      if (e.expired && !renew) {
        client.close();
        return this.check(id,true);
      }
      const prev=this.runtime.get(id);
      this.runtime.set(id,e.expired ? {status:'signedOut',email:prev?.email} :
        {...prev,status:prev?.status==='ready'?'ready':'offline',error:'Kuota gagal diperbarui. Cek koneksi lalu coba lagi.'});
    } finally {client.close();}
  }
  async startLogin({id,name,privateWindow},openBrowser) {
    if (!this.bin) throw new Error('Codex CLI belum terpasang. Pasang @openai/codex lalu buka ulang aplikasi.');
    if (this.login) throw new Error('Selesaikan login yang sedang berjalan.');
    if (id) {
      this.row(id);
      if (this.pending.has(id) || this.removing.has(id)) throw new Error('Tunggu sampai pengecekan selesai.');
      if (id === 'default' && this.runtime.get(id)?.status!=='signedOut') throw new Error('Gunakan Tambah akun untuk login lain.');
    } else {
      id=crypto.randomUUID();
      const row={id,name:label(name) || 'Akun '+(this.rows.length+1),manualDate:'',owner:''};
      this.rows.push(row);
      this.save();
    }
    const home=this.home(id);
    if (!fs.existsSync(home)) fs.mkdirSync(home,{recursive:true});
    if (id!=='default' && !fs.existsSync(path.join(home,'config.toml'))) {
      fs.writeFileSync(path.join(home,'config.toml'),'forced_login_method = "chatgpt"\ncli_auth_credentials_store = "file"\n',{flag:'wx'});
    }
    const client=this.makeClient(home);
    const attempt={id,client};
    this.login=attempt;
    this.emit();
    const finish=(ok,note)=>{
      if (this.login!==attempt) return;
      this.login=null;
      clearTimeout(attempt.timer);
      client.close();
      this.emit();
      void this.refresh(id).then(()=>{
        const info=this.runtime.get(id);
        if (ok && info?.status==='ready') {
          this.choose(id);
          const duplicate=this.rows.find(p=>p.id!==id && info.email && this.runtime.get(p.id)?.email===info.email);
          this.onNotice?.(duplicate?'Email sama dengan '+duplicate.name+'. Kedua profil berbagi kuota akun tersebut.':'Akun Plus terhubung.');
        } else if (ok && info?.status==='other') {
          this.onNotice?.('Akun terhubung, tetapi paketnya bukan Plus.');
        } else if (note) this.onNotice?.(note);
      });
    };
    attempt.finish=finish;
    client.once('closed',()=>finish(false,'Koneksi login terputus. Silakan coba lagi.'));
    client.on('login',msg=>{
      if (msg?.loginId && msg.loginId===attempt.loginId) finish(msg.success,'Login belum selesai. Silakan coba lagi.');
    });
    attempt.timer=setTimeout(()=>void this.cancelLogin('Waktu login habis. Silakan coba lagi.'),5*60*1000);
    try {
      await client.init();
      const result=await client.request('account/login/start',{type:'chatgpt'});
      if (this.login!==attempt) return;
      if (result?.type!=='chatgpt' || !result.loginId || !validLoginURL(result.authUrl)) throw new Error();
      attempt.loginId=result.loginId;
      await openBrowser(result.authUrl,!!privateWindow);
    } catch {
      if (this.login!==attempt) return;
      finish(false,'Browser gagal dibuka. Coba lagi melalui menu akun.');
    }
  }
  async cancelLogin(note) {
    const a=this.login;
    if (!a) return;
    if (a.loginId) {
      try {await a.client.request('account/login/cancel',{loginId:a.loginId},3000);} catch {}
    }
    a.finish(false,note);
  }
  async remove(id) {
    if (!this.bin) throw new Error('Codex CLI diperlukan untuk mengeluarkan akun.');
    if (id==='default') throw new Error('Profil bawaan juga digunakan oleh Codex di luar aplikasi.');
    this.row(id);
    if (this.login?.id===id || this.pending.has(id) || this.removing.has(id)) throw new Error('Profil sedang digunakan.');
    this.removing.add(id);
    this.emit();
    let client;
    try {
      const home=this.home(id);
      if (fs.existsSync(home)) {
        client=this.makeClient(home);
        await client.init();
        await client.request('account/logout');
      }
      this.rows=this.rows.filter(p=>p.id!==id);
      if (this.active===id) this.active='default';
      this.runtime.delete(id);
      this.save();
    } finally {client?.close(); this.removing.delete(id); this.emit();}
  }
}
module.exports={Profiles,protect,isDate,label};

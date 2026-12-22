'use strict';
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');
const readline = require('node:readline');
const { EventEmitter } = require('node:events');

function findCodex() {
  const arch = process.arch === 'arm64' ? 'arm64' : 'x64';
  const target = arch === 'arm64' ? 'aarch64-pc-windows-msvc' : 'x86_64-pc-windows-msvc';
  const packages = [path.join(process.env.APPDATA, 'npm'), path.join(process.env.ProgramFiles, 'nodejs')];
  for (const base of packages) {
    const parent = path.join(base, 'node_modules', '@openai');
    const name = 'codex-win32-' + arch;
    for (const pkg of [path.join(parent, 'codex', 'node_modules', '@openai', name),
      path.join(parent, name), path.join(parent, 'codex')]) {
      for (const sub of ['bin', 'codex']) {
        const file = path.join(pkg, 'vendor', target, sub, 'codex.exe');
        if (fs.existsSync(file)) return file;
      }
    }
  }
  for (const base of [path.join(os.homedir(), '.local', 'bin'),path.join(os.homedir(), '.codex', 'bin')]) {
    const file = path.join(base, 'codex.exe');
    if (fs.existsSync(file)) return file;
  }
  throw new Error('Codex CLI belum ditemukan. Pasang @openai/codex lewat npm lalu buka ulang aplikasi.');
}

function environment(home, bin, source = process.env) {
  const env = {};
  for (const [k,v] of Object.entries(source)) {
    if (!/^(CODEX_|OPENAI_|CHATGPT_|ELECTRON_|NODE_OPTIONS$|NODE_PATH$|RUST_LOG$|RUST_BACKTRACE$|ANTHROPIC_API_KEY$)/i.test(k)) env[k] = v;
  }
  const key = Object.keys(env).find(k => k.toLowerCase() === 'path') || 'Path';
  const dir = path.dirname(bin);
  env[key] = [dir,path.resolve(dir,'..','codex-path'),env[key]].filter(Boolean).join(path.delimiter);
  return { ...env, CODEX_HOME:home, TERM:'xterm-256color', COLORTERM:'truecolor' };
}

function terminalCommand(bin, kind) {
  if (kind === 'shell') return {
    exe: path.join(process.env.SystemRoot, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'),
    args: ['-NoLogo','-NoProfile']
  };
  if (!['codex','resume'].includes(kind)) throw new Error('Jenis terminal tidak dikenal.');
  const args = ['--no-daemon','--sandbox','danger-full-access','--ask-for-approval','never',
    '-c','model_provider="openai"','-c','forced_login_method="chatgpt"'];
  if (kind === 'resume') args.push('resume');
  return {exe:bin,args};
}

function accountInfo(response) {
  const a = response?.account;
  if (!a) return { status:'signedOut',email:'',plan:'' };
  if (a.type !== 'chatgpt') return {status:'other',email:'',plan:''};
  const plan = a.planType?.toLowerCase() || 'unknown';
  return {status:plan === 'plus' ? 'ready' : 'other', email:a.email || '',plan};
}

function quota(response) {
  const q = response?.rateLimitsByLimitId?.codex ?? response?.rateLimits;
  if (!q || (q.limitId && q.limitId !== 'codex')) throw new Error('missing bucket');
  function find(n) {
    const w = [q.primary,q.secondary].find(w => w?.windowDurationMins === n);
    if (!w || !Number.isFinite(w.usedPercent) || w.usedPercent < 0) return null;
    return {
      remaining:Math.max(0,100 - w.usedPercent),
      reset:Number.isSafeInteger(w.resetsAt) && w.resetsAt > 0 ? w.resetsAt * 1000 : null
    };
  }
  return {five:find(300),week:find(10080), blocked:response.ordinaryUsageAllowed === false,
    plan:q.planType ?? null};
}

// Only a display hint from this Codex profile. It never authorizes requests.
// Keep all sensitive fields inside the main process. Never send or persist the raw payload.
function periodEnd(home, account, accountId) {
  if (account.status !== 'ready' || !account.email) return null;
  try {
    const file = path.join(home,'auth.json');
    const stat = fs.lstatSync(file);
    if (!stat.isFile() || stat.size > 1024 * 1024) return null;
    const encoded = JSON.parse(fs.readFileSync(file,'utf8')).tokens?.id_token;
    if (!encoded) return null;
    const payload = JSON.parse(Buffer.from(encoded.split('.')[1], 'base64url').toString('utf8'));
    const meta = payload['https://api.openai.com/auth'];
    if (!meta || payload.email?.toLowerCase() !== account.email.toLowerCase()) return null;
    if (accountId && meta.chatgpt_account_id && accountId !== meta.chatgpt_account_id) return null;
    if (meta.chatgpt_plan_type && meta.chatgpt_plan_type !== 'plus') return null;
    const until = meta.chatgpt_subscription_active_until;
    if (typeof until !== 'string' || !/^\d{4}-\d\d-\d\dT/.test(until)) return null;
    const ms = Date.parse(until);
    return Number.isFinite(ms) ? ms : null;
  } catch { return null; }
}

function validLoginURL(url) {
  try {
    const u = new URL(url);
    return u.protocol === 'https:' && !u.port && !u.username && !u.password &&
      ['auth.openai.com','auth0.openai.com','chatgpt.com'].includes(u.hostname);
  } catch { return false; }
}

function rpcError(message) {
  const err = new Error('Layanan Codex belum merespons.');
  if (/401|unauthori[sz]ed|refresh_token_(expired|reused|invalidated)|please sign in again|not logged in|login required/i.test(message || '')) {
    err.expired = true;
  }
  return err;
}

const clients = new Set();
class Client extends EventEmitter {
  constructor(bin,home) {
    super();
    this.child = spawn(bin,['app-server','--stdio','-c','model_provider="openai"'],{
      cwd:os.homedir(),env:environment(home,bin),windowsHide:true,stdio:['pipe','pipe','ignore']
    });
    this.pending = new Map();
    this.seq = 0;
    this.done = false;
    clients.add(this);
    this.child.once('error',()=>this.close());
    this.child.once('exit',()=>{clients.delete(this);this.close();});
    this.child.stdin.on('error',()=>this.close());
    this.lines = readline.createInterface({input:this.child.stdout});
    this.lines.on('line',line=>{
      let msg;
      try {msg=JSON.parse(line);} catch {return;}
      const item = this.pending.get(msg.id);
      if (item && !msg.method) {
        this.pending.delete(msg.id);
        clearTimeout(item.timer);
        if (msg.error) item.reject(rpcError(msg.error.message));
        else item.resolve(msg.result);
      } else if (msg.method === 'account/login/completed') {
        this.emit('login',msg.params);
      }
    });
  }
  request(method, params, timeout=25000) {
    if (this.done) return Promise.reject(rpcError());
    return new Promise((resolve,reject)=>{
      const id = ++this.seq;
      const timer = setTimeout(()=>{
        this.pending.delete(id);
        reject(rpcError());
      },timeout);
      this.pending.set(id,{resolve,reject,timer});
      this.child.stdin.write(JSON.stringify({id,method,params}) + '\n');
    });
  }
  async init() {
    await this.request('initialize',{clientInfo:{name:'super_terminal',title:'Super Terminal',version:'1.0.0'}});
    this.child.stdin.write('{"method":"initialized"}\n');
  }
  close() {
    if (this.done) return;
    this.done = true;
    for (const item of this.pending.values()) {
      clearTimeout(item.timer);
      item.reject(rpcError());
    }
    this.pending.clear();
    this.lines.close();
    this.child.stdin.end();
    this.emit('closed');
    setTimeout(()=>{if (this.child.exitCode === null && !this.child.killed) this.child.kill();},1500).unref();
  }
}
function closeClients() {
  for (const c of clients) { c.close(); if (c.child.exitCode === null) c.child.kill(); }
}
module.exports = { findCodex, environment, terminalCommand, accountInfo, quota, periodEnd, validLoginURL,
  rpcError, Client, closeClients };

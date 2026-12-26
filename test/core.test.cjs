'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {EventEmitter}=require('node:events');
const fs=require('node:fs');
const path=require('node:path');
const os=require('node:os');
const {Profiles,isDate}=require('../app/profiles.cjs');
const {agentCommand,agentFor,terminalEnvironment}=require('../app/agents.cjs');
const {quota,terminalCommand,environment,validLoginURL,accountInfo,periodEnd,rpcError}=require('../app/codex.cjs');

const plus={account:{type:'chatgpt',email:'one@example.invalid',planType:'plus'}};
function usage(five=18,week=77) {
  return {ordinaryUsageAllowed:true,rateLimitsByLimitId:{codex:{
    planType:'plus',
    primary:{windowDurationMins:300,usedPercent:five,resetsAt:1829912020},
    secondary:{windowDurationMins:10080,usedPercent:week,resetsAt:1829912620}
  }}};
}
function fixture(t) {
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'super-terminal-unit-'));
  const home=path.join(root,'personal');
  fs.mkdirSync(home);
  const calls=[],clients=[];
  const fake={read:()=>plus,limits:()=>usage(),start:()=>({type:'chatgpt',loginId:'login-test',authUrl:'https://auth.openai.com/test'})};
  const makeClient=dir=>{
    const client=new EventEmitter();
    client.init=async()=>{};
    client.request=async(method,params)=>{
      calls.push({dir,method,params});
      if(method==='account/read')return fake.read(dir,params);
      if(method==='account/rateLimits/read')return fake.limits(dir);
      if(method==='account/login/start')return fake.start(dir);
      if(['account/login/cancel','account/logout'].includes(method))return {};
      throw new Error('unexpected RPC');
    };
    client.close=()=>{};
    clients.push(client);
    return client;
  };
  const options={makeClient,standardHome:home};
  const profiles=new Profiles(root,'not-used',()=>{},options);
  t.after(()=>{
    assert.equal(path.dirname(root),os.tmpdir());
    assert.match(path.basename(root),/^super-terminal-unit-[a-zA-Z0-9]+$/);
    fs.rmSync(root,{recursive:true,force:true});
  });
  return {profiles,root,home,calls,clients,options,fake};
}
async function done(p,id) {
  while(p.pending.has(id))await p.pending.get(id);
  await new Promise(resolve=>setImmediate(resolve));
}

test('quota follows durations, converts seconds to ms, and ignores unrelated buckets',()=>{
  const data=usage();
  const bucket=data.rateLimitsByLimitId.codex;
  [bucket.primary,bucket.secondary]=[bucket.secondary,bucket.primary];
  data.rateLimits={limitId:'another',primary:{usedPercent:0,windowDurationMins:300}};
  assert.equal(quota(data).week.remaining,23);
  assert.equal(quota(data).five.remaining,82);
  assert.equal(quota(data).five.reset,1829912020000);
  assert.throws(()=>quota({rateLimits:data.rateLimits}));
});
test('no fabricated window or recovery when the backend blocks ordinary use',()=>{
  const q=quota({ordinaryUsageAllowed:false,rateLimits:{secondary:{windowDurationMins:10080,usedPercent:106}}});
  assert.equal(q.five,null);
  assert.equal(q.week.remaining,0);
  assert.equal(q.week.reset,null);
  assert.equal(q.blocked,true);
  assert.equal(quota({rateLimits:{primary:{windowDurationMins:60,usedPercent:1}}}).five,null);
});
test('only signed-in ChatGPT Plus identities enable Codex',()=>{
  assert.equal(accountInfo(plus).status,'ready');
  assert.equal(accountInfo({account:{type:'chatgpt',planType:'free'}}).status,'other');
  assert.equal(accountInfo({account:{type:'apiKey'}}).status,'other');
  assert.equal(accountInfo({account:null}).status,'signedOut');
});
test('credentials are not inherited from the shell, and the mode is scoped to the CLI',()=>{
  const env=environment('profile','bin/codex.exe',{Path:'P',OpenAI_API_KEY:'x',CODEX_HOME:'wrong',CODEX_THREAD_ID:'x',ELECTRON_RUN_AS_NODE:'1'});
  assert.equal(env.CODEX_HOME,'profile');
  assert.equal(env.OpenAI_API_KEY,undefined);
  assert.equal(env.CODEX_THREAD_ID,undefined);
  assert.equal(env.ELECTRON_RUN_AS_NODE,undefined);
  assert.deepEqual(terminalCommand('bin','codex').args.slice(0,5),
    ['--no-daemon','--sandbox','danger-full-access','--ask-for-approval','never']);
  assert.equal(terminalCommand('bin','resume').args.at(-1),'resume');
  assert.throws(()=>terminalCommand('bin','unknown'));
});
test('only official browser login addresses are accepted',()=>{
  assert(validLoginURL('https://auth.openai.com/oauth/authorize'));
  for(const url of ['https://auth.openai.com.example.test','http://auth.openai.com','file:///c:/file','https://a@chatgpt.com','https://chatgpt.com:8400/','not-a-url'])assert(!validLoginURL(url));
});
test('agent commands use fixed executables and only the requested continuation option',t=>{
  const {root}=fixture(t);
  const source={LOCALAPPDATA:root,USERPROFILE:root,Path:'.;relative'};
  for(const [kind,folder,file] of [['antigravity','agy/bin','agy.exe'],['claude','.local/bin','claude.exe']]) {
    const exe=path.join(root,folder,file);
    assert.throws(()=>agentCommand(kind,source),/tidak ditemukan/);
    fs.mkdirSync(path.dirname(exe),{recursive:true});
    fs.writeFileSync(exe,'');
    assert.deepEqual(agentCommand(kind,source),{exe,args:[]});
    assert.deepEqual(agentCommand(kind+'-continue',source),{exe,args:['--continue']});
    assert.deepEqual(agentCommand(kind+'-login',source),{exe,args:kind==='claude'?['auth','login']:['login']});
    assert.equal(agentCommand(kind,{Path:'"'+path.dirname(exe)+'"'}).exe,exe);
  }
  for(const invalid of ['claude --version','agy.exe','antigravity-continue & exit','__proto__']) {
    assert.equal(agentFor(invalid),null);
    assert.throws(()=>terminalCommand('codex.exe',invalid),/tidak dikenal/);
  }
});
test('each agent uses its own environment without the active Codex profile',()=>{
  const source={Path:'normal',Codex_Home:'other',OPENAI_API_KEY:'ignore',ANTHROPIC_AUTH_TOKEN:'example',
    Claude_Config_Dir:'claude',GEMINI_API_KEY:'gemini',ELECTRON_RUN_AS_NODE:'1',WEBVIEW2_USER_DATA_FOLDER:'dir'};
  const claude=terminalEnvironment(source,'claude'), agy=terminalEnvironment(source,'antigravity');
  for(const env of [claude,agy]) {
    for(const name of ['Codex_Home','CODEX_HOME','OPENAI_API_KEY','ELECTRON_RUN_AS_NODE','WEBVIEW2_USER_DATA_FOLDER']) assert(!Object.hasOwn(env,name));
    assert.equal(env.Path,'normal');
    assert.equal(env.TERM,'xterm-256color');
  }
  assert.equal(claude.ANTHROPIC_AUTH_TOKEN,'example');
  assert.equal(claude.Claude_Config_Dir,'claude');
  assert.equal(claude.GEMINI_API_KEY,undefined);
  assert.equal(agy.GEMINI_API_KEY,'gemini');
  assert.equal(agy.ANTHROPIC_AUTH_TOKEN,undefined);
  assert.equal(agy.Claude_Config_Dir,undefined);
});
test('missing Codex does not require a login or start an account client',async t=>{
  const {root,options,calls}=fixture(t);
  const p=new Profiles(root,null,()=>{},options);
  await p.refreshAll();
  assert.equal(p.snapshot().profiles[0].status,'missing');
  await assert.rejects(p.startLogin({name:'Test'},()=>{}),/Codex CLI/);
  assert.equal(p.snapshot().profiles.length,1);
  assert.equal(calls.length,0);
  assert.throws(()=>terminalCommand(null,'codex'),/Codex CLI/);
  assert.equal(path.basename(terminalCommand(null,'shell').exe),'powershell.exe');
});
test('period is a display hint for the matching identity, independent of login expiry',t=>{
  const {home}=fixture(t);
  const date='2027-04-03T18:00:00Z';
  const payload={email:plus.account.email,exp:123,'https://api.openai.com/auth':{chatgpt_account_id:'match',chatgpt_subscription_active_until:date}};
  fs.writeFileSync(path.join(home,'auth.json'),JSON.stringify({tokens:{id_token:'example.'+Buffer.from(JSON.stringify(payload)).toString('base64url')+'.test'}}));
  assert.equal(periodEnd(home,accountInfo(plus),'match'),Date.parse(date));
  assert.equal(periodEnd(home,accountInfo(plus),'different'),null);
  assert.equal(periodEnd(home,{...accountInfo(plus),email:'other@example.invalid'}),null);
  assert(isDate('2028-02-29'));
  assert(!isDate('2027-02-29'));
});
test('account switching keeps each session and usage separate across restarts',async t=>{
  const {profiles:p,root,home,calls,clients,options,fake}=fixture(t);
  fake.read=dir=>dir===home?plus:{account:{...plus.account,email:'two@example.invalid'}};
  fake.limits=dir=>dir===home?usage(10):usage(72);
  await p.refreshAll();
  await p.startLogin({name:'Kedua',privateWindow:true},async(url,priv)=>{assert(priv);assert(validLoginURL(url));});
  const id=p.login.id;
  clients.at(-1).emit('login',{success:true,loginId:'login-test'});
  await done(p,id);
  assert.equal(p.active,id);
  assert.notEqual(p.home(id),home);
  assert.equal(p.runtime.get(id).limits.five.remaining,28);
  assert.equal(p.runtime.get('default').limits.five.remaining,90);
  p.choose('default');p.choose(id);p.choose('default');p.choose(id);
  assert(!calls.some(c=>c.method==='account/logout'));
  assert.equal(calls.filter(c=>c.method==='account/login/start').length,1);
  p.edit(id,'Dua','2028-04-30');
  const reopened=new Profiles(root,'bin',()=>{},options);
  assert.equal(reopened.active,id);
  assert.equal(reopened.row(id).manualDate,'2028-04-30');
  const stored=fs.readFileSync(p.file,'utf8');
  assert(!/example.invalid|authUrl|id_token|login-test|access_token/.test(stored));
  assert.throws(()=>p.home('../outside'));
  await assert.rejects(p.remove('default'));
  await p.remove(id);
  assert.equal(calls.filter(c=>c.method==='account/logout').length,1);
  assert.notEqual(calls.find(c=>c.method==='account/logout').dir,home);
});
test('manual and automatic refresh share a request and retain timestamped data on network failure',async t=>{
  const {profiles:p,calls,fake}=fixture(t);
  await Promise.all([p.refresh('default'),p.refresh('default'),p.refreshAll()]);
  assert.equal(calls.filter(c=>c.method==='account/rateLimits/read').length,1);
  const checked=p.runtime.get('default').checked;
  fake.limits=()=>{throw rpcError('offline');};
  await p.refreshAll();
  const stale=p.runtime.get('default');
  assert(stale.error);
  assert.equal(stale.checked,checked);
  assert.equal(stale.limits.five.remaining,82);
  assert(!calls.some(c=>c.params?.refreshToken));
});
test('managed session refresh is retried once on auth failure, with no automatic logout',async t=>{
  const {profiles:p,calls,fake}=fixture(t);
  let count=0;
  fake.limits=()=>{if(!count++)throw rpcError('401 unauthorized');return usage(29);};
  await p.refreshAll();
  assert.equal(calls.filter(c=>c.params?.refreshToken).length,1);
  assert.equal(p.runtime.get('default').limits.five.remaining,71);
  fake.limits=()=>{throw rpcError('401');};
  await p.refreshAll();
  assert.equal(p.runtime.get('default').status,'signedOut');
  assert.equal(calls.filter(c=>c.params?.refreshToken).length,2);
  assert(!calls.some(c=>c.method==='account/logout'));
});
test('aborting browser login keeps the other account and does not change its credentials',async t=>{
  const {profiles:p,calls,home,fake}=fixture(t);
  fake.read=dir=>dir===home?plus:{account:null};
  await p.refreshAll();
  await p.startLogin({name:'Batal'},async()=>{});
  const id=p.login.id;
  await p.cancelLogin();await done(p,id);
  assert.equal(p.active,'default');
  assert.equal(p.runtime.get(id).status,'signedOut');
  assert.equal(p.runtime.get('default').status,'ready');
  assert(!calls.some(c=>c.method==='account/logout'));
  assert(!calls.some(c=>c.dir===home && c.method.startsWith('account/login')));
});

test('work search is exact first and forgives typos only when nothing matches',()=>{
  const code=require('node:fs').readFileSync(require('node:path').join(__dirname,'../native/ui/work.js'),'utf8').replace(/\r/g,'');
  const part=code.slice(code.indexOf('/** Whether `word`'),code.indexOf('const rowText'));
  const search=new Function(part+'return search;')();
  const rows=['Tarik data stok gudang','Perbaikan impor stok','Cek Teleport','Laporan Homeowner'];
  const find=q=>search(rows,q,r=>r);
  assert.deepEqual(find('STOK'),rows.slice(0,2));
  assert.deepEqual(find('gudnag tarik'),[rows[0]]);
  assert.deepEqual(find('telepot'),[rows[2]]);
  assert.deepEqual(find('homeonwer'),[rows[3]]);
  assert.deepEqual(find('xyzz'),[]);
  assert.deepEqual(find('stk'),[]);
  assert.deepEqual(find(''),rows);
});

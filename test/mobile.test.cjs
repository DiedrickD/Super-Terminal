'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const zlib=require('node:zlib');
const {createHost,seal,unseal,pairKey}=require('../mobile/server.cjs');
const json=b=>JSON.parse(b.toString());
const pack=v=>Buffer.from(JSON.stringify(v));

/** The same steps as the Android app. */
class Phone {
  constructor(origin){this.origin=origin;this.n=0;this.seen=[];this.waits=[];}
  post(path,body,id){return fetch(this.origin+path,{method:'POST',headers:id?{'x-device':id}:{},body});}
  async pair(url,pin,name='HP Uji') {
    const key=pairKey(Buffer.from(new URL(url).hash.slice(1),'base64url'));
    const r=await this.post('/pair',seal(key,'pair',pack({pin,name})));
    if(r.status!==200)return r.status;
    const d=json(unseal(key,'paired',Buffer.from(await r.arrayBuffer())));
    this.id=d.id;this.key=Buffer.from(d.key,'base64url');
    return 200;
  }
  async open(fresh='a'.repeat(22)) {
    const r=await this.post('/stream',seal(this.key,'stream',pack({fresh})),this.id);
    if(r.status!==200)return r.status;
    const inflate=zlib.createInflateRaw();
    let text='',raw=Buffer.alloc(0),seq=0;
    inflate.on('data',d=>{
      text+=d;
      for(let i;(i=text.indexOf('\n'))>=0;text=text.slice(i+1)){this.seen.push(JSON.parse(text.slice(0,i)));this.waits.forEach(f=>f());}
    });
    (async()=>{for await(const part of r.body){
      raw=Buffer.concat([raw,part]);
      while(raw.length>=4&&raw.length>=4+raw.readUInt32BE()) {
        const size=raw.readUInt32BE();
        inflate.write(unseal(this.key,'s:'+fresh+':'+seq++,raw.subarray(4,4+size)));
        raw=raw.subarray(4+size);
      }
    }})().catch(()=>{this.closed=true;}).then(()=>{this.closed=true;this.waits.forEach(f=>f());});
    this.sid=(await this.until(m=>m.t==='hello')).sid;
    return 200;
  }
  until(test) {
    return new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(Error('no message')),2000);
      const look=()=>{const m=this.seen.find(test);if(m){clearTimeout(timer);resolve(m);}};
      this.waits.push(look);look();
    });
  }
  async do(op,data,{n=++this.n,sid=this.sid}={}) {
    const r=await this.post('/do',seal(this.key,'do',pack({sid,n,op,data})),this.id);
    if(r.status!==200)return r.status;
    return json(unseal(this.key,'done:'+sid+':'+n,Buffer.from(await r.arrayBuffer())));
  }
}
async function fixture(t,answer=m=>({value:{op:m.op}})) {
  const sent=[];
  const host=createHost(m=>{
    sent.push(m);
    if(m.type==='do'&&m.id)host.receive({type:'done',id:m.id,...answer(m)});
  },{pc:'PC Uji',version:'0'});
  await new Promise(r=>host.server.listen(0,'127.0.0.1',r));
  t.after(()=>{host.server.closeAllConnections();host.server.close();});
  const origin='http://127.0.0.1:'+host.server.address().port;
  host.online(origin);
  const offer=()=>{host.receive({type:'offer'});return sent.findLast(m=>m.type==='offer');};
  const phone=new Phone(origin);
  return {host,sent,origin,offer,phone,ready:async()=>{const o=offer();assert.equal(await phone.pair(o.url,o.pin),200);assert.equal(await phone.open(),200);}};
}
const row=(key,kind,more={})=>({key,kind,title:'Judul '+key,...more});

test('pairing needs the QR secret and the PIN, works once and names the phone',async t=>{
  const {offer,phone,sent,origin}=await fixture(t);
  assert.equal(await phone.pair(origin+'/#'+'x'.repeat(43),'000000'),410);
  const o=offer(),wrong=o.pin==='000000'?'111111':'000000';
  assert.match(o.pin,/^\d{6}$/);
  assert.equal(await phone.pair(o.url,wrong),403);
  assert.equal(await phone.pair(origin+'/#'+'x'.repeat(43),o.pin),410);
  assert.equal(await phone.pair(o.url,o.pin,'HP Uji <b>'),200);
  assert.equal(sent.find(m=>m.type==='paired').device.name,'HP Uji b');
  assert.equal(await phone.pair(o.url,o.pin),410);
});
test('five wrong PINs end the offer',async t=>{
  const {offer,phone,sent}=await fixture(t);
  const o=offer(),wrong=o.pin==='000000'?'111111':'000000';
  for(let i=0;i<5;i++)assert.equal(await phone.pair(o.url,wrong),403);
  assert.equal(await phone.pair(o.url,o.pin),410);
  assert.match(sent.at(-1).reason,/lima kali/);
});
test('a phone gets the whole board, then only changes, sealed on the way',async t=>{
  const {host,phone,ready}=await fixture(t);
  host.receive({type:'board',reset:true,rows:[row('a','run'),row('b','need')],gone:[],info:{folders:['C:\\x']}});
  await ready();
  const first=await phone.until(m=>m.t==='board');
  assert.deepEqual([first.full,first.rows.length,first.info.folders[0]],[true,2,'C:\\x']);
  host.receive({type:'board',rows:[row('a','new')],gone:['b']});
  const next=await phone.until(m=>m.t==='board'&&!m.full);
  assert.deepEqual([next.rows[0].kind,next.gone],['new',['b']]);
  host.receive({type:'live',data:{key:'a',text:'rahasia'}});
  assert.equal((await phone.until(m=>m.t==='live')).text,'rahasia');
});
test('requests count once and only on the open stream',async t=>{
  const {phone,ready,sent}=await fixture(t,m=>m.op==='mark'?{error:'Tidak bisa.'}:{value:{op:m.op}});
  await ready();
  assert.deepEqual(await phone.do('reply',{text:'halo'}),{value:{op:'reply'}});
  assert.deepEqual(await phone.do('mark',{}),{error:'Tidak bisa.'});
  assert.equal(await phone.do('reply',{},{n:1}),409);
  assert.equal(await phone.do('reply',{},{sid:'lain'}),409);
  assert.equal(sent.filter(m=>m.type==='do'&&m.id).length,2);
  const old=phone.sid;
  await phone.open('b'.repeat(22));
  phone.sid=phone.seen.findLast(m=>m.t==='hello').sid;
  assert.equal(await phone.do('reply',{},{n:50,sid:old}),409);
});
test('a revoked or unknown phone is refused at once',async t=>{
  const {host,phone,ready}=await fixture(t);
  await ready();
  host.receive({type:'revoke',id:phone.id});
  await new Promise(r=>setTimeout(r,80));
  assert.equal(phone.closed,true);
  assert.equal(await phone.do('reply',{}),401);
  assert.equal(await phone.open(),401);
  const id=phone.id;
  phone.key=Buffer.alloc(32);
  host.receive({type:'devices',list:[{id,name:'x',key:Buffer.alloc(32,1).toString('base64url')}]});
  assert.equal(await phone.open(),401);
});
test('the page offers the app and shows no source files',async t=>{
  const {origin}=await fixture(t);
  for(const path of ['/','/app.js','/app.css','/192.png']){
    const r=await fetch(origin+path);
    assert.equal(r.status,200);
    assert.equal(r.headers.get('cache-control'),'no-store');
  }
  for(const path of ['/server.cjs','/package.json','/.env','/../test'])assert.equal((await fetch(origin+path)).status,404);
  assert.equal((await fetch(origin+'/stream',{method:'POST'})).status,401);
});

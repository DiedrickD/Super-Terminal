'use strict';
// Relay between the Android app and Super Terminal. ngrok carries the traffic but only sees sealed bytes.
// Paired phones are kept by the app, never by this process.
const http=require('node:http'),fs=require('node:fs'),path=require('node:path'),zlib=require('node:zlib');
const {randomBytes,randomInt,createHmac,createCipheriv,createDecipheriv,timingSafeEqual}=require('node:crypto');
const {spawn}=require('node:child_process');
const {createInterface}=require('node:readline');

const OFFER_MS=300000,BEAT_MS=60000,ANSWER_MS=30000,MAX_BODY=64*1024;
const files={'/':['index.html','text/html; charset=utf-8'],'/app.css':['app.css','text/css'],'/app.js':['app.js','text/javascript'],
  '/192.png':['192.png','image/png']};

/** AES-256-GCM. `use` binds a message to its purpose and place, so it cannot be replayed elsewhere. */
function seal(key,use,data) {
  const iv=randomBytes(12),c=createCipheriv('aes-256-gcm',key,iv);
  c.setAAD(Buffer.from(use));
  return Buffer.concat([iv,c.update(data),c.final(),c.getAuthTag()]);
}
function unseal(key,use,data) {
  if(data.length<28)throw Error('short');
  const d=createDecipheriv('aes-256-gcm',key,data.subarray(0,12));
  d.setAAD(Buffer.from(use));
  d.setAuthTag(data.subarray(-16));
  return Buffer.concat([d.update(data.subarray(12,-16)),d.final()]);
}
const pairKey=secret=>createHmac('sha256',secret).update('super-terminal pair').digest();
const pack=value=>Buffer.from(JSON.stringify(value));

/** Everything a stream sends shares one deflate window, so a repeated terminal screen costs only its changes. */
class Stream {
  constructor(res,key,fresh) {
    Object.assign(this,{res,key,fresh,seq:0,parts:[],sid:randomBytes(12).toString('base64url'),used:new Set()});
    this.zip=zlib.createDeflateRaw({level:6});
    this.zip.on('data',d=>this.parts.push(d));
    this.zip.on('error',()=>this.close());
  }
  send(value) {
    if(this.closed)return;
    // A phone that stopped reading reconnects later and gets the whole board again.
    if(this.res.writableLength>2e6)return this.close();
    this.zip.write(pack(value));
    this.zip.write('\n');
    this.zip.flush(zlib.constants.Z_SYNC_FLUSH,()=>{
      if(this.closed||!this.parts.length)return;
      const body=seal(this.key,'s:'+this.fresh+':'+this.seq++,Buffer.concat(this.parts));
      this.parts=[];
      const size=Buffer.alloc(4);
      size.writeUInt32BE(body.length);
      this.res.write(Buffer.concat([size,body]));
    });
  }
  close() {
    if(this.closed)return;
    this.closed=true;
    this.zip.close();
    this.res.destroy();
  }
}

function createHost(send,{pc='PC',version='',dir=__dirname}={}) {
  const pages=new Map(Object.entries(files).map(([url,[file,mime]])=>[url,[fs.readFileSync(path.join(dir,file)),mime]]));
  const apk=path.join(dir,'super-terminal.apk');
  const devices=new Map(),streams=new Map(),waiting=new Map(),rows=new Map();
  let origin='',offer=null,info={},seq=0;

  // The desktop window has slow timers while it is minimised, so the relay sets the pace.
  let ticking;
  function watch(key) {
    clearInterval(ticking);
    if(key)ticking=setInterval(()=>send({type:'do',id:0,op:'tick',data:{}}),1000).unref();
  }
  const each=value=>{for(const s of streams.values())s.send(value);};
  function endOffer(reason) {
    if(!offer)return;
    clearTimeout(offer.timer);
    offer=null;
    send({type:'offerEnd',reason});
  }
  function drop(id) {
    const s=streams.get(id);
    if(!s)return;
    streams.delete(id);
    s.close();
    send({type:'link',id,on:false});
    if(!streams.size){watch('');send({type:'do',id:0,op:'view',data:{}});}
  }
  /** Messages from the desktop app. */
  function receive(m) {
    switch(m.type) {
      case 'devices':
        for(const d of m.list)devices.set(d.id,{...d,key:Buffer.from(d.key,'base64url')});
        break;
      case 'offer': {
        if(!origin)return send({type:'offerEnd',reason:'Belum tersambung ke internet. Tunggu sebentar, lalu coba lagi.'});
        if(offer)clearTimeout(offer.timer);
        const secret=randomBytes(32);
        offer={key:pairKey(secret),pin:String(randomInt(0,1e6)).padStart(6,'0'),tries:0};
        offer.timer=setTimeout(()=>endOffer('QR kedaluwarsa.'),OFFER_MS);
        offer.timer.unref();
        // The part after # is never sent to a server, so ngrok does not see it either.
        send({type:'offer',url:origin+'/#'+secret.toString('base64url'),pin:offer.pin});
        break;
      }
      case 'cancel':endOffer('');break;
      case 'revoke':devices.delete(m.id);drop(m.id);break;
      case 'board': {
        if(m.reset)rows.clear();
        for(const r of m.rows)rows.set(r.key,r);
        for(const key of m.gone)rows.delete(key);
        if(m.info)info=m.info;
        each({t:'board',full:!!m.reset,rows:m.rows,gone:m.gone,...(m.info?{info}:{})});
        break;
      }
      case 'live':each({t:'live',...m.data});break;
      case 'done': {
        const answer=waiting.get(m.id);
        if(answer){waiting.delete(m.id);answer(m);}
        break;
      }
    }
  }
  const body=async req=>{
    const parts=[];
    let size=0;
    for await(const part of req){size+=part.length;if(size>MAX_BODY)throw Error('large');parts.push(part);}
    return Buffer.concat(parts);
  };
  async function handle(req,res) {
    res.setHeader('Cache-Control','no-store');
    res.setHeader('X-Content-Type-Options','nosniff');
    res.setHeader('Referrer-Policy','no-referrer');
    res.setHeader('Content-Security-Policy',"default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'; object-src 'none'");
    const end=(status,data='')=>{res.writeHead(status,{'Content-Type':'application/octet-stream'});res.end(data);};
    if(req.method==='GET') {
      if(req.url==='/super-terminal.apk'&&fs.existsSync(apk)) {
        res.writeHead(200,{'Content-Type':'application/vnd.android.package-archive','Content-Length':fs.statSync(apk).size,
          'Content-Disposition':'attachment; filename="super-terminal.apk"'});
        return fs.createReadStream(apk).pipe(res);
      }
      const page=pages.get(req.url);
      if(!page)return end(404);
      res.writeHead(200,{'Content-Type':page[1]});
      return res.end(page[0]);
    }
    if(req.method!=='POST')return end(405);
    const data=await body(req);
    if(req.url==='/pair') {
      const now=offer;
      if(!now)return end(410);
      let d;
      try {d=JSON.parse(unseal(now.key,'pair',data));}catch {return end(410);}
      const pin=Buffer.from(String(d.pin).padEnd(6).slice(0,6));
      if(!timingSafeEqual(pin,Buffer.from(now.pin))) {
        if(++now.tries>=5)endOffer('PIN salah lima kali. Buat QR baru.');
        return end(403);
      }
      const key=randomBytes(32),id=randomBytes(9).toString('base64url');
      const name=String(d.name||'HP').replace(/[^\p{L}\p{N} ._()-]/gu,'').trim().slice(0,40)||'HP';
      clearTimeout(now.timer);
      offer=null;
      devices.set(id,{id,name,key});
      send({type:'paired',device:{id,name,key:key.toString('base64url')}});
      return end(200,seal(now.key,'paired',pack({id,key:key.toString('base64url'),pc})));
    }
    const device=devices.get(req.headers['x-device']);
    if(!device)return end(401);
    if(req.url==='/stream') {
      let d;
      try {d=JSON.parse(unseal(device.key,'stream',data));}catch {return end(401);}
      if(typeof d.fresh!=='string'||!/^[\w-]{16,64}$/.test(d.fresh))return end(400);
      drop(device.id);
      res.writeHead(200,{'Content-Type':'application/octet-stream','X-Accel-Buffering':'no'});
      req.socket.setNoDelay(true);
      const s=new Stream(res,device.key,d.fresh);
      streams.set(device.id,s);
      res.on('close',()=>{if(streams.get(device.id)===s)drop(device.id);});
      s.send({t:'hello',sid:s.sid,pc,version});
      s.send({t:'board',full:true,rows:[...rows.values()],gone:[],info});
      send({type:'link',id:device.id,on:true});
      return;
    }
    if(req.url==='/do') {
      let d;
      try {d=JSON.parse(unseal(device.key,'do',data));}catch {return end(401);}
      const s=streams.get(device.id);
      // Only the open stream knows its number, and every request counts once.
      if(!s||d.sid!==s.sid)return end(409);
      if(!Number.isSafeInteger(d.n)||s.used.has(d.n))return end(409);
      s.used.add(d.n);
      const id=++seq;
      const answer=await new Promise(resolve=>{
        const timer=setTimeout(()=>{waiting.delete(id);resolve({error:'PC belum menjawab. Cek hasilnya sebelum mencoba lagi.'});},ANSWER_MS);
        waiting.set(id,m=>{clearTimeout(timer);resolve(m);});
        send({type:'do',id,op:String(d.op),data:d.data??{}});
      });
      if(d.op==='view'&&!answer.error)watch(d.data?.key||'');
      const out=pack(answer.error?{error:answer.error}:{value:answer.value??null});
      return end(200,seal(device.key,'done:'+d.sid+':'+d.n,out));
    }
    return end(404);
  }
  const server=http.createServer({requestTimeout:20000,headersTimeout:10000},(req,res)=>{
    handle(req,res).catch(()=>{if(!res.headersSent)res.writeHead(400);res.end();});
  });
  server.maxConnections=48;
  const beat=setInterval(()=>each({t:'beat'}),BEAT_MS);
  beat.unref();
  return {server,receive,online:url=>{origin=url;send({type:'online'});},offline:reason=>{origin='';endOffer('');send({type:'offline',reason});}};
}

/** Keeps one ngrok tunnel open. The free domain stays the same, so a paired phone finds the PC again. */
function tunnel(port,host) {
  const own=path.join(process.env.LOCALAPPDATA||'','Microsoft','WindowsApps','ngrok.exe');
  let wait=3000;
  (function open() {
    const child=spawn(fs.existsSync(own)?own:'ngrok.exe',['http','http://127.0.0.1:'+port,'--inspect=false','--log=stdout','--log-format=json'],
      {windowsHide:true,stdio:['ignore','pipe','ignore']});
    let reason='',ended=false;
    const again=()=>{
      if(ended)return;
      ended=true;
      host.offline(reason);
      setTimeout(open,wait);
      wait=Math.min(wait*2,60000);
    };
    process.once('exit',()=>child.kill());
    child.on('error',e=>{reason=e.code==='ENOENT'?'ngrok belum terpasang di PC.':'ngrok gagal dijalankan.';again();});
    child.on('exit',again);
    createInterface({input:child.stdout}).on('line',line=>{
      let r;
      try {r=JSON.parse(line);}catch {return;}
      if(r.msg==='started tunnel'&&/^https:\/\/[a-zA-Z0-9.-]+$/.test(r.url)){wait=3000;host.online(r.url);}
      const code=/ERR_NGROK_\d+/.exec(r.err||'')?.[0];
      if(code)reason=({ERR_NGROK_4018:'Hubungkan ngrok ke akunmu dulu di PC.',ERR_NGROK_105:'Token ngrok di PC tidak berlaku.',ERR_NGROK_334:'Alamat ngrok ini sedang dipakai program lain.',
        ERR_NGROK_108:'Akun ngrok ini sudah dipakai di tempat lain.'})[code]||'ngrok gagal terhubung ('+code+').';
    });
  })();
}
function main() {
  const send=value=>process.stdout.write(JSON.stringify(value)+'\n');
  const lines=createInterface({input:process.stdin});
  let host;
  lines.on('close',()=>process.exit(0));
  lines.on('line',line=>{
    const m=JSON.parse(line);
    if(host)return host.receive(m);
    if(m.type!=='start')return process.exit(1);
    host=createHost(send,{pc:m.pc,version:m.version});
    host.receive({type:'devices',list:m.devices});
    host.server.listen(0,'127.0.0.1',()=>tunnel(host.server.address().port,host));
  });
}
if(require.main===module)main();
module.exports={createHost,seal,unseal,pairKey};

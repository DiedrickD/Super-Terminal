'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const {Terminal}=require('@xterm/xterm');
const activity=require('../app/activity.js');

function session(t) {
  const term=new Terminal({allowProposedApi:false});
  const tab={term};
  const events=[],replies=[];
  const handler=activity.watch(tab,s=>replies.push(s),()=>events.push(tab.activity));
  t.after(()=>{handler.dispose();term.dispose();});
  const write=chunk=>new Promise(resolve=>term.write(chunk,resolve));
  const report=data=>write('\x1b]7501;'+data+'\x1b\\');
  return {tab,events,replies,write,report};
}

test('Codex completes a turn in a live tab and can start another one',async t=>{
  const {tab,events,write,report}=session(t);
  await report('state=idle:app=codex');
  await write('\x1b]7501;state=wor');
  await write('king:app=codex\x07');
  await report('state=working:app=codex:progress=27');
  await report('state=done:id=worker/1');
  await write('Selesai. Waiting for the next prompt.');
  assert.equal(tab.activity,'running');
  await report('app=codex:state=blocked:kind=permission');
  await report('state=working');
  await report('state=done:app=codex');
  await report('state=idle');
  assert.equal(activity.summary([tab]).label,'Selesai');
  assert(!tab.exited);
  await report('state=working:app=codex');
  assert.deepEqual(events,['ready','running','waiting','running','done','running']);
});

test('a probe gets a fixed reply and unknown reports never finish a turn',async t=>{
  const {tab,events,replies,report}=session(t);
  await report('?');
  assert.equal(replies.length,1);
  assert.match(replies[0],/^\x1b\]7501;\?:states=/);
  await report('state=working');
  for(const data of ['state=unexpected','some_state=done','state=done:id=child','id=tool:state=clear','msg=hello'])await report(data);
  assert.equal(replies.length,1);
  assert.deepEqual(events,['running']);
  await report('state=idle');
  assert.equal(tab.activity,'ready');
  await report('state=error');
  assert.equal(activity.summary([tab]).label,'Gagal');
  await report('state=clear');
  assert.equal(activity.summary([tab]).label,'Terbuka');
});

test('summary prioritizes pending work across tabs, independently of process count',()=>{
  const tabs=[{activity:'done'},{activity:'ready'},{activity:'open'}];
  assert.equal(activity.summary(tabs).label,'Selesai');
  tabs.push({activity:'waiting'});
  assert.equal(activity.summary(tabs).label,'Menunggu');
  tabs.push({activity:'running'},{activity:'running'});
  assert.equal(activity.summary(tabs).label,'Berjalan · 2');
  assert.equal(activity.summary([]).label,'Berhenti');
});

test('exits are final, distinguishing success, failure and forced closure',async t=>{
  for(const [code,label] of [[0,'Selesai'],[1,'Gagal'],[null,'Dihentikan'],[0xc000013a,'Dihentikan'],[-1073741510,'Dihentikan']]) {
    const {tab,report}=session(t);
    await report('state=working');
    const message=activity.finish(tab,code);
    await report('state=idle');
    assert(tab.exited);
    assert.equal(activity.summary([tab]).label,label);
    if(code==null)assert(!message.includes('kode 0'));
  }
});

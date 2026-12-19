import test from 'node:test';
import {lossContact} from './loss-contact.mjs';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
import { RideObserver, ownershipLoss, followLoss, lossSample, crashNote } from './meter.mjs';
import { normal, unresolved } from './oracle.mjs';
import { riding, settlement } from './journeys.mjs';

const id={slot:73,generation:2};
const waiting={taxi:{state:'Waiting',agent:{id}},progress:{money:10000}};
const cmd={op:'step',dt:1/60,input:{},count:4};
const sleep=async()=>{};
function sample(world,frames,agent,off=false) {
  const taxi={state:off?'Off':'Riding',agent:agent?{id,firm:'Zipp',fare:45}:null,
    note:off?crashNote:'',destination:off?null:0,metres:off?0:25.42};
  return {taxi,progress:{money:10000,clock:133200+world/60},game:{driving:false,boarding:{play:null}},
    native_build:{commit:'fixture'},random_streams:{session:{seed:11,state:11,draws:0},place_entropy:'launch'},
    trams:{time:{world_steps:world,real_frames:frames,pending:null}},
    physics:{epoch:1,r2:{contacts:agent?[]:[{source:id,key:{Tram:{id:133,part:2}}}]}},
    traffic:{poses:agent?[{id}]:[]},motion:{poses:agent?[]:[{id,loose:true}]},
    batch:{completed:1,reason:'complete'}};
}
function fixture() {
  const observer=new RideObserver(), prior=sample(6027,5623,true), loss=sample(6050,5627,false);
  observer.observe(waiting);
  observer.observe(prior);
  const report=observer.loss(loss);
  return {prior,loss,report};
}

test('missing agent retains previous controlled identity and no presumed exit',()=>{
  const {prior,loss,report}=fixture();
  assert.equal(report.before.worldSteps,6027);
  assert.deepEqual(report.before.controlled.id,id);
  assert.equal(report.loss.worldSteps,6050);
  assert.deepEqual(report.loss.loose.id,id);
  assert.equal(report.loss.contacts[0].key.Tram.id,133);
  assert(!report.paidJourney && !report.freeExit);
  assert.equal(report.outcome,unresolved);
  assert.equal(report.cause,unresolved);
  assert.throws(()=>riding(loss,id,10000,0),/without a controlled cab/);
  assert.throws(()=>settlement(prior,loss,10000));
  assert.throws(()=>ownershipLoss(undefined,loss,10000),/missing prior/);
});

test('same-run held Off is provisional until the next complete frame',async()=>{
  const {report,loss}=fixture();
  const first=sample(6050,5627,false,true);
  first.batch={completed:0,reason:'preparing'};
  first.trams.time.pending={steps:1,completed:0};
  const terminal=sample(6051,5628,false,true);
  const replies=[first,terminal],retained=[];
  await followLoss(report,loss,cmd,async next=>{
    assert.deepEqual(next,{...cmd,count:1});
    assert.equal(report.outcome,unresolved);
    return replies.shift();
  },(n,s)=>retained.push(s),sleep);
  assert.deepEqual(retained,[first,terminal]);
  assert.deepEqual(report.following.map(s=>s.held),[true,false]);
  assert(report.freeExit && !report.paidJourney);
  assert.equal(report.outcome,normal);
  assert.equal(report.cause,unresolved);
});

test('held activation preserves the input and stops at three neutral completed observations',async()=>{
  const {report,loss}=fixture();
  loss.trams.time.pending={steps:1,completed:0};
  const pad={op:'pad_step',buttons:1,count:1};
  let n=0;
  await followLoss(report,loss,pad,async next=>{
    assert.deepEqual(next,n===0?pad:{...cmd,count:1});
    n++;
    return sample(6050+n,5627+n,false);
  },()=>{},sleep);
  assert.equal(n,3);
  assert.equal(report.outcome,unresolved);
  assert(!report.paidJourney);
});

test('unending hold, early reappearance or unrecognized exit cannot complete the journey',async()=>{
  const {report,loss}=fixture();
  const held=sample(6050,5627,false,true);
  held.batch={completed:0,reason:'ground'};
  await followLoss(report,loss,cmd,async()=>held,()=>{},sleep);
  assert.equal(report.following.length,60);
  assert.equal(report.outcome,unresolved);
  for(const change of [s=>s.progress.money-=45,s=>s.taxi.note='Arrived',
    s=>s.traffic.poses.push({id}),s=>s.game.driving=true,s=>s.taxi.agent={id}]) {
    const f=fixture(),end=sample(6051,5628,false,true);
    change(end);
    await followLoss(f.report,f.loss,cmd,async()=>end,()=>{},sleep);
    assert(!f.report.freeExit && !f.report.paidJourney);
    assert.equal(f.report.outcome,unresolved);
  }
});

test('mismatched build, entropy, actor, epoch and skipped completion fail closed',()=>{
  const {loss,prior,report}=fixture();
  for(const change of [s=>s.native_build.commit='other',s=>s.physics.epoch++,
    s=>s.random_streams.place_entropy='other',s=>s.random_streams.session.state++,
    s=>s.trams.time.real_frames+=1,s=>s.batch.completed=0]){
    const end=sample(6051,5628,false,true);change(end);
    assert.throws(()=>lossSample(report,end));
  }
  assert.equal(report.following.length,0);
  const watch=new RideObserver();
  watch.observe(waiting);
  watch.observe({...prior,taxi:{...prior.taxi,agent:{id:{...id,generation:3}}}});
  assert.throws(()=>watch.loss(loss),/waiting actor/);
});

test('R1214A original Letná retains the ride and loose actor without a later Off sample',
  {skip:!process.env.SOP_R1214A},()=>{
    const dir=join(process.env.SOP_R1214A,'originaltaxi-1797682458513');
    const read=n=>JSON.parse(readFileSync(join(dir,n+'.json'),'utf8'));
    const rows=n=>readFileSync(join(dir,n+'.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
    const comparison=read('comparison'),loss=read('last'),observer=new RideObserver();
    assert.equal(comparison.completed,false);
    assert.deepEqual(comparison.marks.map(m=>m.name),['startWorld','foot','called','kerb','approach']);
    assert.equal(comparison.firstDivergence.tick,6136);
    assert.match(comparison.firstDivergence.reason,/null .*id/);
    const kerb=read('replay-kerb'),seated=read('seated'),choice=read('choice');
    observer.observe(kerb);
    observer.observe(seated);
    observer.observe(choice);
    assert.deepEqual([kerb.taxi.state,seated.taxi.state,choice.taxi.destination],['Waiting','Riding',0]);
    assert.deepEqual(seated.taxi.agent.id,kerb.taxi.agent.id);
    // The t6117 projection lacks full RNG/scene evidence. Keep it separate
    // from the last retained riding snapshot, without filling missing fields.
    const observations=rows('cab-observations'),prior=observations.at(-2),lost=observations.at(-1);
    assert.deepEqual([prior.tick,prior.real,lost.tick,lost.real],[6117,5539,6136,5543]);
    assert.deepEqual(prior.agent.id,choice.taxi.agent.id);
    assert.equal(lost.agent,null);
    assert.deepEqual(lost.loose.id,prior.agent.id);
    assert.deepEqual([prior.money,lost.money],[10000,10000]);
    assert.deepEqual(rows('timeline').slice(-2).map(x=>[x.label,x.tick]),[['step',6136],['status',6136]]);
    const report=observer.loss(loss);
    assert.deepEqual(report.id,prior.agent.id);
    assert.equal(report.before.worldSteps,5446);
    assert.equal(report.before.money,null);
    assert.deepEqual(report.before.controlled.id,report.id);
    assert.deepEqual([report.loss.worldSteps,report.loss.realFrames,report.loss.money],[6136,5543,10000]);
    assert.equal(report.loss.controlled,null);
    assert.deepEqual(report.loss.loose.id,report.id);
    assert.deepEqual(report.following,[]);
    assert(!report.paidJourney&&!report.freeExit);
    assert.equal(report.outcome,unresolved);
    assert.equal(report.cause,unresolved);
    assert.throws(()=>riding(loss,report.id,report.wallet,0),/without a controlled cab/);
    assert.throws(()=>settlement(choice,loss,report.wallet));
  });

test('R1215A Letná observed removal precedes tram contact and a confirmed free exit',
  {skip:!process.env.SOP_R1215A},async()=>{
    const dir=join(process.env.SOP_R1215A,'letnaowner-1797684683387');
    const read=n=>JSON.parse(readFileSync(join(dir,n+'.json'),'utf8'));
    const prior=read('prior'),missing=read('missing'),next=[read('postbatch0'),read('postbatch1')];
    const cab=readFileSync(join(dir,'cab-observations.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
    assert.equal(read('comparison').completed,false);
    assert.match(read('result').error,/lost passenger taxi before destination/);
    // prior.json is t6070. The later t6117 projection witnesses ownership,
    // but does not replace that full snapshot or date the removal precisely.
    const controlled=cab.findLast(x=>x.agent);
    assert.deepEqual([controlled.tick,controlled.real,controlled.agent.id],[6117,5539,id]);
    assert.deepEqual(cab.slice(-3).map(x=>[x.tick,x.real,x.phase,x.money,x.contacts.length]),[
      [6136,5543,'Riding',10000,0],[6137,5544,'Riding',10000,1],[6138,5545,'Off',10000,0]]);
    const observer=new RideObserver();
    observer.observe(read('replay-kerb'));
    observer.observe(prior);
    const report=observer.loss(missing);
    assert.equal(report.before.worldSteps,6070);
    assert.deepEqual(report.loss.loose.id,id);
    assert.equal(report.loss.controlled,null);
    assert.deepEqual(report.loss.contacts,[]);
    assert.equal(report.outcome,unresolved);
    let i=0;
    await followLoss(report,missing,undefined,async command=>{
      assert.deepEqual(command,{op:'step',dt:1/60,input:{},count:1});
      assert.equal(report.outcome,unresolved);
      assert(!report.paidJourney&&!report.freeExit);
      return next[i++];
    },(index,s)=>{
      const status=read('postloss'+index);
      assert.deepEqual(s.trams.time,status.trams.time);
      assert.deepEqual(s.taxi,status.taxi);
      assert.equal(s.progress.money,status.progress.money);
      assert.equal(s.batch.completed,1);
    },sleep);
    assert.equal(i,2);
    const [contact,off]=report.following;
    assert.deepEqual([report.loss.worldSteps,contact.worldSteps,off.worldSteps],[6136,6137,6138]);
    assert.deepEqual(contact.contacts.map(c=>c.key),[{Tram:{epoch:1,id:133,part:2}}]);
    assert.equal(off.taxi.note,crashNote);
    assert(report.freeExit&&!report.paidJourney);
    assert.equal(report.outcome,normal);
    assert.equal(report.cause,unresolved);
    assert.throws(()=>settlement(prior,next[1],report.wallet),/crash/);
    const gap=observer.loss(missing);
    assert.throws(()=>lossSample(gap,next[1]),/noncontiguous/);
    assert.equal(gap.outcome,unresolved);
    const changed=observer.loss(missing);
    lossSample(changed,{...next[0],progress:{...next[0].progress,money:9955}});
    lossSample(changed,next[1]);
    assert.equal(changed.outcome,unresolved);
    assert(!changed.freeExit&&!changed.paidJourney);
  });

const solveRoot=process.env.SOP_R1218A;
test('R1218A same-generation solve proves detachment before the later tram contact',
  {skip:!solveRoot},()=>{
    const dir=join(solveRoot,'letnasolve-1797688520892');
    const r=lossContact(dir);
    assert.equal(r.issue,undefined);
    assert.deepEqual(r.detachment,{id,previousSequence:6133,sequence:6134,worldStep:6133,
      tram:{epoch:1,id:133,part:2},speed:1.3036545988689727,detached:true});
    assert.equal(r.later.sequence,6137);
    assert.deepEqual(r.later.tram,r.detachment.tram);
    assert.equal(r.later.detached,false);
    assert(r.report.freeExit&&!r.report.paidJourney&&!r.qualification);
    assert.equal(r.report.outcome,normal);
    assert.equal(r.cause,unresolved);
    for(const change of [
      lines=>lines.filter(x=>!x.includes('"contact_sequence":6134')),
      lines=>lines.filter(x=>!x.includes('detached: Some(CityActorId { slot: 73,')),
      ...['cab ownership','cab solve','cab tram'].map(message=>lines=>lines.map(x=>
        x.includes('"contact_sequence":6134')&&x.includes(message)?x.replace('generation: 2','generation: 3'):x)),
      lines=>lines.map(x=>x.replace('detached: Some(CityActorId { slot: 73, generation: 2 }',
        'detached: Some(CityActorId { slot: 73, generation: 3 }')),
      lines=>lines.map(x=>x.includes('cab tram')?x.replace('"contact_sequence":6134','"contact_sequence":6137'):x)
    ]){
      const bad=lossContact(dir,(file,enc)=>{
        const value=readFileSync(file,enc);
        return file.endsWith('native.log')?change(value.split('\n')).join('\n'):value;
      });
      assert(bad.issue&&bad.detachment===null,String(change));
      assert(bad.report.freeExit&&!bad.report.paidJourney&&bad.cause===unresolved);
    }
  });

test('R1215A later contact alone leaves initial detachment unresolved',
  {skip:!process.env.SOP_R1215A},()=>{
    const r=lossContact(join(process.env.SOP_R1215A,'letnaowner-1797684683387'));
    assert.equal(r.issue,'missing cab solve window');
    assert.equal(r.detachment,null);
    assert.equal(r.report.following[0].contacts[0].key.Tram.id,133);
    assert(r.report.freeExit&&!r.report.paidJourney&&r.cause===unresolved);
  });

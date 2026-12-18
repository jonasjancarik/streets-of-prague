import test from 'node:test';
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { auditPair, matchLock, protocolFor, verifyTape } from './preflight.mjs';

const config={pilot:'foot',start:'7',destination:'Test'};
const route={start:'7',name:'Test',point:[1,2]};
const inputs={machine:['CPU','GPU','driver'],profile:[],
  instrumentation:{monitor:'a'.repeat(64),frameTrace:true,diagnostics:'basic',captures:[]},
  deadlines:{session:720000,step:60000,start:100000},criteria:'test picked arrival',
  timing:'pre-launch through endpoint',initialActors:{traffic:[],trams:[],crowd:{},walker:{},taxi:{}}};
const protocol=protocolFor(config,route,inputs,'b'.repeat(64));
test('protocol requires measured fields and correct destination',()=>{
  for(const key of Object.keys(inputs)) {
    const invalid=structuredClone(inputs);
    delete invalid[key];
    assert.throws(()=>protocolFor(config,route,invalid,'b'.repeat(64)));
  }
  for(const wrong of [{...route,name:'elsewhere'},{...route,point:[1,NaN]},{...route,start:'9'}])
    assert.throws(()=>protocolFor(config,wrong,inputs,'b'.repeat(64)));
  assert.throws(()=>protocolFor(config,route,inputs,'bad'));
  assert.throws(()=>protocolFor({...config,pilot:'tram'},{start:'7',line:9,
    stops:['a','b','c','d','a']},inputs,'b'.repeat(64)));
});

test('same runner label cannot rescue a scene, initial, build or protocol mismatch',()=>{
  const identity={scene:'a',binary:'b',initial:{clock:1}};
  const lock={identity,runners:{original:{protocol}}};
  const ev={protocol,provenance:{identity,runner:'original'}};
  matchLock(lock,'original',ev);
  assert.throws(()=>matchLock(lock,'pilot',ev),/runner/);
  for(const k of Object.keys(identity)) {
    const altered=structuredClone(ev);
    altered.provenance.identity[k]=null;
    assert.throws(()=>matchLock(lock,'original',altered),/different/);
  }
  for(const k of Object.keys(protocol)) {
    const altered=structuredClone(ev);
    delete altered.protocol[k];
    assert.throws(()=>matchLock(lock,'original',altered),/different protocol/);
  }
});

const fixture=()=>({
  initial:{pause_menu:{scene_epoch:1},trams:{time:{world_steps:0,real_frames:0,pending:null}},
    random_streams:{session:{seed:11,draws:0,state:11}}},
  commands:[{cmd:{op:'step',dt:1/60,count:2},at:10,epoch:1,tick:0,frames:0,completed:0},
    {cmd:{op:'step',dt:1/60,count:2},at:12,epoch:1,tick:7,frames:2,completed:2}],
  rows:[[{steer:0},1,184877],[{steer:0},2,184877*16807%2147483647]],
  measurement:{completedFrames:2,readyMs:9,doneMs:13},outer:{elapsed:14}});
const check=f=>verifyTape(f.commands,f.rows,f.measurement,f.outer,f.initial);
test('external counts include retries once and never use accelerated world steps',()=>{
  assert.equal(check(fixture()).completedFrames,2);
  for(const bad of [
    f=>f.commands[0].completed++,f=>f.commands[1].frames--,f=>f.commands[1].epoch++,
    f=>f.commands[1].cmd.count--,f=>f.commands[1].at=8,f=>f.commands[1].at=14,
    f=>f.measurement.doneMs=15,f=>f.rows.pop(),f=>f.rows[0][2]++,
    f=>f.rows.reverse(),f=>f.initial.trams.time.pending={},f=>f.measurement.completedFrames=7,
  ]) {
    const f=fixture();bad(f);assert.throws(()=>check(f),String(bad));
  }
});

const root=process.env.SOP_R1180A;
test('historical foot controls, inputs, gates and monitor timings agree but scenes differ',
  {skip:!root},()=>{
    const file=join(root,'measurement-1797624938095','plan.json');
    for(const [pair,expected] of [['foot2',[2964,2964]],['foot3',[2964,3024]],['foot4',[2965,3023]]]) {
      const report=auditPair(file,pair);
      assert.deepEqual(report.reasons,['different scene']);
      assert.deepEqual(report.attempts.map(a=>a.frames),expected);
      assert(report.attempts.every(a=>a.verified));
      assert.equal(report.preflightVerified,false);
      assert.equal(report.qualification,false);
    }
    assert.throws(()=>auditPair(file,'foot1'));
  });

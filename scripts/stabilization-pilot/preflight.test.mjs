import test from 'node:test';
import assert from 'node:assert/strict';
import { join } from 'node:path';
import fs from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { auditPair, journeyStages, matchLock, protocolFor, verifyTape } from './preflight.mjs';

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
test('historical foot frames and scenes remain visible without prior-step proof',
  {skip:!root},()=>{
    const file=join(root,'measurement-1797624938095','plan.json');
    for(const [pair,expected] of [['foot2',[2964,2964]],['foot3',[2964,3024]],['foot4',[2965,3023]]]) {
      const report=auditPair(file,pair);
      assert.deepEqual(report.reasons,['different scene',...report.attempts.map(a=>a.runner+' gates: missing previous live foot step')]);
      assert.deepEqual(report.attempts.map(a=>a.frames),expected);
      assert.notEqual(report.attempts[0].scene,report.attempts[1].scene);
      for(const a of report.attempts){
        assert(a.reportedComplete&&!a.verified&&a.times.journey>0&&a.times.wall>a.times.journey);
        assert.deepEqual(a.arrival,{event:'picked',count:1,verified:false});
        assert.deepEqual(a.problems,['gates: missing previous live foot step','full journey not verified']);
      }
      assert.equal(report.preflightVerified,false);
      assert.equal(report.qualification,false);
    }
    assert.throws(()=>auditPair(file,'foot1'));
  });

// Separate synthetic monitor receipts for both roles. The lock and the
// benchmark still own launch equivalence and timing eligibility respectively.
function footFixture() {
  const pause_menu={scene_epoch:1},pin={name:route.name,point:route.point};
  const rows=Array.from({length:3},()=>[{throttle:1},0,11]);
  const commands=rows.map((_,i)=>({cmd:{op:'step',dt:1/60,count:1},completed:1,
    frames:i+1,tick:i+1,epoch:1,at:10+i}));
  function step(t,x){
    return {pause_menu,physics:{scene:{epoch:1,steps:t}},navigation:{revision:7},
      trams:{time:{world_steps:t,real_frames:t,pending:null}},progress:{clock:133200+t/60},
      random_streams:{session:{seed:11,state:11,draws:0}},
      batch:{requested:1,completed:1,dt:1/60,reason:'complete',controls_draws_state:[structuredClone(rows[t-1])]},
      game:{driving:false,paused:false,walker:{x,y:2,flight:null},boarding:{play:null}},
      satnav:{plans:2,revision:7,walking:true,driving:false,hold:null}};
  }
  const previous=step(2,4.1),arrival=step(3,4);
  Object.assign(previous.satnav,{arrivals:0,goal:pin,target:{...pin,job:false},station:90,length:100,
    shown:true,walking_search:false,nearest_path:false,reached:true,pin_distance:3.1});
  Object.assign(arrival.satnav,{arrivals:1,last_arrival:'picked',goal:null,target:null,arrival_notice:null});
  arrival.batch.post_tick_foot_probes={from:[4.1,2],to:[4,2]};
  return {commands,rows,files:{
    'bench-selected':{navigation_map:{selected:pin},satnav:{plans:1,arrivals:0},pause_menu,trams:{time:{world_steps:0}}},
    'bench-walking':{game:{driving:false,walker:{x:100,y:2}},pause_menu,trams:{time:{world_steps:0}},
      satnav:{plans:2,goal:pin,walking:true,shown:true,arrivals:0}},
    'bench-previous':previous,'bench-arrival':arrival}};
}
function collectFoot(role,{commands,rows,files}){
  const {measurement,outer,initial}=fixture();
  verifyTape(commands,rows,{...measurement,completedFrames:3},outer,initial);
  return journeyStages((key,optional)=>{
    if(optional)assert.equal(key,'bench-previous');
    return files[key];
  },role,'foot',route,rows,commands,1);
}
test('both adapters retain matching adjacent live steps with aligned commands and controls',()=>{
  const left=footFixture(),right=footFixture();
  const original=collectFoot('original',left),pilot=collectFoot('pilot',right);
  assert.deepEqual(original,pilot);
  assert.equal(original.previous,left.files['bench-previous']);
  assert.equal(pilot.previous,right.files['bench-previous']);
  assert.notEqual(original.previous,pilot.previous);
});
test('neither role can substitute a nearest route, a missing step or a different command',()=>{
  for(const role of ['original','pilot'])for(const change of [
    f=>delete f.files['bench-previous'],f=>f.files['bench-previous']=null,
    f=>f.files['bench-previous'].trams.time.world_steps--,
    f=>f.files['bench-previous'].satnav.nearest_path=true,
    f=>delete f.files['bench-previous'].satnav.nearest_path,
    f=>f.files['bench-previous'].satnav.station=88,
    f=>f.files['bench-arrival'].satnav.last_arrival='nearest_footpath',
    f=>f.rows[1][0].throttle=.5,
    f=>f.commands[1].tick--,
    f=>f.commands.splice(2,0,{cmd:{op:'step',dt:1/60,count:1},at:11,epoch:1,tick:2,frames:2,completed:0})
  ]){
    const f=footFixture();change(f);
    assert.throws(()=>collectFoot(role,f),undefined,role+' '+String(change));
  }
});
test('historical taxi fare notices remain observable without continuous payment evidence',{skip:!root},()=>{
  const report=auditPair(join(root,'measurement-1797624938095','plan.json'),'platner2');
  assert.equal(report.qualification,false);
  for(const a of report.attempts){
    assert(a.reportedComplete&&!a.verified&&a.frames>0);
    assert.deepEqual(a.settlement,{note:'Zipp   50 Kč   Arrived',before:10000,after:9950,walk:9950,verified:false});
    assert(a.problems.includes('gates: missing continuous taxi wallet history'));
  }
});

test('monitor actor changes and held inputs exclude historical measurements in both roles',
  {skip:!root},t=>{
    const base=join(root,'measurement-1797624938095'),file=join(base,'plan.json');
    const read=fs.readFileSync,json=p=>JSON.parse(read(p));
    const specs=json(file).attempts.filter(x=>x.pair==='foot2');
    const changes=new Map();
    const reader=t.mock.method(fs,'readFileSync',(p,...args)=>changes.get(p)??read(p,...args));
    try {
      syncBuiltinESMExports();
      for(const spec of specs){
        const dir=join(base,spec.dir),monitor=join(dir,'bench-ready.json');
        const live=join(dir,spec.runner==='pilot'?'trial/0-initial.json':'live.json');
        const runner=json(live);
        assert.equal(runner.game.view,'eye');
        assert.equal(json(monitor).game.view,'third');
        for(const [path,change,reason] of [
          [monitor,s=>s.traffic.poses[0].id.generation++,/monitor traffic/],
          [monitor,s=>s.trams.runtime.actors.pop(),/monitor trams/],
          [monitor,s=>s.crowd.state.poses.pop(),/monitor crowd/],
          [monitor,s=>s.taxi.state='Coming',/monitor taxi/],
          [monitor,s=>s.game.walker.h++,/monitor walker/],
          [monitor,s=>s.pointer_ui.pressed=true,/held/],
          [monitor,s=>s.physics.scene.static_colliders++,/monitor static colliders/],
          [live,s=>delete s.physics.scene.static_colliders,/missing static collider count/],
          [monitor,s=>s.physics.scene.steps++,/settled frame zero/],
          [live,s=>s.pointer_ui.focused=false,/unfocused/],
          [live,s=>s.physics.held_source_prefix=true,/held/],
          [live,s=>s.physics.scene.steps++,/settled frame zero/]
        ]){
          const changed=json(path);
          change(changed);
          assert.equal(changed.progress.clock,runner.progress.clock);
          assert.deepEqual(changed.random_streams.session,runner.random_streams.session);
          changes.set(path,JSON.stringify(changed));
          assert.throws(()=>auditPair(file,'foot2'),reason);
          changes.clear();
          reader.mock.resetCalls();
        }
      }
    } finally {
      reader.mock.restore();syncBuiltinESMExports();
    }
  });

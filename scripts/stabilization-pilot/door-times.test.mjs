import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { digest } from './oracle.mjs';
import { replayCosts } from './benchmark.mjs';
import { doorTime } from './door-times.mjs';

const fourth='before-fourth-doors',fifth='before-fifth-doors';
const entry=name=>({name,tick:24,worldTick:24,worldSteps:24,realFrames:24,samples:24,
  commands:33,batches:28,draws:82,clock:134500.5,inputs:digest([1]),effective:digest([2]),
  groups:{tick:digest(24),time:digest({}),random:digest(82),epoch:digest(1)}});

test('only pre-door marks produce observations and the entire immutable mark binds batches',()=>{
  assert.equal(doorTime({name:'initial'}),null);
  for(const name of [fourth,fifth]){
    const mark=Object.freeze(entry(name)),before=digest(mark);
    const row=doorTime(mark,935.125,123456,7);
    assert.deepEqual(JSON.parse(JSON.stringify(row)),{name,tick:24,realFrames:24,commands:33,
      batches:28,wall_ms:935.125,ownerStarted:123456,run:7,markSha256:before});
    assert.notEqual(doorTime({...mark,batches:29},935.125,123456,7).markSha256,before);
    assert.equal(digest(mark),before);
  }
});

test('reject invalid time, launch, run and incomplete mark evidence',()=>{
  const m=entry(fifth);
  for(const v of [undefined,null,NaN,Infinity,-1,'1']){
    assert.throws(()=>doorTime(m,v,10,1));
  }
  for(const v of [0,null,undefined,NaN,1.5,'1',Number.MAX_SAFE_INTEGER+1]){
    assert.throws(()=>doorTime(m,900,v,1));
    assert.throws(()=>doorTime(m,900,10,v));
  }
  for(const patch of [{batches:undefined},{batches:34},{batches:0},{commands:null},{worldTick:25},
    {worldSteps:21},{samples:23},{draws:undefined},{clock:NaN},{inputs:null},{effective:'bad'},{groups:{}}])
    assert.throws(()=>doorTime({...m,...patch},900,10,1));
});

const root=process.env.SOP_R1192A;
test('R1192A fourth mark round-trips with a synthetic elapsed sample only',{skip:!root},()=>{
  const dir=join(root,'tramgatecontrol-1797636973898');
  const json=path=>JSON.parse(readFileSync(join(dir,path+'.json'),'utf8'));
  const tape=name=>readFileSync(join(dir,'trial',name+'.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
  const r=json('trial/result'),marks=tape('boundaries'),i=marks.findIndex(x=>x.name===fourth);
  const m=marks[i],state=json('trial/'+i+'-'+fourth),ownerStarted=json('owner').started;
  assert.deepEqual(m,r.marks[i]);
  assert.equal(Object.hasOwn(json('trial/manifest'),'ownerStarted'),false);
  assert.equal(state.taxi_mission.runtime.id,'tram');
  assert.equal(state.taxi_mission.runtime.run,r.receipt.shift.run);
  assert.equal(m.wall_ms,undefined);
  // Mock session elapsed and proof solely to exercise the consumer. This
  // historical control has neither a measured split nor a fifth mark.
  const row=doorTime(m,936800.125,ownerStarted,state.taxi_mission.runtime.run);
  assert.deepEqual([row.tick,row.commands,row.batches],[20437,20651,20633]);
  const data={rows:JSON.parse(JSON.stringify([row])),ownerStarted,events:tape('events'),commands:tape('commands'),
    proof:{method:'known-start input replay',prefixVerified:true,continuationVerified:true,
      doorMarks:{[fourth]:digest(r.marks[i])}}};
  const replay={...r,config:{...r.config,replay:true,through:fourth}};
  const costs=()=>replayCosts(replay,r.metrics.wall_ms,{doors:()=>data});
  assert.equal(costs().doors[fourth]?.prefixMs,row.wall_ms-r.metrics.setup_ms);
  assert.equal(costs().doors[fifth],null);
  data.rows[0]=doorTime({...m,batches:m.batches-1},row.wall_ms,ownerStarted,row.run);
  assert.equal(costs().doors[fourth],null);
});

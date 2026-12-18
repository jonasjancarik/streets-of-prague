import test from 'node:test';
import assert from 'node:assert/strict';
import { benchmark, spread, checkJourney } from './benchmark.mjs';

const H='b'.repeat(64),T='c'.repeat(64);
function run(runner,pair,journey=50,change={}) {
  const base={binary:H,scene:H,initial:{seed:11,clock:133200,actors:T},protocol:{route:'A',timingSha256:T}};
  return {runner,scenario:'taxi',pair,retry:0,dir:runner+'-'+pair,mode:'uninterrupted',conditions:base,
    signature:H,problems:[],completed:true,reportedComplete:true,failed:false,wallMs:journey+20,
    times:{setup:10,journey,wall:journey+20},...change};
}
const fail={completed:false,reportedComplete:false,failed:true,wallMs:3,problems:['early abort'],
  first:{stage:'pickup',tick:363},cause:'test defect',times:null};
const group=rows=>benchmark(rows).scenarios.taxi;

test('three matched repetitions use paired differences and count repeat signatures',()=>{
  const rows=[];
  for(const [id,a,b] of [['1',50,80],['2',100,70],['3',80,65]])
    rows.push(run('original',id,a),run('pilot',id,b,id==='3'?{signature:T}:{}));
  const result=group(rows);
  assert.equal(result.comparablePairs,3);
  assert.deepEqual(result.pilot.reproducibility,{repeated:1,eligible:2});
  assert.deepEqual(result.original.reproducibility,{repeated:2,eligible:2});
  assert.deepEqual(result.cohorts[0].journey.originalMs,{n:3,min:50,median:80,max:100});
  assert.equal(result.cohorts[0].journey.pilotMinusOriginalMs.median,-15);
  assert(!result.cohorts[0].belowThree);
  assert.equal(spread([1,4]).median,2.5);
  assert.equal(spread([]),null);
});

test('early aborts and missing proof cannot become faster trials',()=>{
  const rows=[run('pilot','1',0,fail),run('original','1'),
    run('pilot','2',2,{completed:false,problems:['no reload']}),run('original','2')];
  const result=group(rows);
  assert.deepEqual(result.cohorts,[]);
  assert.equal(result.pilot.failures,1);
  assert.equal(result.pilot.unverified,1);
  assert.equal(result.pilot.failuresWithFirstTick,1);
  assert.deepEqual(result.pilot.failureWallMs,[3]);
  assert.equal(result.comparablePairs,0);
  assert.equal(benchmark(rows).scenarios.foot.pilot.totalWallMs,null);
});

test('same runner labels do not rescue different worlds, routes or missing instrumentation',()=>{
  for(const change of [{scene:T},{binary:T},{initial:{seed:11,clock:133201}},{protocol:{route:'B'}}]){
    const x=run('pilot','x');
    Object.assign(x.conditions,change);
    const r=group([x,run('original','x')]);
    assert.equal(r.comparablePairs,0);
    assert(r.pairs[0].reasons.includes('different '+Object.keys(change)[0]));
  }
  assert.equal(group([run('pilot','x',1,{problems:['missing instrumentation']}),
    run('original','x')]).comparablePairs,0);
  assert.equal(group([run('original','x')]).comparablePairs,0);
});

test('serial failed retry cost remains in wall totals and paired end-to-end times',()=>{
  const first=run('pilot','1',0,fail);
  const retry=run('pilot','1',49,{retry:1,dir:'retry'});
  const o=run('original','1');
  const r=group([first,retry,o]);
  assert.equal(r.pilot.attempts,2);
  assert.equal(r.pilot.retries,1);
  assert.equal(r.pilot.totalWallMs,72);
  assert.equal(r.pilot.retryWallMs,69);
  assert.equal(r.cohorts[0].includingRetries.pilotMinusOriginalMs.median,2);
  assert.equal(r.cohorts[0].journey.pilotMinusOriginalMs.median,-1);
  assert.equal(group([retry,o]).comparablePairs,0);
  assert.equal(group([{...first,wallMs:null},retry,o]).pilot.totalWallMs,null);
  assert.throws(()=>group([first,first]),/duplicate/);
  assert.throws(()=>group([first,{...first,dir:'other'}]),/duplicate/);
});

test('diagnostic prefix replay never enters uninterrupted completion samples',()=>{
  const result=group([run('pilot','R',1,{mode:'replay',replayValidated:true}),run('original','R')]);
  assert.equal(result.comparablePairs,0);
  assert.equal(result.replay.publicBoundariesVerified,1);
  assert.equal(result.pilot.attempts,0);
});

test('unmatched stage observations remain visible, different cohorts are separate',()=>{
  const stage={tick:233,name:'called',elapsedMs:32,stateSha256:H,controlsSha256:T};
  const rows=[run('pilot','x',0,{...fail,stages:[stage]}),
    run('original','x',0,{...fail,stages:[{...stage,stateSha256:T}]})];
  assert.equal(group(rows).pairs[0].stageObservations[0].sameObservedState,false);
  const other=[run('original','2'),run('pilot','2')];
  for(const r of other)r.conditions.binary=T;
  assert.equal(group([run('original','1'),run('pilot','1'),...other]).cohorts.length,2);
});

test('taxi requires destination arrival, exact debit and a 120-frame post-exit check',()=>{
  const agent={firm:'Zipp',id:{slot:73,generation:2},x:0,y:0,stop_edge:'edge',stop_station:45,
    fare:45,final:true,left:1};
  const game={walker:{x:1,y:0},driving:false,boarding:{play:null}};
  const sample=(state,money=10000)=>({game,progress:{money},taxi:{state,agent,wait:70,
    destination:null,metres:0,scale:1}});
  const t=sample('Riding');
  Object.assign(t.taxi,{destination:0,metres:1});
  const exit=sample('Off',9955);
  Object.assign(exit.taxi,{agent:null,note:'Zipp   45 Kč   Arrived'});
  exit.trams={time:{real_frames:5600}};
  const p={called:sample('Coming'),kerb:sample('Waiting'),approach:sample('Waiting'),
    seated:sample('Riding'),choice:t,terminal:t,exit,walk:{...exit,trams:{time:{real_frames:5720}}}};
  const route={pickupEdge:'edge',pickupStation:45,destination:0};
  assert.equal(checkJourney('taxi',p,route).paid,45);
  for(const alter of [s=>s.exit.taxi.note='Taxi cancelled',s=>s.walk.progress.money-=45,
    s=>s.terminal.taxi.agent=null,s=>s.walk.trams.time.real_frames--]){
    const q=structuredClone(p);alter(q);
    assert.throws(()=>checkJourney('taxi',q,route));
  }
});

test('manual T15 requires five unique close waves, correct payout and reload',()=>{
  const route={stops:['A','B','C','D','E']};
  function status(i){
    const money=10000+(i===5?450:0);
    return {game:{driving:false},progress:{money,clock:100+i},save:{completed:1},
      taxi:{state:'Off'},pause_menu:{scene_epoch:1},
      trams:{runtime:{vehicle:71,actors:[{id:71,kind:'t15'}],driving:true,
        passengers:{at:route.stops[i-1],on:2,off:3,doors:false}}},
      taxi_mission:{ready:true,progress:{taxis:0,couriers:0,pubs:0},runtime:{state:'on',
        id:'tram',run:1,pay:i*90,tram_vehicle:71,tram_shift:i===5?null:{served:i},
        progress:{earned:i===5?450:0,done:0,failed:0,tram_done:i===5?1:0}}}};
  }
  const p={driver:status(0),active:status(0),stops:[1,2,3,4,5].map(status),saved:status(5),reloaded:status(5)};
  p.saved.save={completed:2,last_slot:'hand:2',busy:false};
  p.reloaded.trams.runtime.driving=false;
  p.reloaded.pause_menu.scene_epoch++;
  assert.equal(checkJourney('tram',p,route).paid,450);
  for(const alter of [s=>s.stops.pop(),s=>s.stops[4].trams.runtime.passengers.at='A',
    s=>s.reloaded.progress.money--,s=>s.reloaded.pause_menu.scene_epoch--]){
    const q=structuredClone(p);alter(q);
    assert.throws(()=>checkJourney('tram',q,route));
  }
});

test('pedestrian navigation needs the selected pin and genuine picked arrival',()=>{
  const route={name:'Národní',point:[1,2]};
  const p={selected:{navigation_map:{selected:route},satnav:{plans:1}},
    walking:{game:{walker:{x:100,y:2}},satnav:{plans:2,goal:route,walking:true,shown:true,arrivals:0}},
    arrival:{game:{driving:false,walker:{x:1,y:2},boarding:{play:null}},
      satnav:{arrivals:1,last_arrival:'picked',goal:null}}};
  assert.deepEqual(checkJourney('foot',p,route).goal,route.point);
  p.arrival.satnav.last_arrival='nearest_footpath';
  assert.throws(()=>checkJourney('foot',p,route));
});

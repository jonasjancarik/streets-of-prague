import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { journeyStages } from './preflight.mjs';
import { benchmark, spread, checkJourney, readAttempt } from './benchmark.mjs';

const H='b'.repeat(64),T='c'.repeat(64);
function run(runner,pair,journey=50,change={}) {
  const base={binary:H,scene:H,initial:{seed:11,clock:133200,actors:T},protocol:{route:'A',timingSha256:T}};
  return {runner,scenario:'taxi',pair,retry:0,dir:runner+'-'+pair,mode:'uninterrupted',conditions:base,
    observedResult:{payment:{history:H,frame:10,through:130}},observedFrames:130,reportedSettlement:{verified:true},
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

function taxiFixture(){
  const route={pickupEdge:'edge',pickupStation:45,destination:0};
  const agent={firm:'Zipp',id:{slot:73,generation:2},x:0,y:0,stop_edge:'edge',stop_station:45,
    fare:45,final:true,left:1};
  const history=[],tape=[],commands=[];
  for(let frame=1;frame<=130;frame++){
    const phase=frame===1?'Menu':frame<4?'Coming':frame<6?'Waiting':frame<10?'Riding':'Off';
    const tick=frame+(frame>=8?3:0);
    history.push({frame,tick,epoch:1,rng:{seed:11,state:11,draws:0},phase,id:frame>1&&frame<10?agent.id:null,
      metres:frame>=6&&frame<10?frame-6:0,destination:frame>=7&&frame<10?0:null,
      money:frame<10?10000:9955,changes:frame===10?[{kind:'taxi',delta:-45}]:[]});
    tape.push([{throttle:0},0,11]);
    commands.push({epoch:1,tick,frames:frame,completed:1,cmd:{op:'step',count:1,dt:1/60,input:{}}});
  }
  function at(frame){
    const row=history[frame-1];
    return {pause_menu:{scene_epoch:1},trams:{time:{world_steps:row.tick,real_frames:frame,pending:null}},
      random_streams:{session:{...row.rng}},progress:{money:row.money,clock:133200+row.tick/60},
      batch:{requested:1,completed:1,reason:'complete',dt:1/60,controls_draws_state:[structuredClone(tape[frame-1])]},
      game:{walker:{x:1,y:0},driving:false,boarding:{play:null}},
      taxi:{state:row.phase,agent:row.id?structuredClone(agent):null,wait:70,destination:row.destination,
        metres:row.metres,scale:1,note:row.phase==='Off'?'Zipp   45 Kč   Arrived':''}};
  }
  return {route,tape,commands,p:{called:at(2),kerb:at(4),approach:at(5),seated:at(6),choice:at(7),
    terminal:at(9),exit:at(10),walk:at(130),history}};
}
const taxiProof=({p,route,tape,commands})=>checkJourney('taxi',p,route,tape,commands);
test('taxi needs adjacent automatic exit, one exact debit and 120 stable frames',()=>{
  const f=taxiFixture(),proof=taxiProof(f);
  assert.equal(proof.paid,45);
  assert.deepEqual([proof.payment.frame,proof.payment.tick,proof.payment.through],[10,13,130]);
  for(const role of ['original','pilot']){
    const get=name=>name==='bench-wallet'?f.p.history:f.p[name.slice(6)];
    assert.equal(journeyStages(get,role,'taxi',f.route,f.tape,f.commands,1).exit,f.p.exit);
    assert.throws(()=>journeyStages(n=>n==='bench-wallet'?undefined:get(n),role,'taxi',
      f.route,f.tape,f.commands,1),/missing continuous/);
  }
  for(const alter of [
    s=>s.exit.taxi.note='Taxi cancelled',s=>s.walk.progress.money-=45,
    s=>s.terminal.taxi.agent=null,s=>s.walk.trams.time.real_frames--,
    s=>s.terminal.trams.time.world_steps--,s=>s.exit.trams.time.real_frames++,
    s=>s.exit.taxi.note='Zipp   45 Kč',s=>s.exit.batch.completed=0,
    s=>s.choice.progress.money--,s=>s.approach.progress.money--,
    s=>delete s.history,s=>s.history.splice(7,1),s=>s.history[7].id={slot:73,generation:3},
    s=>s.history[7].phase='Off',s=>s.history[7].destination=null,s=>s.history[7].metres=0,
    s=>s.history[7].rng.draws++,s=>s.history[75].money++,s=>delete s.history[75].changes,
    s=>s.history[9].changes[0].kind='fine',s=>s.history[9].changes[0].delta=-40,
    s=>s.history[9].changes.push({kind:'refund',delta:45},{kind:'taxi',delta:-45}),
    s=>{s.history[10].money=10000;s.history[10].changes=[{kind:'refund',delta:45}];
      s.history[11].changes=[{kind:'taxi',delta:-45}];}
  ]){
    const q=taxiFixture();alter(q.p);assert.throws(()=>taxiProof(q),undefined,String(alter));
  }
  for(const change of [q=>q.commands.splice(9,0,{frames:9,cmd:{op:'interact'}}),
    q=>q.commands[9].cmd.input={jump:true},q=>q.tape.pop(),q=>q.tape[9][0].throttle=1]){
    const q=taxiFixture();change(q);assert.throws(()=>taxiProof(q));
  }
});

test('L2 uninterrupted taxi controls never earn paired performance credit',()=>{
  const rows=['pilot','original'].map(role=>run(role,'L2',10,{level:'L2'}));
  const result=group(rows);
  assert.equal(result.comparablePairs,0);
  assert.deepEqual(result.cohorts,[]);
  assert(result.pairs[0].reasons.includes('L2 taxi diagnostic'));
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

const route={name:'Národní',point:[1,2],start:'Test'};
function foot(metres=3) {
  const pin={name:route.name,point:route.point},pause_menu={scene_epoch:1};
  const selected={navigation_map:{selected:pin},satnav:{plans:1,arrivals:0},pause_menu,trams:{time:{world_steps:0}}};
  const walking={game:{driving:false,walker:{x:100,y:2}},pause_menu,trams:{time:{world_steps:0}},
    satnav:{plans:2,goal:pin,walking:true,shown:true,arrivals:0}};
  function step(t,x) {
    return {pause_menu,physics:{scene:{epoch:1,steps:t}},navigation:{revision:7},
      trams:{time:{world_steps:t,real_frames:t,pending:null}},progress:{clock:133200+t/60},
      random_streams:{session:{seed:11,state:11,draws:0}},
      batch:{requested:1,completed:1,dt:1/60,reason:'complete',controls_draws_state:[[{throttle:1},0,11]]},
      game:{driving:false,paused:false,walker:{x,y:2,flight:null},boarding:{play:null}},
      satnav:{plans:2,revision:7,walking:true,driving:false,hold:null}};
  }
  const previous=step(2,1+metres+.1),arrival=step(3,1+metres);
  Object.assign(previous.satnav,{arrivals:0,goal:pin,target:{...pin,job:false},station:90,length:100,
    shown:true,walking_search:false,nearest_path:false,reached:true,pin_distance:metres+.1});
  Object.assign(arrival.satnav,{arrivals:1,last_arrival:'picked',goal:null,target:null,arrival_notice:null});
  arrival.batch.post_tick_foot_probes={from:[previous.game.walker.x,2],to:[arrival.game.walker.x,2]};
  return {selected,walking,previous,arrival};
}
test('picked arrival needs the selected pin, live previous line and consecutive settled event',()=>{
  const p=foot(),proof=checkJourney('foot',p,route);
  assert.deepEqual(proof.goal,route.point);
  assert.equal(proof.decision.metres,3);
  assert.equal(proof.decision.station,90);
  for(const change of [
    q=>delete q.previous,q=>q.previous.satnav.goal={name:'other',point:[1,2]},
    q=>q.previous.satnav.target.job=true,q=>q.previous.satnav.nearest_path=true,
    q=>delete q.previous.satnav.nearest_path,q=>q.previous.satnav.station=101,
    q=>q.previous.satnav.pin_distance++,q=>q.previous.satnav.arrivals++,
    q=>q.arrival.satnav.last_arrival='nearest_footpath',q=>q.arrival.satnav.target=q.previous.satnav.target,
    q=>q.arrival.satnav.arrival_notice={arrival:'nearest_footpath'},q=>q.arrival.satnav.plans++,
    q=>q.previous.trams.time.world_steps--,q=>q.previous.batch.completed=0,
    q=>q.arrival.batch.requested=6,q=>q.arrival.trams.time.pending=3,
    q=>q.arrival.batch.post_tick_foot_probes.from[0]++,q=>q.arrival.progress.clock++,
    q=>q.previous.navigation.revision++,q=>q.previous.physics.scene.epoch++,
    q=>q.arrival.random_streams.session.state++
  ]) {
    const q=foot();change(q);
    assert.throws(()=>checkJourney('foot',q,route),undefined,String(change));
  }
  for(const k of ['reached','length','station']){
    const q=foot(1);
    q.previous.walk_route={...q.previous.satnav};
    delete q.previous.satnav[k];
    assert.throws(()=>checkJourney('foot',q,route),/live arrival inputs/);
  }
});
test('ce295e034 strict distance and remaining station branches use the event position',()=>{
  for(const [distance,reached,remaining,ok] of [
    [2.499,false,12,true],[2.5,false,0,false],[2.5,true,11.99,true],
    [6.999,true,11,true],[7,true,0,false],[3,true,12,false],[3,false,1,false]
  ]){
    const p=foot(distance);
    Object.assign(p.previous.satnav,{reached,station:100-remaining});
    p.arrival.satnav.arrival_notice={arrival:'picked'};
    if(ok) assert(checkJourney('foot',p,route).decision);
    else assert.throws(()=>checkJourney('foot',p,route));
  }
});
test('both final frames must match the effective tape through the actual endpoint',()=>{
  const p=foot(),tape=Array.from({length:3},()=>[{throttle:1},0,11]);
  assert(checkJourney('foot',p,route,tape).decision);
  for(const bad of [tape.slice(1),[...tape,tape[0]],[tape[0],[{},0,11],tape[2]]])
    assert.throws(()=>checkJourney('foot',p,route,bad),/detached from effective/);
});
test('mixed decisions, absent proof, different controls and early aborts cannot shorten foot pairs',()=>{
  const make=role=>run(role,'walk',50,{scenario:'foot',observedResult:checkJourney('foot',foot(),route)});
  const compare=change=>benchmark([make('original'),{...make('pilot'),...change}]).scenarios.foot;
  assert.equal(compare({}).comparablePairs,1);
  for(const change of [fail,{signature:T},{observedResult:null},
    {observedResult:checkJourney('foot',foot(2),route)},{completed:false,problems:['missing previous']}]) {
    const r=compare(change);
    assert.equal(r.comparablePairs,0);
    assert.deepEqual(r.cohorts,[]);
  }
  const r=compare({completed:false,reportedComplete:true});
  assert.equal(r.pilot.reportedCompletions,1);
  assert.equal(r.pilot.unverified,1);
  assert.equal(r.pilot.verifiedJourneys,0);
});

const historical=process.env.SOP_R1180A;
test('historical foot endpoints remain visible without granting comparable journeys',{skip:!historical},()=>{
  const base=join(historical,'measurement-1797624938095');
  const specs=JSON.parse(readFileSync(join(base,'plan.json'),'utf8')).attempts;
  const attempts=specs.filter(x=>['foot2','foot3','foot4'].includes(x.pair)).map(x=>readAttempt(x,base));
  assert.equal(attempts.length,6);
  for(const a of attempts) {
    assert(a.reportedComplete&&!a.completed&&!a.failed);
    assert.deepEqual(a.reportedArrival,{event:'picked',count:1,verified:false});
    assert(a.problems.includes('gates: missing previous live foot step'));
  }
  const r=benchmark(attempts).scenarios.foot;
  assert.equal(r.original.unverified,3);
  assert.equal(r.pilot.unverified,3);
  assert.equal(r.comparablePairs,0);
  assert.deepEqual(r.cohorts,[]);
});
test('a summary without transaction coverage cannot earn paired taxi credit',()=>{
  for(const change of [{observedResult:null},{observedFrames:129},{reportedSettlement:{verified:false}}]){
    const r=group([run('original','x'),run('pilot','x',1,change)]);
    assert.equal(r.comparablePairs,0);
    assert.equal(r.pilot.completeWithEvidence,0);
  }
});

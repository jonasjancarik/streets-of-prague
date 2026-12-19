import test from 'node:test';
import assert from 'node:assert/strict';
import fs, { readFileSync } from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { join } from 'node:path';
import { doorTime } from './door-times.mjs';
import { journeyStages } from './preflight.mjs';
import { digest, map, source, normal, unresolved } from './oracle.mjs';
import { replayCosts, letna, letnaCoverage, benchmark, spread, checkJourney, readAttempt, materialFlag } from './benchmark.mjs';

const H='b'.repeat(64),T='c'.repeat(64);
function run(runner,pair,journey=50,change={}) {
  const base={binary:H,scene:H,initial:{seed:11,clock:133200,actors:T},protocol:{route:'A',timingSha256:T}};
  return {runner,scenario:'taxi',pair,retry:0,dir:runner+'-'+pair,mode:'uninterrupted',conditions:base,
    controlsSignature:H,observedResult:{id:{slot:73,generation:2},destination:0,paid:45,
      payment:{history:H,frame:10,through:130}},observedFrames:130,reportedSettlement:{verified:true},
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

function tramFixture(){
  const route={line:0,stops:['A','B','C','D','E']};
  const commands=[],tape=[];
  function command(cmd){
    const row={cmd,epoch:1,tick:tape.length,frames:tape.length};
    if(cmd.op==='step')row.completed=1;
    commands.push(row);
  }
  function step(throttle=0){
    tape.push([{throttle},0,11]);
    command({op:'step',dt:1/60,count:1,input:{throttle}});
  }
  function status(i,doors=false){
    const t=tape.length,done=i===5,money=10000+(done?450:0);
    return {game:{driving:false},progress:{money,clock:100+t/60},save:{completed:1,busy:false},
      taxi:{state:'Off'},pause_menu:{scene_epoch:1},ground_ready:true,restoring:false,
      random_streams:{session:{seed:11,state:11,draws:0}},
      trams:{time:{world_steps:t,real_frames:t,pending:null},runtime:{epoch:1,vehicle:71,
        lines:[{ref:'9',from:'A',to:'E',halts:5}],takeovers:1,manual:{track_nodes:10,options:[]},fault:null,
        actors:[{id:71,kind:'t15',line:0,rider:true}],driving:true,
        passengers:{at:route.stops[doors?i:i-1],on:2,off:3,doors,pending:false,open_capacity_wait:null}}},
      taxi_mission:{ready:true,progress:{taxis:0,couriers:0,pubs:0},runtime:{state:done?'offer':'on',
        id:'tram',run:done?null:1,pay:done?0:i*90,tram_vehicle:71,fault:null,
        tram_shift:{served:done?0:i,open:doors},
        progress:{earned:done?450:0,done:0,failed:0,tram_done:done?1:0}}}};
  }
  step();
  const boardable=status(0);
  boardable.trams.boardable=71;
  Object.assign(boardable.trams.runtime,{vehicle:null,driving:false,manual:null,takeovers:0});
  boardable.trams.runtime.actors[0].rider=false;
  command({op:'interact'});step();
  const passenger=status(0);
  Object.assign(passenger.trams.runtime,{driving:false,manual:null,takeovers:0});
  command({op:'tram',key:'takeover'});step();
  const driver=status(0);
  Object.assign(driver.taxi_mission.runtime,{id:null,state:'idle',run:null,tram_vehicle:null,tram_shift:null});
  command({op:'mission',action:'job'});command({op:'mission',action:'job'});step();
  const active=status(0),open=[],stops=[];
  for(let i=0;i<5;i++){
    if(i)step(1);
    command({op:'tram',key:'doors'});step();open.push(status(i,true));step();stops.push(status(i+1));
  }
  commands.push({cmd:{op:'save',slot:'hand:2'}});
  const saved=status(5);
  saved.save={completed:2,last_slot:'hand:2',busy:false};
  command({op:'pause_menu',action:'activate'});command({op:'saved_games',action:'activate'});
  const confirming={...status(5),saved_games:{state:{selected_slot:'hand:2',confirming:true}}};
  command({op:'saved_games',action:'activate'});
  const reloaded=structuredClone(saved);
  reloaded.pause_menu.scene_epoch=2;
  Object.assign(reloaded.trams.runtime,{vehicle:null,driving:false,manual:null,epoch:2,takeovers:0});
  Object.assign(reloaded.taxi_mission.runtime,{id:null,state:'idle',tram_shift:null});
  return {route,tape,commands,p:{boardable,passenger,driver,active,open,stops,saved,confirming,reloaded}};
}
const tramProof=({p,route,tape,commands})=>checkJourney('tram',p,route,tape,commands);
test('ordinary T15 proof binds passenger, manual command, five waves, exact payout and confirmed reload',()=>{
  const f=tramFixture(),proof=tramProof(f);
  assert.equal(proof.paid,450);
  assert.deepEqual(proof.service.closed,[6,9,12,15,18]);
  const get=key=>{
    const [,name,i]=key.split('-');
    return i?f.p[name==='stop'?'stops':name][i-1]:f.p[name];
  };
  for(const role of ['original','pilot'])
    assert.deepEqual(journeyStages(get,role,'tram',f.route,f.tape,f.commands,1),f.p);
  for(const change of [
    s=>delete s.passenger,s=>s.passenger.trams.runtime.driving=true,s=>s.driver.trams.runtime.takeovers++,
    s=>s.boardable.trams.boardable++,s=>s.driver.trams.runtime.actors[0].kind='t3',
    s=>s.active.trams.runtime.lines[0].ref='other',s=>s.open[2].trams.runtime.manual=null,
    s=>s.open[1].trams.runtime.passengers.doors=false,s=>s.open[3].taxi_mission.runtime.run++,
    s=>s.open[4].trams.runtime.passengers.at='D',s=>s.stops.pop(),
    s=>s.stops[4].trams.runtime.passengers.at='A',s=>s.stops[4].trams.runtime.passengers.off++,
    s=>s.stops[1].trams.runtime.actors[0].rider=false,s=>s.stops[2].taxi_mission.runtime.pay++,
    s=>s.stops[3].taxi_mission.runtime.tram_vehicle++,s=>s.stops[4].progress.money--,
    s=>s.saved.save.completed--,s=>s.saved.save.last_slot='auto',s=>s.saved.progress.clock++,
    s=>s.confirming.saved_games.state.selected_slot='hand:1',s=>s.confirming.saved_games.state.confirming=false,
    s=>s.reloaded.progress.money--,s=>s.reloaded.pause_menu.scene_epoch--,
    s=>s.reloaded.taxi_mission.runtime.progress.tram_done--,s=>s.reloaded.restoring=true
  ]){
    const q=tramFixture();change(q.p);assert.throws(()=>tramProof(q),undefined,String(change));
  }
});
test('T15 excludes detached stage inputs, absent throttle, repeated takeover and unconfirmed reload',()=>{
  for(const change of [
    q=>q.commands.find(x=>x.cmd.op==='interact').tick++,q=>q.commands.find(x=>x.cmd.key==='takeover').tick++,
    q=>q.commands.push({cmd:{op:'tram',key:'takeover'}}),q=>q.commands.find(x=>x.cmd.key==='doors').tick++,
    q=>q.commands.find(x=>x.cmd.input?.throttle===1).cmd.input.throttle=0,
    q=>q.commands.find(x=>x.completed&&x.tick===5).completed=0,
    q=>q.tape[6][0].throttle=0,q=>q.commands.find(x=>x.cmd.op==='save').cmd.slot='auto',
    q=>q.commands.pop(),q=>q.tape.pop()
  ]){
    const q=tramFixture();change(q);assert.throws(()=>tramProof(q),undefined,String(change));
  }
  const proof=tramProof(tramFixture());
  const rows=['original','pilot'].map(role=>run(role,'service',30,{scenario:'tram',level:'L1',
    observedFrames:18,reportedShift:{verified:true},observedResult:proof}));
  assert.equal(benchmark(rows).scenarios.tram.comparablePairs,1);
  rows[0].reportedShift.verified=false;
  assert.equal(benchmark(rows).scenarios.tram.comparablePairs,0);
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
test('R1180A sparse T15 closures retain the reported 432 Kč without paired credit',{skip:!historical},()=>{
  const base=join(historical,'measurement-1797624938095');
  const specs=JSON.parse(readFileSync(join(base,'plan.json'),'utf8')).attempts.filter(x=>x.pair==='tram3');
  const rows=specs.map(s=>readAttempt(s,base)),a=rows.find(x=>x.runner==='original');
  assert(a.reportedComplete&&!a.completed&&!a.failed&&!a.reportedShift.verified);
  assert.equal(a.observedFrames,25513);
  assert.equal(new Set(a.reportedShift.stops).size,5);
  assert.equal(a.reportedShift.saved-a.reportedShift.before,432);
  assert.equal(a.reportedShift.reloaded,10386);
  assert(a.problems.includes('gates: missing T15 takeover, door or load evidence'));
  assert.equal(benchmark(rows).scenarios.tram.comparablePairs,0);
});

function outcomePair(scenario,id='outcome') {
  const taxi=scenario==='taxi';
  return ['original','pilot'].map((runner,i)=>run(runner,id,i?20:50,{
    scenario,level:'L1',observedFrames:taxi?130:18,reportedShift:{verified:true},
    observedResult:taxi?taxiProof(taxiFixture()):tramProof(tramFixture())
  }));
}
test('equal declarations and signatures cannot rescue different taxi or T15 outcomes',()=>{
  for(const [scenario,key,change] of [
    ['taxi','actor',r=>r.id.generation++],
    ['taxi','destination',r=>r.destination++],
    ['taxi','fare',r=>r.paid+=5],
    ['tram','actor',r=>r.service.id++],
    ['tram','line',r=>r.service.line.ref='12'],
    ['tram','line',r=>r.service.line.to='Other terminus'],
    ['tram','stops',r=>r.stops.reverse()],
    ['tram','passengers',r=>{r.stops[0].on++;r.stops[0].off--;}],
    ['tram','payout',r=>{r.stops[4].off++;r.paid+=6;}]
  ]){
    const rows=outcomePair(scenario);
    change(rows[1].observedResult);
    const r=benchmark(rows).scenarios[scenario];
    assert.equal(r.comparablePairs,0);
    assert.deepEqual(r.cohorts,[]);
    assert(r.pairs[0].reasons.includes('different observed '+scenario+' '+key));
    assert.equal(r.original.verifiedJourneys,1);
    assert.equal(r.pilot.verifiedJourneys,1);
    assert.equal(r.original.totalWallMs,70);
    assert.equal(r.pilot.totalWallMs,40);
    assert.equal(r.pairs[0].pilot.journey,20);
  }
});
test('matched workloads permit different controls and durations but stay in separate timing cohorts',()=>{
  for(const scenario of ['taxi','tram']){
    const a=outcomePair(scenario,'A'),b=outcomePair(scenario,'B');
    a[1].signature=T;
    a[1].controlsSignature=T;
    a[1].observedFrames++;
    if(scenario==='taxi'){
      Object.assign(a[1].observedResult.payment,{history:T,frame:11,through:131});
      for(const row of b)row.observedResult.id.slot++;
    }else{
      Object.assign(a[1].observedResult.service,{takeover:3,closed:[7,10,13,16,19],through:19});
      for(const row of b) row.observedResult.service.line.ref='12';
    }
    const result=benchmark([...a,...b]).scenarios[scenario];
    assert.equal(result.comparablePairs,2);
    assert.deepEqual(result.pairs.map(x=>x.sameEffectiveControls),[false,true]);
    assert.deepEqual(result.cohorts.map(x=>x.pairs),[1,1]);
    assert.notEqual(result.pairs[0].cohort,result.pairs[1].cohort);
  }
});
test('missing observed identities exclude even two equally incomplete result projections',()=>{
  for(const scenario of ['taxi','tram']){
    const rows=outcomePair(scenario);
    for(const row of rows){
      delete row.controlsSignature;
      if(scenario==='taxi')delete row.observedResult.id;
      else delete row.observedResult.service.line;
    }
    const result=benchmark(rows).scenarios[scenario];
    assert.equal(result.comparablePairs,0);
    assert.equal(result.pairs[0].sameEffectiveControls,null);
    assert(result.pairs[0].reasons.includes('missing observed '+scenario+' journey'));
  }
});

function reviewedFailure(){
  return run('pilot','confirmed',1,{...fail,outcome:'test defect',
    first:{stage:'pickup',tick:363,clock:133206,command:{tick:353,cmd:{op:'step',count:12,input:{}}},
      actual:{draws:121464},expected:{draws:121481}},
    review:{stage:'pickup',tick:363,clock:133206,preconditions:'Coming, ten updates complete, one pending',
      finding:'confirmed',cause:'test defect',receipt:'trial/result.json#firstDivergence',
      reference:{location:'scripts/stabilization-pilot/oracle.mjs:72'},
      why:'Compared completed RNG to a later pending prefix',gate:'paid exit',gateExercised:false,
      next:'Check each state against its own boundary'}});
}
test('failure labels and an accident outcome cannot establish a collision or steering cause',()=>{
  const crash=run('pilot','crash',1,{...fail,outcome:normal,cause:unresolved,
    first:{stage:'ride',tick:6050,reason:'lost agent'},review:{reference:{source,location:'src/taxi.ts'},
      observed:'Off with free exit after loss',gate:'paid exit',gateExercised:false,next:'Review impact contacts'}});
  const steering=reviewedFailure();
  steering.pair='steering';steering.dir='steering';
  Object.assign(steering.review,{finding:'hypothesis',why:'Steering may have cut a corner'});
  const bare=run('pilot','bare',1,{...fail,cause:'confirmed game defect'});
  const rows=[crash,steering,bare,reviewedFailure()],snapshot=structuredClone(rows);
  const report=benchmark(rows),stats=report.scenarios.taxi.pilot;
  assert.deepEqual(rows,snapshot);
  assert.deepEqual([stats.failures,stats.reportedCauseFailures,stats.attributedFailures,stats.unresolvedFailures],
    [4,3,1,3]);
  assert.deepEqual(stats.failureWallMs,[3,3,3,3]);
  assert.equal(stats.totalWallMs,12);
  assert.equal(report.attempts[0].outcome,normal);
  assert.equal(report.attempts[2].cause,'confirmed game defect');
  assert.deepEqual(report.attempts.map(a=>a.attribution.cause),[unresolved,unresolved,unresolved,'test defect']);
  assert.deepEqual(report.attempts.map(a=>a.first),snapshot.map(a=>a.first));
  assert.deepEqual(report.attempts.map(a=>a.review),snapshot.map(a=>a.review));
  assert.equal(report.scenarios.taxi.comparablePairs,0);
});
test('a causal review needs the same divergence, command, receipt, clock, reference and gate status',()=>{
  for(const change of [
    a=>a.review.stage='exit',a=>a.review.tick++,a=>a.review.clock++,a=>delete a.first.command,
    a=>a.first.command.tick=364,a=>a.first.expected=a.first.actual,a=>delete a.first.actual,
    a=>a.review.receipt='comparison.json#firstDivergence',a=>delete a.review.preconditions,
    a=>a.review.gateExercised='no',a=>delete a.review.gate,a=>delete a.review.next,
    a=>a.review.cause=normal,a=>a.review.why=' ',a=>a.review.reference={source:'other',location:'src/taxi.ts'},
    a=>a.review.reference={source,replay:{map,receipt:'control',matchedThrough:350}},
    a=>a.review.reference={source,replay:{map:'wrong',receipt:'control',matchedThrough:362}}
  ]){
    const row=reviewedFailure();change(row);
    const report=benchmark([row]);
    assert.equal(report.scenarios.taxi.pilot.attributedFailures,0,String(change));
    assert(report.attempts[0].attribution.gaps.length>0);
  }
  for(const reference of [{source,location:'src/taxi.ts'},{source,replay:{map,receipt:'control',matchedThrough:362}}]){
    const row=reviewedFailure();row.review.reference=reference;
    assert.equal(group([row]).pilot.attributedFailures,1);
  }
});
const letnaRoot=process.env.SOP_R1177A;
test('Letná supports the pilot assertion defect while the hold and original loss remain unresolved',
  {skip:!letnaRoot},()=>{
    const report=letna(join(letnaRoot,'pilottaxi-1797617594462'),join(letnaRoot,'originaltaxi-1797618450676'));
    const [pilot,original]=report.attempts;
    assert.equal(pilot.runnerLabels.cause,unresolved);
    assert.equal(pilot.attribution.cause,'test defect');
    assert.equal(pilot.review.holdCause,unresolved);
    assert.equal(pilot.review.gateExercised,false);
    assert.deepEqual([pilot.first.command.tick,pilot.first.tick,pilot.review.completedDraws,pilot.review.statusDraws],
      [353,363,121464,121481]);
    assert.equal(original.review.testFailure,'test defect');
    assert.equal(original.review.firstMissing,6050);
    assert.equal(original.review.lastRecordedInput.before,5461);
    assert.equal(original.review.impactInput,unresolved);
    assert.equal(original.attribution.cause,unresolved);
    assert.equal(report.scenarios.taxi.original.attributedFailures,0);
    assert.equal(report.scenarios.taxi.pilot.attributedFailures,1);
    assert.equal(report.scenarios.taxi.comparablePairs,0);
    assert.equal(report.qualification,false);
  });

const replayTaxi=()=>({
  config:{pilot:'taxi',replay:true,through:'before-boarding'},method:'known-start input replay',
  metrics:{setup_ms:2,runtime_ms:28,wall_ms:30,to_before_boarding_ms:10,continuation_ms:18,
    batches:7,completedSteps:6,retryCosts:{pickup:{zeroCompleted:1,wall_ms:3}}},
  stages:[{name:'pickup',wall_ms:4},{name:'board',wall_ms:13,tick:5,realFrames:5}],
  marks:[{name:'before-boarding',tick:5,samples:5}]
});
test('timed replay phases require ordered runner clocks and an actual matching boundary',()=>{
  const cost=replayCosts(replayTaxi(),40);
  assert.deepEqual(cost,{sessionMs:30,setupMs:2,prefixMs:10,continuationMs:18,boundary:'before-boarding',
    holdRetryMs:3,issues:[]});
  for(const change of [
    r=>r.method='direct restore',r=>delete r.metrics.to_before_boarding_ms,r=>r.metrics.runtime_ms++,
    r=>r.metrics.setup_ms=-1,r=>r.metrics.continuation_ms++,r=>r.stages.reverse(),
    r=>r.stages[1].wall_ms=11,r=>r.marks[0].samples--,r=>r.marks.push(r.marks[0]),
    r=>r.config.through='exit',r=>r.metrics.wall_ms=41
  ]){
    const r=replayTaxi();change(r);
    const bad=replayCosts(r,40);
    assert.equal(bad.prefixMs,null,String(change));
    assert.equal(bad.continuationMs,null);
    assert(bad.issues.length);
  }
  const r=replayTaxi();
  r.metrics.retryCosts.pickup.wall_ms=31;
  assert.equal(replayCosts(r,40).holdRetryMs,null);
  const tram={config:{pilot:'tram',through:'before-takeover',replay:true},
    metrics:{setup_ms:5,runtime_ms:70,wall_ms:75},marks:[{name:'before-takeover',tick:20,samples:20}],
    stages:[{name:'takeover',wall_ms:25,tick:20,realFrames:20}]};
  assert.equal(replayCosts(tram,90).prefixMs,20);
  tram.config.through='before-fourth-doors';
  assert.equal(replayCosts(tram,90).prefixMs,null);
});
test('public marks, replay claims, direct resume and missing retries cannot manufacture a verified continuation',()=>{
  const one=run('pilot','r',10,{mode:'replay',replayValidated:true});
  const direct=run('pilot','d',11,{mode:'replay',replayProof:{method:'direct restore',prefixVerified:true,continuationVerified:true}});
  const failed=run('pilot','f',10,{...fail,mode:'replay',retry:2,replayProof:{
    method:'known-start input replay',prefixVerified:true,continuationVerified:true}});
  const r=group([one,direct,failed]).replay;
  assert.deepEqual([r.publicBoundariesVerified,r.directRestoreAttempts,r.directRestoresVerified,
    r.continuationsVerified,r.incompleteOrUnverified,r.failures],[1,1,0,0,3,1]);
  assert.equal(r.retryWallMs,null);
  assert.equal(r.totalWallMs,64);
  assert.equal(group([{...one,wallMs:null}]).replay.totalWallMs,null);
});
const replayRoot=process.env.SOP_R1192A;
test('R1192A distinguishes independent paid replay, rejected startup and missing control',{skip:!replayRoot},()=>{
  const controlDir=join(replayRoot,'platultracontrol-1797635539454');
  const spec={pair:'taxi-replay',dir:join(replayRoot,'platultrareplay-1797636080062'),retry:1,controlDir};
  const failed=readAttempt({...spec,dir:join(replayRoot,'platultrareplay-1797635986173'),retry:0});
  const success=readAttempt(spec);
  const report=group([failed,success]),r=report.replay;
  assert.equal(report.comparablePairs,0);
  assert.deepEqual([r.attempts,r.failures,r.inputPrefixesVerified,r.continuationsVerified,
    r.directRestoresVerified,r.totalWallMs,r.retryWallMs],[2,1,1,1,0,487190,422594]);
  assert.equal(r.runs[0].costs.prefixMs,null);
  assert.equal(r.runs[0].costs.setupMs,null);
  assert.equal(r.runs[0].first.tick,0);
  const repeat=readAttempt({...spec,pair:'independent-repeat',retry:0,
    dir:join(replayRoot,'platultrareplay-1797636512017')});
  const all=group([failed,success,repeat]);
  assert.deepEqual(all.replay.runs.map(x=>x.wallMs),[64596,422594,424766]);
  assert.match(all.replay.runs[0].first.message,/replay mismatch before initial: streaming/);
  assert.deepEqual([all.replay.totalWallMs,all.replay.retryWallMs,all.replay.continuationsVerified],
    [911956,422594,2]);
  assert.equal(all.pilot.attempts,0);
  assert.deepEqual(all.cohorts,[]);
  const costs=r.runs[1].costs;
  assert.equal(costs.wrapperSetupMs,63201);
  assert.deepEqual([costs.setupMs,costs.prefixMs,costs.continuationMs,costs.holdRetryMs].map(Math.round),
    [23,75284,282904,6449]);
  for(const missing of [undefined,spec.dir]){
    const unverified=readAttempt({...spec,controlDir:missing});
    assert.equal(unverified.replayProof.continuationVerified,false);
    assert.equal(unverified.replayProof.prefixVerified,false);
    assert(unverified.replayProof.issue);
  }
});
const blockedRoot=process.env.SOP_R1195A;
test('R1195A reproduced obstruction has a measured junction split and zero arrival credit',{skip:!blockedRoot},()=>{
  const dir=join(blockedRoot,'footatomicreplay-1797644857442');
  const a=readAttempt({dir,pair:'blocked',retry:0,controlDir:join(blockedRoot,'footatomiccontrol-1797644749960')});
  const r=benchmark([a]).scenarios.foot.replay;
  assert.deepEqual([r.inputPrefixesVerified,r.continuationsVerified,r.failures,r.totalWallMs],[1,0,1,87037]);
  assert(r.runs[0].proof.reproducedFailure);
  const blocked=r.runs[0].proof.obstruction;
  assert.deepEqual([blocked.checkpoint,blocked.lastMoving,blocked.firstBoth,blocked.failedAt],[160,162,163,405]);
  assert.equal(blocked.cause,unresolved);
  assert.deepEqual([blocked.retained.revision,blocked.diagnosticQuery.revision],[41,41]);
  assert.equal(blocked.diagnosticQuery.tick,164);
  assert(blocked.diagnosticQuery.geometryChanged);
  assert.notEqual(blocked.retained.digest,blocked.diagnosticQuery.digest);
  assert(blocked.retained.first[0]>blocked.retained.from[0]);
  assert(blocked.diagnosticQuery.first[0]<blocked.diagnosticQuery.from[0]);
  assert.equal(r.runs[0].costs.holdRetryMs,null);
  assert.deepEqual([a.replayCosts.prefixMs,a.replayCosts.continuationMs].map(Math.round),[9808,11647]);
  const result=JSON.parse(readFileSync(join(dir,'trial/result.json'),'utf8'));
  const junction=JSON.parse(readFileSync(join(dir,'junction-160.json'),'utf8'));
  const events=readFileSync(join(dir,'trial/events.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
  const x=events.find(e=>e.effectiveFrames===160);
  x.clock++;
  assert.equal(replayCosts(result,a.wallMs,{events,junction}).prefixMs,null);
  x.clock--;x.wall_ms=0;
  assert.equal(replayCosts(result,a.wallMs,{events,junction}).prefixMs,null);
});

const fourth='before-fourth-doors',fifth='before-fifth-doors';
function tramTimes(){
  const marks=[],commands=[],events=[],rows=[],ownerStarted=1234;
  for(let i=0;i<5;i++){
    const tick=i+1,stage=i===4?'fifth-approach':i===3?'fourth-approach':'manual-stops';
    const state={tick,stage,worldSteps:tick,realFrames:tick,effectiveFrames:tick,clock:100+tick,served:i};
    commands.push({tick:i,cmd:{op:'step'}});
    events.push({...state,op:'step',completed:1,reason:'complete',rng:{draws:tick},wall_ms:10*tick});
    if(i>=3){
      const id={name:i===3?fourth:fifth,tick,realFrames:tick,commands:commands.length,batches:tick};
      const mark={...id,clock:state.clock,worldSteps:tick,draws:tick,samples:tick,groups:{tram:H}};
      marks.push(mark);
      rows.push({...id,ownerStarted,run:1,markSha256:digest(mark),wall_ms:10*tick+2});
    }
    commands.push({tick,cmd:{op:'tram',key:'doors'}});
    events.push({...state,op:'tram',previous:{worldSteps:tick,realFrames:tick},wall_ms:10*tick+4});
  }
  const r={config:{pilot:'tram',through:fourth,replay:true},marks,receipt:{shift:{run:1}},
    metrics:{setup_ms:5,runtime_ms:70,wall_ms:75,commands:commands.length,batches:5,completedSteps:5},
    stages:[{name:'fourth-approach',wall_ms:35},{name:'fifth-approach',wall_ms:45},{name:'save',wall_ms:60}]};
  const proof={method:'known-start input replay',prefixVerified:true,continuationVerified:true,
    doorMarks:Object.fromEntries(marks.map(m=>[m.name,digest(m)]))};
  return {r,proof,events,commands,rows,ownerStarted};
}
const measuredDoors=x=>replayCosts(x.r,90,{doors:()=>x});
test('independent pre-door splits count one replay wall and one continuation',()=>{
  const x=tramTimes(),costs=measuredDoors(x);
  assert.deepEqual(costs.issues,[]);
  assert.deepEqual(costs.doors,{[fourth]:{prefixMs:37,continuationMs:33},[fifth]:{prefixMs:47,continuationMs:23}});
  assert.equal(costs.prefixMs,37);
  const a=run('pilot','t',70,{scenario:'tram',mode:'replay',replayCosts:costs,replayProof:x.proof});
  const summary=benchmark([a]).scenarios.tram.replay;
  assert.deepEqual([summary.attempts,summary.continuationsVerified,summary.totalWallMs],[1,1,90]);
  delete x.r.config.through;
  assert.deepEqual(measuredDoors(x).issues,[]);
  assert.equal(measuredDoors(x).prefixMs,null);
  assert.deepEqual(measuredDoors(x).doors,costs.doors);
  x.r.config.through=fifth;
  assert.equal(measuredDoors(x).prefixMs,47);
  x.rows.pop();
  assert.equal(measuredDoors(x).prefixMs,null);
  assert.equal(measuredDoors(x).doors[fourth].prefixMs,37);
  const y=tramTimes();y.rows.shift();
  assert.equal(measuredDoors(y).doors[fifth].prefixMs,47);
  assert.equal(measuredDoors(y).prefixMs,null);
});
test('reject swapped, duplicate, foreign, detached or unverified door timing',()=>{
  for(const mutate of [
    x=>delete x.rows[0].batches,x=>x.rows[1].batches--,x=>x.r.metrics.batches++,x=>{
      const mark=x.r.marks[0];
      x.rows[0].batches=++mark.batches;
      x.proof.doorMarks[fourth]=x.rows[0].markSha256=digest(mark);
    },
    x=>x.rows.reverse(),x=>x.rows[1]=x.rows[0],x=>x.rows[0].ownerStarted++,x=>x.rows[0].run++,
    x=>x.rows[0].tick++,x=>x.rows[1].commands--,x=>x.rows[0].realFrames++,x=>x.rows[1].wall_ms=42,
    x=>x.rows[0].wall_ms=39,x=>x.rows[0].wall_ms=45,x=>x.events[7].previous.worldSteps++,
    x=>x.events[8].stage='fourth-approach',x=>x.events[6].rng.draws++,x=>x.events.pop(),
    x=>x.commands[7].cmd.key='other',x=>x.commands[9].tick++,x=>x.r.marks[0].groups.tram=T,
    x=>x.proof.doorMarks[fifth]=H,x=>x.proof.continuationVerified=false,x=>x.proof.method='direct restore'
  ]){
    const x=tramTimes();mutate(x);
    const costs=measuredDoors(x);
    assert.deepEqual(costs.doors,{[fourth]:null,[fifth]:null},String(mutate));
    assert.equal(costs.prefixMs,null);
    assert.equal(costs.sessionMs,75);
  }
});
test('R1192A approach and command times cannot replace missing pre-door marks',{skip:!replayRoot},()=>{
  const trial=join(replayRoot,'tramgatecontrol-1797636973898','trial');
  const r=JSON.parse(readFileSync(join(trial,'result.json'),'utf8'));
  const mark=r.marks.find(m=>m.name===fourth);
  assert.deepEqual([mark.tick,mark.commands,mark.wall_ms],[20437,20651,undefined]);
  assert(!r.marks.some(m=>m.name===fifth));
  // Exercise the historical shape as a replay without granting it a control.
  const costs=replayCosts({...r,config:{...r.config,replay:true,through:fourth}},r.metrics.wall_ms);
  assert.deepEqual(costs.doors,{[fourth]:null,[fifth]:null});
  assert.equal(costs.prefixMs,null);
});

test('R1192A producer binds all held attempts before fourth doors, even with a valid mark hash',
  {skip:!replayRoot},()=>{
    const dir=join(replayRoot,'tramgatecontrol-1797636973898');
    const json=name=>JSON.parse(readFileSync(join(dir,name+'.json'),'utf8'));
    const tape=name=>readFileSync(join(dir,'trial',name+'.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const r=json('trial/result'),mark=r.marks.find(m=>m.name===fourth);
    const commands=tape('commands'),events=tape('events'),batches=tape('batch-trace');
    const prefix=batches.filter(b=>b.command<mark.commands);
    assert.equal(prefix.length,mark.batches);
    assert.equal(prefix.filter(b=>b.completed===0).length,196);
    assert(prefix.every(b=>events[b.command].completed===b.completed&&
      events[b.command].effectiveFrames===b.offset+b.completed));
    const ownerStarted=json('owner').started,run=json('trial/8-before-fourth-doors').taxi_mission.runtime.run;
    // Simulated elapsed sample and proof exercise only the timing adapter.
    const proof={method:'known-start input replay',prefixVerified:true,continuationVerified:true,
      doorMarks:{[fourth]:digest(mark)}};
    const row=doorTime(mark,936800.125,ownerStarted,run);
    const replay={...r,config:{...r.config,replay:true,through:fourth}};
    const measure=()=>replayCosts(replay,r.metrics.wall_ms,{doors:()=>({ownerStarted,commands,events,proof,rows:[row]})});
    assert.equal(measure().doors[fourth].prefixMs,row.wall_ms-r.metrics.setup_ms);
    assert.equal(measure().doors[fifth],null);
    row.batches=mark.samples;
    assert.equal(measure().doors[fourth],null);
    row.batches=mark.batches;
    events[prefix.find(b=>b.completed===0).command].completed=1;
    assert.equal(measure().doors[fourth],null);
  });

test('R1192A failed tram replay retains one verified prefix and all wall costs',{skip:!replayRoot},()=>{
  const dir=join(replayRoot,'tramgatereplay-1797638276796');
  const controlDir=join(replayRoot,'tramgatecontrol-1797636973898');
  const spec={pair:'tram-reload',retry:0,dir,controlDir};
  const a=readAttempt(spec),scenario=benchmark([a]).scenarios.tram,r=scenario.replay;
  const [run]=r.runs;
  assert.equal(scenario.comparablePairs,0);
  assert.deepEqual([r.attempts,r.failures,r.inputPrefixesVerified,r.publicBoundariesVerified,
    r.continuationsVerified,r.incompleteOrUnverified,r.directRestoresVerified,r.totalWallMs],
    [1,1,1,0,0,1,0,1287524]);
  assert.equal(run.proof.boundary,fourth);
  assert.equal(run.proof.continuationVerified,false);
  assert.equal(run.proof.tramPrefix.qualification,false);
  assert.deepEqual(run.proof.tramPrefix.verified.map(x=>[x.name,x.tick]),[[fourth,20437]]);
  assert.match(run.proof.tramPrefix.blocker,/before-fifth-doors/);
  assert.equal(run.first.stage,'reload');
  assert.equal(run.first.tick,25522);
  assert.deepEqual([run.costs.sessionMs,run.costs.setupMs].map(Math.round),[1222155,20]);
  assert.deepEqual([run.costs.prefixMs,run.costs.continuationMs],[null,null]);
  assert.deepEqual(run.costs.doors,{[fourth]:null,[fifth]:null});
  for(const other of [undefined,dir,join(replayRoot,'platultracontrol-1797635539454')]){
    const rejected=readAttempt({...spec,controlDir:other});
    assert.equal(rejected.replayProof.prefixVerified,false);
    assert(rejected.replayProof.issue);
    assert.equal(rejected.failed,true);
    assert.equal(rejected.wallMs,r.totalWallMs);
  }
});

test('failed tram continuation cannot borrow splits from a sidecar or takeover stage',()=>{
  const x=tramTimes();
  for(const failure of [{completed:false},{failure:'reload failed'},{firstDivergence:{tick:5}}]){
    const costs=replayCosts({...x.r,...failure},90,{doors:()=>x});
    assert.deepEqual(costs.doors,{[fourth]:null,[fifth]:null});
    assert.equal(costs.prefixMs,null);
    assert.equal(costs.continuationMs,null);
    assert.equal(costs.sessionMs,75);
  }
  x.r.config.through='before-takeover';
  x.r.marks.unshift({name:'before-takeover',tick:1,samples:1});
  x.r.stages.unshift({name:'takeover',wall_ms:9,tick:1,realFrames:1});
  assert.equal(measuredDoors(x).prefixMs,4);
  const costs=replayCosts(x.r,90,{doors:()=>x,failed:true});
  assert.equal(costs.prefixMs,null);
  assert.equal(costs.continuationMs,null);
  assert.equal(costs.setupMs,5);
});

test('R1192A equal taxi tapes must prove ownership during booking, worker holds and ride',
  {skip:!replayRoot},t=>{
    const spec={pair:'taxi-owners',retry:0,dir:join(replayRoot,'platultrareplay-1797636080062'),
      controlDir:join(replayRoot,'platultracontrol-1797635539454')};
    const read=fs.readFileSync;
    const rows=name=>read(join(spec.controlDir,'trial',name+'.jsonl'),'utf8').trimEnd().split('\n').map(JSON.parse);
    const batches=rows('batch-trace'),held=batches.filter(x=>!x.completed);
    assert.deepEqual([batches.length,held.length,held.filter(x=>x.taxiFrame.sync.pending_input).length],[7048,39,34]);
    assert.deepEqual(batches.slice(201,203).map(x=>x.taxiFrame.sync.input_owner),['scripted','pad']);
    assert(readAttempt(spec).replayProof.continuationVerified);

    // In-memory read substitutions on both sides in this isolated test only.
    // Do not change the preserved receipts or the session logger.
    let file,mutate;
    const mock=t.mock.method(fs,'readFileSync',(path,...args)=>{
      const data=read(path,...args);
      if(![spec.dir,spec.controlDir].some(dir=>path===join(dir,'trial',file))) return data;
      if(file.endsWith('.jsonl')){
        const lines=data.trimEnd().split('\n');
        const [index,change]=mutate,x=JSON.parse(lines[index]);
        change(x);
        lines[index]=JSON.stringify(x);
        return lines.join('\n');
      }
      const x=JSON.parse(data);
      mutate(x);
      return JSON.stringify(x);
    });
    try {
      syncBuiltinESMExports();
      for(const [name,change,prefix,issue] of [
        ['batch-trace.jsonl',[0,x=>x.taxiFrame.sync.input_owner='unfocused'],false,/attempt 0 /],
        ['batch-trace.jsonl',[0,x=>x.taxiFrame.sync.pending_input=false],false,/attempt 0 /],
        ['batch-trace.jsonl',[4,x=>delete x.taxiFrame.sync.input_owner],false,/attempt 4 /],
        ['batch-trace.jsonl',[201,x=>x.taxiFrame.sync.input_owner='pad'],false,/attempt 201 /],
        ['batch-trace.jsonl',[202,x=>x.taxiFrame.sync.input_owner='scripted'],false,/attempt 202 /],
        ['batch-trace.jsonl',[1658,x=>x.taxiFrame.sync.input_owner='start'],true,/attempt 1658 /],
        ['batch-trace.jsonl',[2919,x=>x.taxiFrame.sync.input_owner='unfocused'],true,/attempt 2919 /],
        ['batch-trace.jsonl',[1630,x=>x.taxiFrame.sync.pending_input=true],true,/attempt 1630 /],
        ['source.jsonl',[192,x=>x.inputs.at(-1).cmd.focused=false],false,/source action at frame 192/],
        ['1-called.json',x=>x.pointer_ui.pressed=true,false,/at called/],
        ['4-seated.json',x=>x.pointer_ui.focused=false,true,/at seated/],
        ['5-destination.json',x=>x.gamepad.using=false,true,/at destination/],
        ['batch-trace.jsonl',[6927,x=>x.taxiFrame.note='Zipp   50 Kč'],true,/detached taxi exit/],
        ['batch-trace.jsonl',[6926,x=>x.taxiFrame.actor.final=false],true,/final approach/],
        ['6-exit.json',x=>delete x.replay_checkpoint.input_owner,true,/at exit/]
      ]){
        mock.mock.resetCalls();
        file=name;mutate=change;
        const a=readAttempt(spec);
        assert.equal(a.replayProof.prefixVerified,prefix,String(issue));
        assert.equal(a.replayProof.continuationVerified,false);
        assert.match(a.replayProof.issue,issue);
        assert(a.reportedComplete&&!a.failed,'observed paid completion remains recorded');
      }
    } finally {
      mock.mock.restore();
      syncBuiltinESMExports();
    }
  });

test('R1177A historical projection omits only the two counters retained by live status',
  {skip:!letnaRoot},()=>{
    for(const dir of ['pilottaxi-1797617594462','originaltaxi-1797618450676']){
      const a=readAttempt({dir:join(letnaRoot,dir),pair:'legacy',retry:0});
      assert(!a.problems.some(x=>x.startsWith('initial:')),a.problems.join(', '));
      const {worldSteps,realFrames,...legacy}=a.conditions.initial;
      assert.deepEqual([worldSteps,realFrames],[0,0]);
      const file=a.runner==='pilot'?'trial/result.json':'comparison.json';
      assert.deepEqual(legacy,JSON.parse(readFileSync(join(a.dir,file),'utf8')).initial);
    }
  });

test('both paired readers reject vacuous or detached initial claims and unsettled starts',
  {skip:!historical},t=>{
    const base=join(historical,'measurement-1797624938095');
    const specs=JSON.parse(readFileSync(join(base,'plan.json'),'utf8')).attempts.filter(x=>x.pair==='foot2');
    assert.equal(specs.length,2);
    const read=fs.readFileSync;
    let changes=new Map();
    const mock=t.mock.method(fs,'readFileSync',(path,...args)=>changes.get(path)??read(path,...args));
    try {
      syncBuiltinESMExports();
      for(const spec of specs){
        const original=spec.runner==='original',dir=join(base,spec.dir);
        const result=join(dir,original?'comparison.json':'trial/result.json');
        const status=join(dir,original?'live.json':'trial/0-initial.json');
        changes.clear();
        const good=readAttempt(spec,base);
        assert.equal(good.conditions.initial.realFrames,0);
        assert(!good.problems.some(x=>x.startsWith('initial:')));
        for(const change of [
          r=>r.initial={},r=>r.initial=[],r=>r.initial={clock:r.initial.clock},
          r=>delete r.initial.seeded,r=>delete r.initial.realFrames,r=>r.initial.walker[0]++,
          r=>r.initial.traffic='foreign',r=>r.initial.extra=true,
          (r,s)=>s.trams.time.pending={steps:1},(r,s)=>s.physics.scene.steps++,
          (r,s)=>s.trams.time.real_frames=r.initial.realFrames=1,
          (r,s)=>s.trams.time.world_steps=r.initial.worldSteps=r.initial.tick=1,
          (r,s)=>s.physics.r2_ready=false,(r,s)=>s.game.paused=true,
          r=>r.config.initial={clock:r.initial.clock},
          ...original?[]:[r=>{delete r.initial.worldSteps;delete r.initial.realFrames;}]
        ]){
          mock.mock.resetCalls();
          const r=JSON.parse(read(result)),s=JSON.parse(read(status));
          change(r,s);
          changes=new Map([[result,JSON.stringify(r)],[status,JSON.stringify(s)]]);
          const bad=readAttempt(spec,base);
          assert.equal(bad.conditions.initial,null,String(change));
          assert(bad.problems.some(x=>x.startsWith('initial:')),String(change));
          assert.equal(bad.reportedComplete,good.reportedComplete);
          assert.equal(bad.wallMs,good.wallMs);
        }
      }
    } finally {
      mock.mock.restore();
      syncBuiltinESMExports();
    }
  });

test('equally invalid startup inputs cannot earn comparable timing across both roles',
  {skip:!historical},t=>{
    // Synthetic matched pair only. Reuse historical file shapes, replace the
    // scene and journey in memory. Never credit the old incomplete arrivals.
    const base=join(historical,'measurement-1797624938095');
    const read=fs.readFileSync,exists=fs.existsSync,json=p=>JSON.parse(read(p));
    const specs=json(join(base,'plan.json')).attempts.filter(x=>x.pair==='foot2');
    const files=new Map(),initial=json(join(base,specs[0].dir,'trial/0-initial.json'));
    const put=(p,x)=>files.set(p,JSON.stringify(x));
    const journey=foot(),trace=Array(3).fill(JSON.stringify([{throttle:1},0,11])).join('\n');
    for(const spec of specs){
      const dir=join(base,spec.dir),metadata=join(base,spec.evidence),e=json(metadata);
      e.completedFrames=3;e.protocol.route=route;e.journey=journey;
      put(metadata,e);
      files.set(join(dir,'actual-controls.jsonl'),trace);
      for(const [k,v] of Object.entries(journey)) put(join(dir,'bench-'+k+'.json'),v);
      if(spec.runner==='pilot'){
        const path=join(dir,'trial/result.json'),r=json(path);
        r.metrics.completedSteps=3;put(path,r);
      }
    }
    const reader=t.mock.method(fs,'readFileSync',(p,...args)=>files.get(p)??read(p,...args));
    const has=t.mock.method(fs,'existsSync',p=>files.has(p)||exists(p));
    try {
      syncBuiltinESMExports();
      function pair(change=()=>{}){
        const attempts=specs.map(spec=>{
          const dir=join(base,spec.dir),live=structuredClone(initial),ready=json(join(dir,'bench-ready.json'));
          change(live,ready,spec.runner);
          put(join(dir,spec.runner==='pilot'?'trial/0-initial.json':'live.json'),live);
          put(join(dir,'bench-ready.json'),ready);
          return readAttempt(spec,base);
        });
        const r=benchmark(attempts).scenarios.foot;
        reader.mock.resetCalls();has.mock.resetCalls();
        return {r,attempts};
      }
      const steps=[1,2,3].map(n=>({cmd:{op:'step',count:1,dt:1/60,input:{throttle:1}},
        completed:1,epoch:1,frames:n,tick:n,at:n}));
      function commands(rows){
        for(const spec of specs)files.set(join(base,spec.dir,'actual-commands.jsonl'),
          rows.map(x=>JSON.stringify(x)).join('\n'));
      }
      commands(steps);
      const good=pair();
      assert.equal(good.r.comparablePairs,1,JSON.stringify(good.r.pairs));
      // Both roles can have identical endpoint snapshots while the original
      // command tape cannot have yielded two adjacent single-step replies.
      for(const rows of [
        [steps[0],steps[1],{...steps[1],completed:0},steps[2]],
        [steps[0],{...steps[2],cmd:{op:'step',dt:1/60,count:6},completed:2}],
        [steps[0],steps[1],{...steps[2],cmd:{op:'step',dt:1/60,count:6}}],
      ]){
        commands(rows);
        const bad=pair();
        assert.equal(bad.r.comparablePairs,0);
        assert(bad.attempts.every(a=>a.reportedComplete&&!a.reportedArrival.verified&&
          !a.completed&&a.times&&a.problems.some(p=>p.startsWith('gates: foot decision window'))));
      }
      commands(steps);
      // Same build, actors and frame-zero RNG, differing only in physical
      // inventory. Later agreement must not replace either startup witness.
      const colliders=pair((live,ready,role)=>{
        live.physics.scene.static_colliders=ready.physics.scene.static_colliders=role==='pilot'?17:6;
      });
      assert.equal(colliders.r.comparablePairs,0);
      assert(colliders.r.pairs[0].reasons.includes('different scene'));
      assert(colliders.attempts.every(a=>a.completed&&a.times));
      for(const change of [
        (live,ready,role)=>{ready.physics.scene.static_colliders=role==='pilot'?17:6;},
        live=>delete live.physics.scene.static_colliders,
        (_,ready)=>delete ready.physics.scene.static_colliders,
        s=>s.pointer_ui.focused=false,s=>delete s.pointer_ui.focused,s=>s.pointer_ui.pressed=true,
        s=>s.pointer_ui.panel='map',s=>s.physics.held_source_prefix=true,
        s=>s.replay_checkpoint={input_owner:'unfocused',pending_input:false},
        s=>s.replay_checkpoint={input_owner:'scripted',pending_input:true},
        (_,s)=>s.pointer_ui.focused=false,(_,s)=>s.pointer_ui.panel='busy',
        (_,s)=>s.pointer_ui.pressed=true,(_,s)=>s.game.walker.x++,(_,s)=>s.pause_menu.scene_epoch++,
        (_,s)=>s.traffic.poses[0].id.generation++,(_,s)=>s.trams.runtime.actors.pop(),
        (_,s)=>s.crowd.state.poses.pop(),(_,s)=>s.taxi.state='Coming',
        (_,s,role)=>{if(role==='original') s.pointer_ui.focused=false;}
      ]){
        const {r,attempts}=pair(change);
        assert.equal(r.comparablePairs,0,String(change));
        assert.deepEqual(r.cohorts,[]);
        assert(attempts.every(a=>a.completed&&a.times&&a.reportedArrival.verified));
        assert(attempts.some(a=>a.problems.some(p=>p.startsWith('startup input:'))));
      }
    } finally {
      reader.mock.restore();has.mock.restore();syncBuiltinESMExports();
    }
  });

test('combined wrapper flag identifies observed tiles and layers without inferring a cause',()=>{
  const ticket={tile:[50,61],generation:75},water={ticket,error:'water upload'};
  const land={ticket,error:'land ipr_grove coverage, remaining work 505: Limit'};
  const snapshot=(tiles,layers)=>({mapped_water:{cpu:{tiles}},land_use_material:{layers}});
  const both=materialFlag(snapshot([water],[land]));
  assert.equal(both.observed,'both');
  assert.deepEqual(both.water,[{index:0,...water}]);
  assert.deepEqual(both.land,[{index:0,...land,layer:'ipr_grove'}]);
  assert.equal(materialFlag(snapshot([water],[])).observed,'water');
  assert.equal(materialFlag(snapshot([],[land])).observed,'land');
  for(const missing of [null,{},snapshot([],[]),snapshot([water],undefined),snapshot([{}],[land])]){
    const flag=materialFlag(missing);
    assert.equal(flag.observed,'unresolved');
    assert(flag.reason&&flag.waterSeen);
  }
});

test('R1213A pinandel retains failed outer verdict despite land-only trigger and zero exit',
  {skip:!process.env.SOP_R1213A},()=>{
    const dir=join(process.env.SOP_R1213A,'pinandel-1797679939872');
    const a=readAttempt({dir,pair:'unpaired',retry:0,scenario:'foot'});
    assert(a.failed&&!a.completed&&a.exitCode===0&&a.problems.includes('full journey not verified'));
    assert.equal(a.cause,unresolved);
    assert.equal(a.wallMs,78832);
    const flag=a.materialFlag;
    assert.equal(flag.observed,'land');
    assert.equal(flag.worldSteps,0);
    assert.deepEqual(flag.water,[]);
    assert.equal(flag.land.length,1);
    assert.deepEqual(flag.land[0].ticket,{tile:[50,61],generation:75});
    assert.equal(flag.land[0].layer,'ipr_grove');
    assert.match(flag.land[0].error,/stair ground preparation: Limit/);
  });

test('manual Letná fare is not a destination arrival for either role',
  {skip:!process.env.SOP_R1214A},()=>{
    const dir=join(process.env.SOP_R1214A,'letnaretry-1797682297206');
    const get=k=>JSON.parse(readFileSync(join(dir,k+'.json'),'utf8'));
    const ride=get('ride'),exit=get('exit'),walk=get('walk');
    const interactions=readFileSync(join(dir,'timeline.jsonl'),'utf8').trim().split('\n')
      .map(JSON.parse).filter(x=>x.label==='interact');
    assert.equal(interactions.at(-1).tick,ride.trams.time.world_steps);
    assert.deepEqual([ride.taxi.agent.final,ride.taxi.agent.left,ride.taxi.agent.fare],[false,null,45]);
    assert.equal(exit.taxi.note,'Zipp   45 Kč');
    assert.equal(exit.trams.time.real_frames-ride.trams.time.real_frames,12);
    assert.equal(walk.trams.time.real_frames-exit.trams.time.real_frames,120);
    assert.equal(get('last').progress.money,9955);
    // The closed receipt has no wallet journal or full continuation tape.
    // Challenge the independent, otherwise valid synthetic 45 Kč fixture
    // with each observed disqualifier. Never attach it to the live run.
    for(const role of ['original','pilot'])for(const [change,reason] of [
      [f=>Object.assign(f.p.terminal.taxi.agent,{final:ride.taxi.agent.final,left:ride.taxi.agent.left}),/final approach/],
      [f=>f.p.exit.taxi.note=exit.taxi.note,/Arrived/],
      [f=>f.commands.splice(9,0,{frames:9,cmd:{op:interactions.at(-1).label}}),/manual taxi exit/]
    ]){
      const f=taxiFixture();
      change(f);
      assert.throws(()=>journeyStages(k=>k==='bench-wallet'?f.p.history:f.p[k.slice(6)],role,
        'taxi',f.route,f.tape,f.commands,1),reason);
    }
  });

test('Letná original preboarding tapes use completed offsets, not physics before as frame index',
  {skip:!letnaRoot||!process.env.SOP_R1214A},()=>{
    const load=dir=>({...JSON.parse(readFileSync(join(dir,'partial.json'),'utf8')),
      holds:readFileSync(join(dir,'pad-holds.jsonl'),'utf8').trim().split('\n').map(JSON.parse)});
    const a=load(join(letnaRoot,'originaltaxi-1797618450676'));
    const b=load(join(process.env.SOP_R1214A,'originaltaxi-1797682458513'));
    const r=letnaCoverage(a,b);
    assert.deepEqual(r.coverage.map(x=>[x.frames,x.padHolds]),[[5469,1],[5349,2]]);
    for(const x of r.coverage)assert.deepEqual(x.offsets,[{command:46,physicsBefore:364,completedBefore:363}]);
    assert.deepEqual(a.effective[362],b.effective[362]);
    assert.deepEqual(a.effective[363],b.effective[363]);
    assert.deepEqual(r.rng,{index:1740,frame:1741,commands:[171,171],
      values:[[453616,2071138048],[453617,1054738513]]});
    assert.equal(r.controls.frame,5334);
    assert.equal(r.through,5349);
    assert.equal(r.qualification,false);
    assert.throws(()=>letnaCoverage(a,{...b,holds:b.holds.slice(1)}));
    assert.throws(()=>letnaCoverage(a,{...b,effective:b.effective.slice(0,-1)}));
    const inputs=b.inputs.slice();
    inputs[24]={...inputs[24],buttons:1};
    assert.throws(()=>letnaCoverage(a,{...b,inputs}),/unbound pad retry/);
  });

test('R1209A ledger separates focus transition from failed reload without timing credit',
  {skip:!process.env.SOP_R1209A},()=>{
    const dir=join(process.env.SOP_R1209A,'tramreloadcontrol-1797666841587');
    const report=benchmark([readAttempt({dir,pair:'failed-tram',retry:0})]);
    const [a]=report.attempts,r=report.scenarios.tram;
    assert(a.failed&&!a.completed&&!a.attribution.supported);
    assert.deepEqual([a.first.stage,a.first.tick],['reload',26197]);
    assert.deepEqual(r.pilot.failureWallMs,[1467389]);
    assert.equal(r.comparablePairs,0);
    assert.equal(r.replay.attempts,0);
    const x=a.reloadObservation;
    assert.equal(x.focus.firstUnfocused.tick,10915);
    assert.equal(x.focus.cause,'unresolved');
    assert.equal(x.finalGate.firstBlocked,'input_focused');
    assert.equal(x.observedDoorMarks.length,2);
    assert.equal(x.pairedTimings,null);
    assert(!x.continuationVerified&&!x.qualification);
  });

test('R1214A fresh west guidance cannot continue the R1195A retained east replay',
  {skip:!blockedRoot||!process.env.SOP_R1214A},()=>{
    const dir=join(process.env.SOP_R1214A,'pinandel-1797682204004');
    const read=n=>JSON.parse(readFileSync(join(dir,n+'.json'),'utf8'));
    const controlDir=join(blockedRoot,'footatomiccontrol-1797644749960');
    const failed=readAttempt({dir:join(blockedRoot,'footatomicreplay-1797644857442'),
      controlDir,pair:'blocked',retry:0});
    const {retained,diagnosticQuery}=failed.replayProof.obstruction;
    const w=read('courier-pin-walk-summary').courier_walk;
    const path=read('path2'),initial=read('path0');
    assert.equal(digest(path),w.records[2].sha256);
    assert.deepEqual(initial.goal,path.goal);
    assert.deepEqual(initial.points[0],retained.first);
    assert.deepEqual([initial.revision,path.revision],[36,40]);
    assert.notEqual(digest(initial),retained.digest);
    assert.notEqual(digest(path.points),diagnosticQuery.geometry);
    const rows=readFileSync(join(dir,'timeline.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
    const query=rows.filter(x=>x.label==='walk_route')[2];
    assert.equal(query.tick,337);
    assert.deepEqual(query.position,[path.from.x,path.from.y]);
    assert(path.points[0][0]<path.from.x&&rows.find(x=>x.tick===338&&x.label==='step').position[0]<path.from.x);
    assert.equal(read('courier-pin-ordinary-foot-arrival').satnav.last_arrival,'picked');
    const fresh=readAttempt({dir,controlDir,pair:'blocked',runner:'original',scenario:'foot',retry:0});
    const ledger=benchmark([failed,fresh]).scenarios.foot;
    assert.equal(ledger.comparablePairs,0);
    assert.equal(ledger.replay.continuationsVerified,0);
    assert.equal(ledger.original.verifiedJourneys,0);
  });

test('R1218A original diagnostic kerb labels retain Coming and wall cost only',
  {skip:!process.env.SOP_R1218A},()=>{
    const dirs=['smeckyjam-1797688837200','smeckylimit-1797688329349'];
    const attempts=dirs.map(name=>readAttempt({dir:join(process.env.SOP_R1218A,name),
      runner:'original',scenario:'taxi',pair:name,retry:0}));
    const report=benchmark(attempts),ledger=report.scenarios.taxi;
    assert.deepEqual(ledger.original.failureWallMs,[190533,182608]);
    assert.equal(ledger.original.totalWallMs,373141);
    assert.equal(ledger.original.failuresWithFirstTick,2);
    assert.equal(ledger.original.attributedFailures,0);
    assert.equal(ledger.comparablePairs,0);
    assert.deepEqual(ledger.cohorts,[]);
    for(const [i,a] of report.attempts.entries()){
      assert(a.failed&&!a.completed&&!a.reportedComplete&&a.problems.includes('missing runner receipt'));
      assert(!a.observedResult&&!a.reportedSettlement&&!a.times);
      assert.match(a.first.message,/AssertionError/);
      assert.deepEqual([a.first.stage,a.first.tick,a.first.actual,a.first.expected],['pickup',11033,'Coming','Waiting']);
      const p=a.pickupObservation;
      assert.deepEqual([p.calledTick,p.samples,p.id,p.destination,p.money],[233,180,{generation:2,slot:58},null,10000]);
      assert.equal(p.left,[17.15163585103743,23.1528123760365][i]);
      assert(p.diagnosticOnly&&!p.gateExercised&&p.cause===unresolved);
    }
  });

test('pilot pickup deadline keeps its own failed cost outside paid timing cohorts',()=>{
  const attempt=run('pilot','deadline',0,{...fail,cause:unresolved,
    first:{stage:'pickup',tick:11033,actual:'Coming',expected:'Waiting'},
    observedResult:null,reportedSettlement:null,signature:null,controlsSignature:null});
  const ledger=group([run('original','deadline'),attempt]);
  assert.deepEqual(ledger.pilot.failureWallMs,[attempt.wallMs]);
  assert.equal(ledger.pilot.verifiedJourneys,0);
  assert.equal(ledger.pilot.failuresWithFirstTick,1);
  assert.equal(ledger.comparablePairs,0);
  assert.deepEqual(ledger.cohorts,[]);
});

test('closed startup diagnostics retain outer costs and first rejection without runner credit',
  {skip:!process.env.SOP_R1223A||!process.env.SOP_R1224A},()=>{
    const probe=readAttempt({dir:join(process.env.SOP_R1223A,'eastprobe-1797706284559')});
    const hud=readAttempt({dir:join(process.env.SOP_R1224A,'plathud-1797707786700')});
    for(const [a,wall] of [[probe,103199],[hud,51231]]){
      assert(a.failed&&!a.completed&&!a.reportedComplete&&a.problems.includes('missing runner receipt'));
      assert.equal(a.wallMs,wall);
      assert.equal(a.runner,undefined);
      assert.equal(a.times,undefined);
      assert.equal(a.first.stage,'startup');
      assert.equal(a.first.tick,0);
      assert.equal(a.first.clock,133200);
      assert.equal(a.cause,unresolved);
      assert.equal(a.startupObservation.gateExercised,false);
      assert.throws(()=>benchmark([{...a,pair:'excluded',retry:0,scenario:'foot'}]),assert.AssertionError);
    }
    assert.deepEqual(probe.startupObservation.publication,{published:809,target:1024,ready:false});
    assert.match(probe.first.message,/timed out/);
    assert.equal(hud.startupObservation.publication,null);
    assert.match(hud.first.message,/Charles canonical topology checksum$/);
    assert.match(hud.startupObservation.wrapper,/ECONNREFUSED/);
  });

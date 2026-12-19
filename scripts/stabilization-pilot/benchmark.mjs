// Offline only. Read finished receipts without changing either runner.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { resolve, join, dirname } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual as same } from 'node:util';
import { digest, source, map, classes, unresolved, checkArrival, checkReload, boarding } from './oracle.mjs';
import { insidePickedRadius } from './foot-checkpoint.mjs';
import { riding, settlement } from './journeys.mjs';
import { initialProjection } from './session.mjs';
import { observeTramShift } from '../rust-tram-shift-check.mjs';
import { verifySession, replayState, compareCheckpoint } from '../rust-replay-checkpoint.mjs';

const read=file=>JSON.parse(readFileSync(file,'utf8'));
const lines=file=>readFileSync(file,'utf8').trim().split(/\r?\n/).filter(Boolean).map(JSON.parse);
const scenarios=['taxi','tram','foot'];
const runners=['original','pilot'];
const sha=x=>typeof x==='string' && /^[a-f0-9]{64}$/.test(x);
const ms=x=>Number.isFinite(x)&&x>=0;
const canonical=x=>Array.isArray(x)?x.map(canonical):x && typeof x==='object'?
  Object.fromEntries(Object.keys(x).sort().map(k=>[k,canonical(x[k])])):x;
const fingerprint=x=>digest(canonical(x));
const sum=times=>times.every(ms)?times.reduce((a,b)=>a+b,0):null;
const fields=(a,b)=>[...new Set([...Object.keys(a),...Object.keys(b)])].filter(k=>!same(a[k],b[k]));
export function spread(values) {
  if(!values.length) return null;
  const s=[...values].sort((a,b)=>a-b), mid=Math.floor(s.length/2);
  return {n:s.length,min:s[0],median:(s[mid]+s[Math.floor((s.length-1)/2)])/2,max:s.at(-1)};
}

// ce295e034 satnav.ts tests the new position against the retained line,
// then clears it. Never take station, length or reached from walk_route.
function footDecision({selected,walking,previous,arrival},route,tape) {
  assert(previous,'missing previous live foot step');
  const pin={name:route.name,point:route.point},n=previous.satnav,event=arrival.satnav;
  const xy=s=>[s.game.walker.x,s.game.walker.y];
  const distance=s=>Math.hypot(s.game.walker.x-pin.point[0],s.game.walker.y-pin.point[1]);
  const epoch=selected.pause_menu.scene_epoch,tick=arrival.trams.time.world_steps;
  assert(Number.isSafeInteger(epoch)&&epoch>0&&Number.isSafeInteger(tick)&&tick>=2);
  assert(selected.satnav.arrivals===walking.satnav.arrivals&&Number.isSafeInteger(n.arrivals)&&
    n.arrivals>=0&&n.arrivals===walking.satnav.arrivals,'different arrival counter');
  assert.deepEqual(n.goal,pin);
  assert.deepEqual(n.target,{...pin,job:false});
  assert(n.shown===true&&n.walking_search===false&&n.nearest_path===false&&
    Number.isSafeInteger(n.plans)&&n.plans>=walking.satnav.plans&&n.plans===event.plans&&
    Number.isSafeInteger(n.revision)&&n.revision===event.revision&&
    Number.isFinite(n.pin_distance)&&Math.abs(distance(previous)-n.pin_distance)<1e-8,
    'missing or changed live walking line');
  assert(walking.pause_menu.scene_epoch===epoch&&walking.trams.time.world_steps<tick-1&&
    selected.trams.time.world_steps<=walking.trams.time.world_steps,'different or unordered walking start');
  const frames=[];
  for(const [s,t] of [[previous,tick-1],[arrival,tick]]) {
    const time=s.trams.time,b=s.batch,r=s.random_streams.session;
    assert(s.pause_menu.scene_epoch===epoch&&s.physics.scene.epoch===epoch&&s.physics.scene.steps===t&&
      s.navigation.revision===n.revision&&time.world_steps===t&&time.real_frames===t&&time.pending===null&&
      b?.completed===1&&b.requested===1&&b.reason==='complete'&&b.dt===1/60&&!s.error,
      'not consecutive settled foot steps');
    assert(s.game.driving===false&&s.game.paused===false&&s.game.boarding.play===null&&
      s.game.walker.flight===null&&xy(s).every(Number.isFinite)&&s.satnav.walking===true&&
      s.satnav.driving===false&&s.satnav.hold===null,'lost pedestrian control');
    verifySession(r);
    const frame=b.controls_draws_state?.[0];
    assert(frame?.[0]&&typeof frame[0]==='object'&&same(b.controls_draws_state,[[frame[0],r.draws,r.state]]),
      'missing arrival control or RNG');
    if(tape) assert(tape.length===tick&&same(tape[t-1],frame),'arrival detached from effective tape');
    frames.push(frame);
  }
  assert(Math.abs(arrival.progress.clock-previous.progress.clock-1/60)<1e-8&&
    frames[1][1]>=frames[0][1],'discontinuous arrival clock or RNG');
  const probe=arrival.batch.post_tick_foot_probes;
  assert(same(probe?.from,xy(previous))&&same(probe?.to,xy(arrival)),'detached arrival positions');
  assert(event.target===null&&event.nearest_path!==true&&
    (event.arrival_notice===null||event.arrival_notice?.arrival==='picked'),'missing cleared picked event');
  const metres=distance(arrival);
  assert(insidePickedRadius(metres,n),'outside live walking arrival predicate');
  return {epoch,tick,revision:n.revision,plans:n.plans,station:n.station,length:n.length,reached:n.reached,
    metres,from:xy(previous),to:xy(arrival),clock:arrival.progress.clock,frames:fingerprint(frames)};
}

// taxiFrame in an L2 checkpoint samples a batch, which can span many
// frames. For performance credit require the actual wallet changes since
// the previous frame, including writes during holds and within one frame.
// A roll-up of the net change cannot prove a single transaction.
const taxiStages=['called','kerb','approach','seated','choice','terminal','exit','walk'];
function paymentHistory(p,id,balance,paid,tape,commands) {
  const {terminal,exit,walk,history}=p;
  assert(Array.isArray(history)&&history.length,'missing continuous taxi wallet history');
  const frame=s=>s.trams.time.real_frames;
  const epoch=terminal.pause_menu.scene_epoch,stop=frame(exit),last=frame(walk);
  assert(Number.isSafeInteger(epoch)&&epoch>0&&Number.isFinite(balance)&&paid>0&&paid<balance&&
    Number.isSafeInteger(id.slot)&&Number.isSafeInteger(id.generation),'invalid cab or exhausted wallet');
  assert(history.length===last&&tape?.length===last,'incomplete taxi history or effective tape');
  assert(frame(terminal)+1===stop&&terminal.trams.time.world_steps+1===exit.trams.time.world_steps&&
    Math.abs(exit.progress.clock-terminal.progress.clock-1/60)<1e-8&&
    Number.isFinite(terminal.taxi.scale)&&terminal.taxi.scale>0&&Number.isFinite(terminal.taxi.agent.left)&&
    exit.batch?.requested===1&&exit.batch.completed===1&&exit.batch.reason==='complete'&&exit.batch.dt===1/60,
    'missing adjacent taxi settlement');
  const command=commands.findIndex(x=>x.frames===stop&&x.completed===1);
  const a=commands[command-1],b=commands[command];
  assert(a?.frames===stop-1&&a.completed>0&&a.cmd.op==='step'&&a.epoch===epoch&&a.tick===terminal.trams.time.world_steps&&
    b.epoch===epoch&&b.tick===exit.trams.time.world_steps&&b.cmd.op==='step'&&b.cmd.count===1&&
    b.cmd.dt===1/60&&same(b.cmd.input,{}),'interrupted or manual taxi exit');
  assert.deepEqual(exit.batch.controls_draws_state,[tape[stop-1]],'unbound exit controls');
  let prior=0;
  for(const name of taxiStages) {
    const s=p[name],n=frame(s),row=history[n-1];
    assert(Number.isSafeInteger(n)&&n>=prior&&n>0&&s.pause_menu.scene_epoch===epoch&&
      s.trams.time.pending===null&&row?.tick===s.trams.time.world_steps&&s.progress.money===row.money&&
      same(s.random_streams.session,row.rng)&&s.taxi.state===row.phase&&s.taxi.destination===row.destination&&
      s.taxi.metres===row.metres&&same(s.taxi.agent?.id??null,row.id),'detached taxi stage '+name);
    prior=n;
  }
  let phase=0,chosen=false,metres=0,tick=0,draws=0;
  for(const [i,row] of history.entries()){
    const n=i+1,off=n>=stop;
    assert(row.frame===n&&row.epoch===epoch&&Number.isSafeInteger(row.tick)&&row.tick>tick&&
      row.rng.draws>=draws&&same([row.rng.draws,row.rng.state],tape[i].slice(1)),'taxi frame or RNG gap at '+n);
    verifySession(row.rng);
    tick=row.tick;draws=row.rng.draws;
    assert(row.money===(off?balance-paid:balance)&&
      same(row.changes,n===stop?[{kind:'taxi',delta:-paid}]:[]),'wrong taxi transaction history at '+n);
    // Loss, cancellation and rebooking break the journey even at equal net cost.
    const next=off?(row.phase==='Off'?5:-1):['Off','Menu','Coming','Waiting','Riding'].indexOf(row.phase);
    assert(next>=phase&&same(row.id,next>=2&&next<=4?id:null),'cab loss or early exit at '+n);
    phase=next;
    if(phase===4){
      if(row.destination===0) chosen=true;
      assert(row.destination===(chosen?0:null)&&Number.isFinite(row.metres)&&row.metres>=metres,
        'changed destination or reset meter at '+n);
      metres=row.metres;
    }else assert(row.destination===null,'destination outside ride at '+n);
  }
  return {epoch,frame:stop,tick:exit.trams.time.world_steps,through:last,balance,history:digest(history)};
}

// Ordinary benchmark evidence. No L2 startup barriers, replay marks or
// renderer publication counters are required for an observed service.
export function tramStages(get,runner) {
  const p=Object.fromEntries(['driver','active','saved','reloaded'].map(k=>[k,get('bench-'+k)]));
  const boardable=get('bench-boardable',true);
  if(boardable===undefined) {
    // Older pilot filenames predate the two extra door marks. Read the
    // old closed waves for reporting only, never infer an open wave.
    p.stops=Array.from({length:5},(_,i)=>get(runner==='pilot'?
      'trial/'+(i+5)+'-tram-shift-stop-'+(i+1):'tram-shift-stop-'+(i+1)));
    return p;
  }
  const waves=kind=>Array.from({length:5},(_,i)=>get('bench-'+kind+'-'+(i+1)));
  return {...p,boardable,passenger:get('bench-passenger'),open:waves('open'),stops:waves('stop'),
    confirming:get('bench-confirming')};
}

function serviceProof(p,route,tape,commands) {
  const {boardable,passenger,driver,active,open,stops,saved,confirming,reloaded}=p;
  assert(boardable&&passenger&&open?.length===5&&confirming,'missing T15 takeover, door or load evidence');
  const id=boardable.trams.boardable,epoch=boardable.pause_menu.scene_epoch;
  const tick=s=>s.trams.time.world_steps;
  const baseline=passenger.trams.runtime.takeovers;
  assert(Number.isSafeInteger(id)&&id>=0&&Number.isSafeInteger(epoch)&&epoch>0&&
    Number.isSafeInteger(baseline)&&baseline>=0&&Number.isSafeInteger(route.line)&&route.line>=0,
    'missing T15 identity');
  const line=boardable.trams.runtime.lines[route.line];
  assert(line?.ref&&line.from&&line.to&&line.halts>0,'missing T15 service');
  function owned(s,role) {
    const t=s.trams.time,r=s.trams.runtime,m=s.taxi_mission.runtime;
    const actors=r.actors.filter(a=>a.id===id),manual=role==='driver';
    assert(s.pause_menu.scene_epoch===epoch&&r.epoch===epoch&&t.pending===null&&
      t.world_steps===t.real_frames&&Number.isSafeInteger(t.world_steps)&&t.world_steps>0&&
      actors.length===1&&actors[0].kind==='t15'&&actors[0].line===route.line&&
      same(r.lines[route.line],line)&&r.fault===null&&r.vehicle===(role==='waiting'?null:id)&&
      r.driving===manual&&r.takeovers===baseline+Number(manual)&&
      (manual?r.manual?.track_nodes>0&&Array.isArray(r.manual.options):r.manual===null)&&
      actors[0].rider===(role!=='waiting'),'different T15 driver or service');
    const rng=s.random_streams.session;
    verifySession(rng);
    assert(same(tape[t.real_frames-1]?.slice(1),[rng.draws,rng.state]),'tram sample detached from tape');
    // The immediate driver reply precedes the next mission host update.
    if(manual&&s!==driver) assert(s.taxi_mission.ready&&m.fault===null&&m.tram_vehicle===id,'wrong mission tram');
  }
  owned(boardable,'waiting');owned(passenger,'passenger');owned(driver,'driver');owned(active,'driver');
  const find=(op,key)=>commands.flatMap((x,i)=>x.cmd.op===op&&(!key||(x.cmd.key??x.cmd.action)===key)?[i]:[]);
  const at=(i,t)=>commands[i]?.tick===t&&commands[i].frames===t&&commands[i].epoch===epoch;
  const completed=new Map();
  for(const [i,x] of commands.entries()) if(x.completed>0) {
    assert(x.cmd.op==='step'&&x.cmd.dt===1/60&&x.completed<=x.cmd.count&&at(i,x.tick)&&
      !completed.has(x.tick),'ambiguous tram input');
    completed.set(x.tick,i);
  }
  const board=find('interact').filter(i=>at(i,tick(boardable))),take=find('tram','takeover'),doors=find('tram','doors');
  assert(board.length===1&&take.length===1&&completed.get(tick(boardable))<board[0]&&
    completed.get(tick(passenger))>board[0]&&completed.get(tick(passenger))<take[0]&&board[0]<take[0]&&tick(boardable)<tick(passenger)&&
    at(take[0],tick(passenger))&&tick(passenger)<=tick(driver)&&tick(driver)<=tick(active)&&
    find('mission','job').some(i=>i>take[0]&&i<doors[0]&&commands[i].tick>=tick(driver)&&
      commands[i].tick<=tick(active)),'missing passenger takeover or shift input');
  assert(doors.length===5&&stops.length===5,'five manual door commands required');
  const mission=active.taxi_mission.runtime;
  assert(Number.isSafeInteger(mission.run)&&mission.run>0&&mission.tram_shift.open===false&&mission.pay===0);
  let previous=active;
  for(const [i,close] of stops.entries()) {
    const start=open[i],d=doors[i],cmd=commands[d],m=start.taxi_mission.runtime;
    owned(start,'driver');owned(close,'driver');
    assert(completed.get(tick(start))>d&&completed.get(tick(close))>completed.get(tick(start))&&
      (i===4||completed.get(tick(close))<doors[i+1])&&at(d,cmd.tick)&&tick(previous)<=cmd.tick&&cmd.tick<tick(start)&&tick(start)<tick(close)&&
      (i===0||commands.slice(doors[i-1]+1,d).some(x=>x.cmd.op==='step'&&x.completed>0&&
        x.frames-x.completed>=tick(previous)&&x.cmd.input?.throttle===1&&
        tape.slice(x.frames-x.completed,x.frames).some(row=>row[0].throttle===1))),
      'missing manual approach or misordered door command');
    const a=start.trams.runtime.passengers,b=close.trams.runtime.passengers,c=close.taxi_mission.runtime;
    assert(a.doors===true&&b.doors===false&&a.at===route.stops[i]&&b.at===a.at&&
      b.pending===false&&b.open_capacity_wait===null&&m.id==='tram'&&m.state==='on'&&
      m.run===mission.run&&m.tram_shift?.open===true&&m.tram_shift.served===i&&
      m.pay===previous.taxi_mission.runtime.pay&&start.progress.money===active.progress.money&&
      same(m.progress,mission.progress),'unverified open wave or early payout');
    if(i<4) assert(c.state==='on'&&c.tram_shift?.open===false&&c.tram_shift.served===i+1&&
      same(c.progress,mission.progress),'wrong shift on door close');
    previous=close;
  }
  const done=stops[4],counters=done.taxi_mission.runtime.progress;
  const saves=find('save'),loads=find('saved_games','activate'),slot='hand:2';
  assert(saves.length===1&&commands[saves[0]].cmd.slot===slot&&saves[0]>doors[4]&&
    completed.get(tick(done))<saves[0]&&
    loads.length===2&&loads[0]>saves[0]&&loads.every(i=>at(i,tick(saved)))&&
    find('pause_menu','activate').some(i=>i>saves[0]&&i<loads[0]),'missing save or confirmed load commands');
  assert(Number.isSafeInteger(done.save.completed)&&Number.isSafeInteger(saved.save.completed)&&
    tick(saved)===tick(done)&&Number.isFinite(done.progress.clock)&&saved.progress.clock===done.progress.clock&&
    saved.pause_menu.scene_epoch===epoch&&confirming.pause_menu.scene_epoch===epoch&&
    tick(confirming)===tick(saved)&&confirming.saved_games.state.selected_slot===slot&&
    confirming.saved_games.state.confirming===true&&confirming.restoring===false,'wrong saved slot or confirmation');
  assert(tape.length===tick(saved)&&reloaded.trams.time.real_frames===tape.length&&
    reloaded.trams.time.pending===null&&reloaded.save.busy===false&&reloaded.ground_ready===true&&
    reloaded.restoring===false&&reloaded.trams.runtime.vehicle===null&&reloaded.trams.runtime.manual===null&&
    reloaded.trams.runtime.epoch===epoch+1,'unsettled reload');
  for(const s of [saved,reloaded]) assert.deepEqual(s.taxi_mission.runtime.progress,counters,'different saved totals');
  return {epoch,id,line,run:mission.run,takeover:tick(passenger),closed:stops.map(tick),through:tape.length};
}

// A success flag alone cannot establish equal endpoints. Recheck the relevant
// assertions against the retained status samples or their verbatim projections.
export function checkJourney(kind,p,route,tape,commands) {
  assert(p && route,'missing journey evidence');
  if(kind==='taxi') {
    const {called,kerb,approach,seated,choice,terminal,exit,walk}=p;
    assert(['Coming','Waiting'].includes(called.taxi.state));
    assert.equal(called.taxi.agent.firm,'Zipp');
    assert.deepEqual(called.taxi.agent.id,kerb.taxi.agent.id);
    assert.equal(called.progress.money,kerb.progress.money);
    assert(typeof route.pickupEdge==='string' && Number.isFinite(route.pickupStation));
    const id=kerb.taxi.agent.id, wallet=kerb.progress.money;
    assert.equal(kerb.taxi.state,'Waiting');
    assert.equal(kerb.taxi.agent.stop_edge,route.pickupEdge);
    assert.equal(kerb.taxi.agent.stop_station,route.pickupStation);
    boarding(approach);
    assert.deepEqual(approach.taxi.agent.id,id);
    riding(seated,id,wallet,null);
    assert(Number.isInteger(route.destination)&&route.destination===0);
    riding(choice,id,wallet,route.destination);
    riding(terminal,id,wallet,route.destination);
    const paid=settlement(terminal,exit,wallet);
    assert.equal(walk.taxi.state,'Off');
    assert.equal(walk.progress.money,wallet-paid);
    assert(!walk.game.driving && !walk.game.boarding.play);
    assert(walk.trams.time.real_frames>=exit.trams.time.real_frames+120);
    return {id,paid,destination:route.destination,payment:paymentHistory(p,id,wallet,paid,tape,commands)};
  }
  if(kind==='tram') {
    const {driver,active,stops,saved,reloaded}=p;
    const r=driver.trams.runtime,m=active.taxi_mission.runtime;
    assert(r.driving && r.actors.some(a=>a.id===r.vehicle && a.kind==='t15'));
    assert.equal(m.tram_vehicle,r.vehicle);
    assert.equal(m.id,'tram');
    assert.equal(m.state,'on');
    assert.equal(m.tram_shift.served,0);
    const v=m.progress;
    const state={run:m.run,paid:0,stops:[],before:{money:active.progress.money,
      earned:v.earned,done:v.tram_done,taxi_done:v.done,failed:v.failed,standing:active.taxi_mission.progress}};
    assert.equal(stops.length,5);
    for(const [i,s] of stops.entries()) {
      assert(s.trams.runtime.driving && s.trams.runtime.vehicle===r.vehicle);
      assert.equal(observeTramShift(state,s),i===4);
      assert.equal(state.stops.length,i+1);
    }
    assert.deepEqual(state.stops.map(x=>x.name),route.stops);
    assert(!saved.save.busy && saved.save.completed>stops[4].save.completed);
    assert.equal(saved.save.last_slot,'hand:2');
    assert.equal(saved.progress.money,stops[4].progress.money);
    const counters=stops[4].taxi_mission.runtime.progress;
    checkReload(reloaded,{epoch:saved.pause_menu.scene_epoch,clock:saved.progress.clock,
      money:saved.progress.money,counters});
    const service=serviceProof(p,route,tape,commands);
    return {stops:state.stops.map(({name,on,off})=>({name,on,off})),paid:state.paid,service};
  }
  assert.equal(kind,'foot');
  const {selected,walking,arrival}=p;
  assert(route.point?.length===2 && route.point.every(Number.isFinite) && route.name);
  assert.deepEqual(selected.navigation_map.selected.point,route.point);
  assert.equal(selected.navigation_map.selected.name,route.name);
  assert.equal(walking.satnav.goal.name,route.name);
  assert.deepEqual(walking.satnav.goal.point,route.point);
  assert(walking.satnav.walking && walking.satnav.shown && !walking.satnav.hold);
  assert(!walking.game.driving && walking.satnav.plans>selected.satnav.plans);
  assert(Math.hypot(walking.game.walker.x-route.point[0],walking.game.walker.y-route.point[1])>7);
  checkArrival(arrival,route.point,walking.satnav.arrivals);
  return {goal:route.point,arrivals:arrival.satnav.arrivals,decision:footDecision(p,route,tape)};
}

function normalizeTrace(rows) {
  return rows.map((row,i)=>{
    const [controls,draws,state]=Array.isArray(row)?row:[row.controls,row.rng?.draws,row.rng?.state];
    assert(controls && typeof controls==='object');
    if(!Array.isArray(row)) {assert.equal(row.index,i);assert.equal(row.rng.seed,11);}
    verifySession({draws,state,seed:11});
    return [controls,draws,state];
  });
}
function launchArgs(args) {
  // Profile content is independently matched. Only private directory and
  // ephemeral port values differ by design.
  return args.map((s,i)=>['--save-dir','--test-port'].includes(args[i-1])?'[private]':s);
}

export function readAttempt(spec,base='.') {
  const dir=realpathSync(resolve(base,spec.dir));
  const file=name=>join(dir,name);
  const optional=name=>existsSync(file(name))?read(file(name)):null;
  const outer=read(file('result.json'));
  const pilot=optional('trial/result.json'),original=optional('comparison.json');
  assert(!(pilot&&original),'ambiguous runner receipts');
  const r=pilot??original??{},c=r.config??{};
  const owner=optional('owner.json'),launch=optional('beta-launch.json');
  const runner=pilot?'pilot':original?'original':spec.runner;
  const scenario=c.pilot??spec.scenario;
  const evidence=spec.evidence?read(resolve(base,spec.evidence)):{};
  const problems=[];
  const attempt={dir,pair:spec.pair,retry:spec.retry,runner,scenario,level:c.level,
    mode:c.replay?'replay':'uninterrupted',problems,
    wallMs:outer.elapsed??null,runnerMetrics:r.metrics??null,
    setupToReadyMs:optional('setupTime.json')?.elapsed??(original?.metrics?.setup_ms??null),
    completed:false,reportedComplete:r.completed===true,
    failed:!!outer.error||!!r.failure||r.completed===false||outer.exit?.code!==0||outer.waterSeen===true,
    first:r.firstDivergence??outer.error?.split('\n')[0]??null,
    outcome:evidence.outcome??r.outcome??unresolved,cause:evidence.cause??r.cause??unresolved,
    runnerLabels:{outcome:r.outcome??null,cause:r.cause??null},
    review:evidence.review??r.review??null,stages:evidence.stages??[],exitCode:outer.exit?.code??null};
  function inspect(label,fn) {
    try {return fn();} catch(err) {problems.push(label+': '+err.message.split('\n')[0].slice(0,160));return null;}
  }
  if(!r.config) problems.push('missing runner receipt');
  if(typeof c.replay!=='boolean') problems.push('unknown replay mode');
  if(c.variant && c.variant!=='journey') problems.push('adverse variant is not a full journey');
  if(!classes.includes(attempt.outcome)||!(attempt.cause===null||classes.includes(attempt.cause)))
    problems.push('invalid outcome/cause classification');
  if(!ms(attempt.wallMs)) problems.push('missing outer elapsed');
  const live=optional(pilot?'trial/0-initial.json':'live.json');
  const initial=inspect('initial',()=>{
    assert(live && r.initial,'missing full initial status');
    assert(live.physics.r2_ready && live.physics.r2_requested);
    const p=initialProjection(live);
    for(const k of Object.keys(r.initial)) assert.deepEqual(p[k],r.initial[k],k+' inconsistent with observed start');
    assert.equal(p.clock,c.clock);assert.equal(p.build.commit,c.build);
    assert.equal(p.seeded.session.seed,c.seed);
    return p;
  });
  const scene=inspect('scene',()=>fingerprint(replayState(live)));
  const args=inspect('launch',()=>{
    assert(owner && sha(owner.digest) && launch?.digest===owner.digest,'missing frozen binary digest');
    assert(c.map===map && launch.map.includes(map) && launch.source.startsWith(source));
    assert(c.source===source && c.runner===runner && c.seed===11 && c.ordinaryStart===true && c.isolatedProfile===true);
    assert(c.start!=null && c.environment && c.profile && c.actors);
    assert(['L1','L2','L3','L4'].includes(c.level));
    assert(Array.isArray(c.suppressed) && (c.level==='L1'||!c.suppressed.length));
    assert(owner.args.includes('--test-replay-trace'));
    return launchArgs(owner.args);
  });
  const protocol=evidence.protocol??{};
  for(const key of ['mapSha256','profileSha256','machineSha256','instrumentationSha256',
    'deadlinesSha256','criteriaSha256','timingSha256','initialActorsSha256'])
    if(!sha(protocol[key])) problems.push('missing '+key);
  if(!protocol.route || !Object.keys(protocol.route).length) problems.push('missing measured route');
  attempt.conditions={binary:owner?.digest,source:launch?.source,launch:args,initial,scene,
    level:c.level,scenario,start:c.start,environment:c.environment,suppressed:c.suppressed,protocol};
  const timing=evidence.timing;
  if(timing && ms(timing.readyMs)&&ms(timing.doneMs)&&timing.readyMs<timing.doneMs&&timing.doneMs<=outer.elapsed)
    attempt.times={setup:timing.readyMs,journey:timing.doneMs-timing.readyMs,wall:outer.elapsed};
  else problems.push('missing or inconsistent common timing boundaries');
  const tape=inspect('controls',()=>{
    const rows=evidence.trace?lines(resolve(base,evidence.trace)):
      pilot?lines(file('trial/effective.jsonl')):read(file('partial.json')).effective;
    return normalizeTrace(rows);
  });
  attempt.observedFrames=tape?.length??null;
  if(!tape?.length || tape.length!==evidence.completedFrames || evidence.fullTrace!==true || r.gaps?.length ||
      (pilot && tape.length!==r.metrics?.completedSteps))
    problems.push('incomplete effective control coverage');
  if(c.replay) {
    attempt.replayValidated=!!inspect('checkpoint replay',()=>{
      const v=evidence.replay;
      assert(v?.uninterrupted && v.uninterrupted.config.replay===false && v.current);
      assert(r.prefixCheckedThrough===v.current.name && c.level==='L2');
      assert(!r.gaps?.length && !v.uninterrupted.gaps?.length);
      assert(r.traceVersion && r.traceVersion===v.uninterrupted.traceVersion);
      assert(v.current.groups && Object.keys(v.current.groups).length && sha(v.current.inputs) && sha(v.current.effective));
      assert.deepEqual(v.uninterrupted.conditions,r.conditions);
      assert.deepEqual(v.uninterrupted.initial,r.initial);
      const ref=v.uninterrupted.marks.find(m=>m.name===v.current.name);
      compareCheckpoint(v.current,ref);
      assert.deepEqual(v.current,r.marks.find(m=>m.name===v.current.name));
      return true;
    });
  }
  if(r.completed && !outer.error && outer.exit?.code===0 && outer.exit.signal==null &&
    outer.waterSeen===false && !r.failure && !r.receipt?.variant && r.journeyExercised!==false) {
    if(scenario==='foot') {
      const n=evidence.journey?.arrival?.satnav;
      attempt.reportedArrival={event:n?.last_arrival??null,count:n?.arrivals??null,verified:false};
    }
    if(scenario==='taxi'){
      const {called,exit,walk}=evidence.journey??{};
      attempt.reportedSettlement={note:exit?.taxi?.note??null,before:called?.progress?.money??null,
        after:exit?.progress?.money??null,walk:walk?.progress?.money??null,verified:false};
    }
    if(scenario==='tram'){
      const {stops,active,saved,reloaded}=evidence.journey??{};
      attempt.reportedShift={stops:stops?.map(s=>s.trams.runtime.passengers.at)??null,
        before:active?.progress.money??null,saved:saved?.progress.money??null,
        reloaded:reloaded?.progress.money??null,verified:false};
    }
    const proof=inspect('gates',()=>{
      const journey=evidence.journey;
      let result;
      if(scenario==='taxi'){
        const history=optional('bench-wallet.json');
        const commands=history?lines(file('actual-commands.jsonl')):null;
        result=checkJourney(scenario,{...journey,history},protocol.route,tape,commands);
        assert(live?.trams.time.real_frames===0&&live.trams.time.world_steps===0&&
          live.pause_menu.scene_epoch===result.payment.epoch&&live.progress.money===result.payment.balance&&
          live.taxi.state==='Off','unbound initial wallet');
        for(const key of taxiStages)
          assert(same(journey[key],optional('bench-'+key+'.json')),'different or missing bench-'+key);
        assert(same(tape,normalizeTrace(lines(file('actual-controls.jsonl')))),'foreign taxi controls');
        attempt.reportedSettlement.verified=true;
      }else if(scenario==='tram'){
        const commands=journey?.boardable?lines(file('actual-commands.jsonl')):null;
        result=checkJourney(scenario,journey,protocol.route,tape,commands);
        const local=tramStages((name,optionalFile)=>optionalFile?optional(name+'.json')??undefined:
          read(file(name+'.json')),runner);
        assert(same(journey,local),'foreign tram samples');
        assert(live?.pause_menu.scene_epoch===result.service.epoch&&live.trams.time.real_frames===0&&
          live.trams.runtime.driving===false&&live.trams.runtime.vehicle===null,'unbound service start');
        assert(same(tape,normalizeTrace(lines(file('actual-controls.jsonl')))),'foreign tram controls');
        attempt.reportedShift.verified=true;
      }else result=checkJourney(scenario,journey,protocol.route,tape);
      if(scenario==='foot') {
        assert(tape?.length&&live?.trams.time.real_frames===0&&live.trams.time.world_steps===0&&
          live.pause_menu.scene_epoch===result.decision.epoch,'unbound arrival tape or start');
        if(evidence.trace) assert.equal(realpathSync(resolve(base,evidence.trace)),
          realpathSync(file('actual-controls.jsonl')),'foreign foot control tape');
        // Prevent a valid sidecar from supplying another launch's transition.
        for(const key of ['selected','walking','previous','arrival'])
          assert(same(journey[key],optional('bench-'+key+'.json')),'different or missing bench-'+key);
        attempt.reportedArrival.verified=true;
      }
      return result;
    });
    attempt.completed=!!proof;
    if(proof&&tape?.length) {
      attempt.signature=fingerprint({proof,tape});
      attempt.controlsSignature=fingerprint(tape.map(row=>row[0]));
    }
    if(proof) attempt.observedResult=proof;
  }
  if(!attempt.completed) problems.push('full journey not verified');
  if(!attempt.first && !attempt.completed) attempt.exclusion=problems[0];
  return attempt;
}

function timingEligible(a) {
  if(a.scenario==='tram') return a.reportedShift?.verified===true&&a.level!=='L2'&&
    a.conditions.level!=='L2'&&a.observedResult?.service?.through===a.observedFrames&&a.observedFrames>0;
  if(a.scenario!=='taxi') return true;
  const payment=a.observedResult?.payment;
  return a.level!=='L2'&&a.conditions.level!=='L2'&&a.reportedSettlement?.verified===true&&
    sha(payment?.history)&&payment.through===a.observedFrames&&payment.through>=payment.frame+120;
}

// A runner's classification is an observation to retain, not a causal
// finding. Bind a confirmed review to the runner's first recorded mismatch.
// A normal outcome (e.g. free exit after a crash) does not explain the impact.
function attribution(a) {
  const {first:f,review:r,cause}=a;
  const text=x=>typeof x==='string'&&x.trim().length>0;
  const tick=x=>Number.isSafeInteger(x)&&x>=0;
  const gaps=[];
  if(!classes.includes(cause)||cause===unresolved) gaps.push('no classified cause');
  if(!r||r.finding!=='confirmed'||r.cause!==cause||!text(r.why))
    gaps.push('no confirmed causal review');
  if(!text(f?.stage)||!tick(f?.tick)||r?.stage!==f?.stage||r?.tick!==f?.tick||
      !Number.isFinite(r?.clock)||r.clock<0||(f?.clock!=null&&f.clock!==r.clock))
    gaps.push('missing or inconsistent first stage, tick or clock');
  if(!text(r?.preconditions)||!tick(f?.command?.tick)||f.command.tick>f.tick||!text(f.command.cmd?.op))
    gaps.push('missing preconditions or recorded input');
  if(f?.actual===undefined||f?.expected===undefined||same(f.actual,f.expected))
    gaps.push('no recorded expected/actual difference');
  const receipt=a.runner==='pilot'?'trial/result.json':'comparison.json';
  if(r?.receipt!==receipt+'#firstDivergence') gaps.push('unbound first divergence receipt');
  if(!text(r?.gate)||typeof r?.gateExercised!=='boolean'||!text(r?.next))
    gaps.push('missing gate status or next check');
  const ref=r?.reference,replay=ref?.replay;
  const ts=ref?.source===source&&text(ref.location)&&/^src\/.+\.ts(:\d+)?$/.test(ref.location);
  const matched=ref?.source===source&&replay?.map===map&&text(replay.receipt)&&
    tick(replay.matchedThrough)&&replay.matchedThrough===f?.tick-1;
  const test=cause==='test defect'&&text(ref?.location)&&/^scripts\/.+\.mjs:\d+$/.test(ref.location);
  if(!ts&&!matched&&!test) gaps.push('missing source, matched replay or test reference');
  return {supported:!gaps.length,cause:gaps.length?unresolved:cause,gaps};
}

function runnerStats(items) {
  const valid=items.filter(a=>a.completed&&!a.failed&&!a.problems.length&&timingEligible(a));
  const failures=items.filter(a=>a.failed);
  const cohorts=new Map();
  for(const a of valid) {
    const key=fingerprint(a.conditions);
    if(!cohorts.has(key)) cohorts.set(key,[]);
    cohorts.get(key).push(a.signature);
  }
  let repeated=0,eligible=0;
  for(const signatures of cohorts.values()) for(const sig of signatures.slice(1)) {
    eligible++;
    if(sig && sig===signatures[0]) repeated++;
  }
  return {attempts:items.length,reportedCompletions:items.filter(a=>a.reportedComplete).length,
    unverified:items.filter(a=>!a.completed&&!a.failed).length,
    verifiedJourneys:items.filter(a=>a.completed).length,completeWithEvidence:valid.length,
    reproducibility:{repeated,eligible},failures:failures.length,
    reportedCauseFailures:failures.filter(a=>classes.includes(a.cause)&&a.cause!==unresolved).length,
    attributedFailures:failures.filter(a=>a.attribution.supported).length,
    unresolvedFailures:failures.filter(a=>!a.attribution.supported).length,
    failuresWithFirstTick:failures.filter(a=>Number.isSafeInteger(a.first?.tick)).length,
    failureWallMs:failures.map(a=>a.wallMs),failedSetupMs:failures.map(a=>a.times?.setup??null),
    failedJourneyMs:failures.map(a=>a.times?.journey??null),
    retries:items.filter(a=>a.retry>0).length,
    retryWallMs:sum(items.filter(a=>a.retry>0).map(a=>a.wallMs)),
    totalWallMs:items.length?sum(items.map(a=>a.wallMs)):null};
}
// Compare the work actually completed. Settlement frame, history digest,
// door timing and steering belong to the separate reproducibility check.
function observedJourney({scenario,observedResult:r}) {
  const count=n=>Number.isSafeInteger(n)&&n>=0;
  if(!count(r?.paid)||!r.paid) return null;
  if(scenario==='taxi') {
    if(!count(r.id?.slot)||!count(r.id.generation)||!count(r.destination)) return null;
    return {actor:r.id,destination:r.destination,fare:r.paid};
  }
  const {id,line}=r.service??{};
  if(!count(id)||!line?.ref||!line.from||!line.to||!count(line.halts)||!line.halts||
    !Array.isArray(r.stops)||r.stops.length!==5||
    !r.stops.every(x=>typeof x?.name==='string'&&x.name&&count(x.on)&&count(x.off))||
    new Set(r.stops.map(x=>x.name)).size!==5) return null;
  // ce295e034 serve pays per boarding and alighting. Equal total pay can
  // conceal different waves, even with the same five named stops.
  return {actor:id,line:{ref:line.ref,from:line.from,to:line.to,halts:line.halts},
    stops:r.stops.map(x=>x.name),passengers:r.stops.map(x=>[x.on,x.off]),payout:r.paid};
}

function pairedStats(pairs) {
  const result={pairs:pairs.length,belowThree:pairs.length<3};
  for(const k of ['setup','journey','wall','includingRetries']) {
    const orig=pairs.map(p=>p.original[k]),pilot=pairs.map(p=>p.pilot[k]);
    result[k]={originalMs:spread(orig),pilotMs:spread(pilot),
      pilotMinusOriginalMs:spread(pilot.map((x,i)=>x-orig[i]))};
  }
  return result;
}

export function benchmark(receipts) {
  const attempts=receipts.map(a=>a.failed?{...a,attribution:attribution(a)}:a);
  const seen=new Set(), ids=new Set();
  for(const a of attempts) {
    assert(scenarios.includes(a.scenario)&&runners.includes(a.runner));
    assert(typeof a.pair==='string' && a.pair.length && Number.isSafeInteger(a.retry) && a.retry>=0);
    const id=JSON.stringify([a.scenario,a.mode,a.pair,a.runner,a.retry]);
    assert(!ids.has(id)&&!seen.has(a.dir),'duplicate receipt or attempt');
    ids.add(id);seen.add(a.dir);
  }
  const scenariosReport={};
  for(const scenario of scenarios) {
    const current=attempts.filter(a=>a.scenario===scenario);
    const runs=current.filter(a=>a.mode==='uninterrupted');
    const replays=current.filter(a=>a.mode==='replay');
    const groups=new Map(), pairs=[];
    for(const id of new Set(runs.map(a=>a.pair))) {
      const byId=runs.filter(a=>a.pair===id),reasons=[];
      const pair={id,reasons,stageObservations:[]},ends={};
      if(scenario==='taxi'&&byId.some(a=>a.level==='L2'||a.conditions.level==='L2')) reasons.push('L2 taxi diagnostic');
      const first=byId[0].conditions;
      for(const row of byId.slice(1)) for(const key of fields(first,row.conditions))
        if(!reasons.includes('different '+key)) reasons.push('different '+key);
      for(const runner of runners) {
        const series=byId.filter(a=>a.runner===runner).sort((a,b)=>a.retry-b.retry);
        if(!series.length){reasons.push('missing '+runner);continue;}
        if(series.some((a,i)=>i!==a.retry||!ms(a.wallMs))) reasons.push(runner+' incomplete retry ledger');
        const end=series.at(-1);
        if(series.slice(0,-1).some(a=>a.reportedComplete)) reasons.push(runner+' repeated after completion');
        if(!end.completed||end.failed||end.problems.length||!end.times||!timingEligible(end)) {
          reasons.push(runner+' incomplete or excluded');
          continue;
        }
        ends[runner]=end;
        pair[runner]={...end.times,includingRetries:sum(series.map(a=>a.wallMs))};
      }
      if(pair.original&&pair.pilot) {
        const [left,right]=runners.map(role=>ends[role]);
        pair.sameEffectiveControls=sha(left.controlsSignature)&&sha(right.controlsSignature)?
          left.controlsSignature===right.controlsSignature:null;
        if(scenario==='foot') {
          if(!left.observedResult?.decision||!right.observedResult?.decision||
              !same(left.observedResult,right.observedResult)||!sha(left.signature)||left.signature!==right.signature)
            reasons.push('different or unverified foot decision or effective tape');
        } else {
          const a=observedJourney(left),b=observedJourney(right);
          if(!a||!b) reasons.push('missing observed '+scenario+' journey');
          else {
            for(const key of fields(a,b)) reasons.push('different observed '+scenario+' '+key);
            if(same(a,b)) pair.journey=a;
          }
        }
      }

      const originals=byId.filter(a=>a.runner==='original');
      for(const row of originals) {
        const candidate=byId.find(a=>a.runner==='pilot'&&a.retry===row.retry);
        if(!candidate) continue;
        for(const x of row.stages??[]) {
          const y=candidate.stages?.find(v=>v.name===x.name);
          if(!y || !ms(x.elapsedMs)|| !ms(y.elapsedMs)) continue;
          pair.stageObservations.push({name:x.name,retry:row.retry,originalMs:x.elapsedMs,
            pilotMs:y.elapsedMs,sameObservedState:sha(x.stateSha256)&&x.stateSha256===y.stateSha256 &&
            sha(x.controlsSha256)&&x.controlsSha256===y.controlsSha256 &&
            Number.isInteger(x.tick)&&x.tick===y.tick});
        }
      }
      pairs.push(pair);
      if(!reasons.length) {
        pair.cohort=fingerprint(pair.journey?{conditions:first,journey:pair.journey}:first);
        if(!groups.has(pair.cohort)) groups.set(pair.cohort,[]);
        groups.get(pair.cohort).push(pair);
      }
    }
    scenariosReport[scenario]={
      original:runnerStats(runs.filter(a=>a.runner==='original')),
      pilot:runnerStats(runs.filter(a=>a.runner==='pilot')),
      pairs,comparablePairs:pairs.filter(p=>!p.reasons.length).length,
      cohorts:[...groups].map(([key,v])=>({key,...pairedStats(v)})),
      replay:{attempts:replays.length,publicBoundariesVerified:replays.filter(a=>a.replayValidated).length,
        totalWallMs:replays.length?sum(replays.map(a=>a.wallMs)):null},
    };
  }
  return {format:'sop-benchmark/1',source,map,qualification:false,
    scenarios:scenariosReport,attempts:attempts.map(({conditions,...a})=>({...a,conditionsHash:fingerprint(conditions)}))};
}

// Historical comparison of the two failed Letná captures. No missing metadata is inferred.
export function letna(pilotDir,originalDir) {
  const load=(dir,f)=>read(join(dir,f+'.json'));
  const pilot=load(pilotDir,'trial/result'),original=load(originalDir,'comparison');
  const attempts=[pilotDir,originalDir].map(dir=>readAttempt({dir,pair:'Letna-1',retry:0}));
  assert(attempts.every(a=>!a.completed));
  const [p,o]=attempts;
  assert.match(load(pilotDir,'result').error,/traceRows/);
  assert.match(load(originalDir,'result').error,/null .*id/);
  const last=load(originalDir,'last'),held=load(pilotDir,'last');
  const prior=lines(join(originalDir,'meter.jsonl')).at(-1);
  const identity=actor=>same(actor,prior.agent.id);
  assert(held.taxi.state==='Coming' && held.batch.completed===10 && held.physics.scene.steps===364);
  assert.equal(held.physics.r2_consumer_wait,'actual_refuse_source_prefix');
  assert.equal(held.refuse.pending_source_prefix,364);
  const [,draws,state]=held.batch.controls_draws_state.at(-1);
  verifySession({draws,state,seed:11});
  verifySession(held.random_streams.session);
  assert.equal(last.taxi.state,'Riding');
  assert.equal(last.taxi.destination,0);
  assert.equal(last.taxi.agent,null);
  assert(last.motion.poses.some(a=>identity(a.id)&&a.loose));
  assert(!last.traffic.poses.some(a=>identity(a.id)));
  const contacts=last.physics.r2.contacts.filter(x=>identity(x.source)).map(x=>x.key);
  const command=lines(join(pilotDir,'trial/commands.jsonl')).at(-1);
  assert.deepEqual(command,{tick:353,cmd:{op:'step',dt:1/60,count:12,input:{}}});
  assert.deepEqual(p.first.command,command);
  assert.equal(held.batch.requested,command.cmd.count);
  assert.equal(held.trams.time.world_steps,command.tick+held.batch.completed);
  assert.equal(p.first.tick,held.trams.time.world_steps);
  assert.deepEqual(p.first.actual,{seed:11,draws,state});
  assert.deepEqual(p.first.expected,held.random_streams.session);
  assert.equal(pilot.journeyExercised,false);
  Object.assign(p,{outcome:'test defect',cause:'test defect',
    review:{stage:'pickup',tick:p.first.tick,clock:held.progress.clock,completedDraws:draws,
      statusDraws:held.random_streams.session.draws,retained:held.physics.r2_consumer_wait,holdCause:unresolved,
      finding:'confirmed',cause:'test defect',receipt:'trial/result.json#firstDivergence',
      evidence:['last.json','trial/commands.jsonl','result.json'],
      reference:{location:'scripts/stabilization-pilot/oracle.mjs:72'},
      preconditions:'Taxi Coming with ten completed frames and a retained Refuse prefix at physics step 364',
      why:'traceRows compared completed frame 363 RNG to status after the retained prefix',
      gate:'paid destination arrival and exit',gateExercised:false,
      next:'Check each RNG boundary independently and compare continuation to an uninterrupted control'}});
  const originalTrace=load(originalDir,'partial');
  const finalStatus=lines(join(originalDir,'timeline.jsonl')).at(-1);
  assert(finalStatus.label==='status'&&finalStatus.tick===o.first.tick&&
    finalStatus.clock===last.progress.clock&&last.trams.time.world_steps===o.first.tick);
  assert(originalTrace.inputs.at(-1).before<prior.t);
  Object.assign(o,{outcome:unresolved,cause:unresolved,review:{testFailure:'test defect',stage:o.first.stage,tick:o.first.tick,clock:last.progress.clock,
    receipt:'comparison.json#firstDivergence',gate:'paid destination arrival and exit',gateExercised:false,
    reference:{source,location:'src/taxi.ts'},evidence:['meter.jsonl','last.json','result.json','partial.json','timeline.jsonl'],
    preconditions:'Riding with destination selected and a previously owned cab',
    observation:finalStatus.label,lastRecordedInput:originalTrace.inputs.at(-1),impactInput:unresolved,
    lastObservedOwned:prior.t,firstMissing:last.trams.time.world_steps,id:prior.agent.id,
    contacts,wallet:last.progress.money,next:'observe ordinary taxi update after loss before reading fare'}});
  const a=normalizeTrace(lines(join(pilotDir,'trial/effective.jsonl')));
  const b=normalizeTrace(originalTrace.effective);
  let count=0;
  while(count<Math.min(a.length,b.length)&&same(a[count],b[count])) count++;
  const stages=[['initial','startWorld'],['called','called']].map(([left,right])=>{
    const x=pilot.marks.find(m=>m.name===left),y=original.marks.find(m=>m.name===right);
    return {stage:left,ticks:[x.tick,y.tick],different:fields(x.groups,y.groups)
      .filter(k=>k in x.groups && k in y.groups),unavailable:fields(x.groups,y.groups)
      .filter(k=>!(k in x.groups && k in y.groups))};
  });
  const called=[load(pilotDir,'trial/1-called'),load(originalDir,'called')];
  const timeline=[pilotDir,originalDir].map(d=>lines(join(d,'timeline.jsonl')));
  const elapsed=t=>timeline.map(rows=>rows.find(x=>x.label==='step'&&x.tick===t)?.sec??null);
  return {...benchmark(attempts),observations:{order:['pilot','original'],stages,
    frozenBinaryEqual:sha(p.conditions.binary)&&p.conditions.binary===o.conditions.binary,
    initialPublishedTramPictures:[load(pilotDir,'trial/0-initial').trams.runtime.pictures.published,
      load(originalDir,'replay-startWorld').tram.pictures.published],
    initialProjectionEqual:same(pilot.initial,original.initial),effectivePrefix:count,
    pickup:called.map(s=>[s.taxi.agent.stop_edge,s.taxi.agent.stop_station]),
    elapsedFromLaunchSeconds:{foot:elapsed(190),called:elapsed(233),lastCommon:elapsed(353)}}};
}

if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href) {
  const [mode,file,other]=process.argv.slice(2);
  assert(mode==='letna'||mode==='compare','use letna PILOT ORIGINAL or compare PLAN.json');
  const report=mode==='letna'?letna(file,other):
    benchmark(read(file).attempts.map(a=>readAttempt(a,dirname(resolve(file)))));
  console.log(JSON.stringify(report,null,2));
}

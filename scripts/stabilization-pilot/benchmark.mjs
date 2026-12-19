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
    return {stops:state.stops.map(({name,on,off})=>({name,on,off})),paid:state.paid};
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
    review:evidence.review??null,stages:evidence.stages??[],exitCode:outer.exit?.code??null};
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
    if(proof&&tape?.length) attempt.signature=fingerprint({proof,tape});
    if(proof) attempt.observedResult=proof;
  }
  if(!attempt.completed) problems.push('full journey not verified');
  if(!attempt.first && !attempt.completed) attempt.exclusion=problems[0];
  return attempt;
}

function taxiTimingEligible(a) {
  if(a.scenario!=='taxi') return true;
  const payment=a.observedResult?.payment;
  return a.level!=='L2'&&a.conditions.level!=='L2'&&a.reportedSettlement?.verified===true&&
    sha(payment?.history)&&payment.through===a.observedFrames&&payment.through>=payment.frame+120;
}

function runnerStats(items) {
  const valid=items.filter(a=>a.completed&&!a.failed&&!a.problems.length&&taxiTimingEligible(a));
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
    attributedFailures:failures.filter(a=>classes.includes(a.cause)&&a.cause!==unresolved).length,
    failuresWithFirstTick:failures.filter(a=>Number.isSafeInteger(a.first?.tick)).length,
    failureWallMs:failures.map(a=>a.wallMs),failedSetupMs:failures.map(a=>a.times?.setup??null),
    failedJourneyMs:failures.map(a=>a.times?.journey??null),
    retries:items.filter(a=>a.retry>0).length,
    retryWallMs:sum(items.filter(a=>a.retry>0).map(a=>a.wallMs)),
    totalWallMs:items.length?sum(items.map(a=>a.wallMs)):null};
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

export function benchmark(attempts) {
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
      const pair={id,reasons,stageObservations:[]};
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
        if(!end.completed||end.failed||end.problems.length||!end.times||!taxiTimingEligible(end)) {
          reasons.push(runner+' incomplete or excluded');
          continue;
        }
        pair[runner]={...end.times,includingRetries:sum(series.map(a=>a.wallMs))};
      }
      if(scenario==='foot'&&pair.original&&pair.pilot) {
        const [left,right]=runners.map(role=>byId.find(a=>a.runner===role&&a.completed));
        if(!left?.observedResult?.decision||!right?.observedResult?.decision||
            !same(left.observedResult,right.observedResult)||!sha(left.signature)||left.signature!==right.signature)
          reasons.push('different or unverified foot decision or effective tape');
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
        pair.cohort=fingerprint(first);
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
  assert.equal(last.taxi.agent,null);
  assert(last.motion.poses.some(a=>identity(a.id)&&a.loose));
  assert(!last.traffic.poses.some(a=>identity(a.id)));
  const contacts=last.physics.r2.contacts.filter(x=>identity(x.source)).map(x=>x.key);
  Object.assign(p,{outcome:'test defect',cause:'test defect',
    review:{stage:'pickup',completedDraws:draws,statusDraws:held.random_streams.session.draws,
      retained:held.physics.r2_consumer_wait,holdCause:unresolved}});
  Object.assign(o,{outcome:unresolved,cause:unresolved,review:{testFailure:'test defect',
    lastObservedOwned:prior.t,firstMissing:last.trams.time.world_steps,id:prior.agent.id,
    contacts,wallet:last.progress.money,next:'observe ordinary taxi update after loss before reading fare'}});
  const a=normalizeTrace(lines(join(pilotDir,'trial/effective.jsonl')));
  const b=normalizeTrace(load(originalDir,'partial').effective);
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

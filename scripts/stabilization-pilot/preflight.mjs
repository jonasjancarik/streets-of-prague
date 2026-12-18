// Offline only. Never launch, modify a receipt, or grant qualification.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { closeSync, existsSync, openSync, readFileSync, readSync, realpathSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual as same } from 'node:util';
import { checkJourney, readAttempt } from './benchmark.mjs';
import { initialProjection } from './session.mjs';
import { replayState, verifySession } from '../rust-replay-checkpoint.mjs';
import { map, source } from './oracle.mjs';

const load=file=>JSON.parse(readFileSync(file,'utf8').replace(/^\uFEFF/,''));
const lines=file=>readFileSync(file,'utf8').trim().split(/\r?\n/).map(JSON.parse);
const hash=x=>createHash('sha256').update(typeof x==='string'?x:JSON.stringify(x)).digest('hex');
const sha=x=>typeof x==='string' && /^[a-f0-9]{64}$/.test(x);
const nat=x=>Number.isSafeInteger(x)&&x>=0;
const text=x=>typeof x==='string'&&x.trim().length>0;
const keys=['machine','profile','instrumentation','deadlines','criteria','timing','initialActors'];
const actors=s=>({traffic:s.traffic.poses,trams:s.trams.runtime.actors,crowd:s.crowd.state,
  walker:s.game.walker,taxi:s.taxi});
const canonical=x=>Array.isArray(x)?x.map(canonical):x&&typeof x==='object'?
  Object.fromEntries(Object.keys(x).sort().map(k=>[k,canonical(x[k])])):x;
const fingerprint=x=>hash(canonical(x));
const differences=(a,b)=>[...new Set([...Object.keys(a),...Object.keys(b)])].filter(k=>!same(a[k],b[k]));
function fileHash(file) {
  const fd=openSync(file,'r'),buf=Buffer.alloc(65536),h=createHash('sha256');
  try {
    let n;
    while((n=readSync(fd,buf,0,buf.length,null))>0) h.update(buf.subarray(0,n));
    return h.digest('hex');
  } finally { closeSync(fd); }
}

export function protocolFor(config,route,inputs,mapSha256) {
  assert(sha(mapSha256),'missing map index digest');
  assert(text(config.start)&&route?.start===config.start,'route start');
  if(config.pilot==='foot') {
    assert(text(route.name)&&route.name===config.destination && Array.isArray(route.point) &&
      route.point.length===2 && route.point.every(Number.isFinite),'foot route');
  } else if(config.pilot==='taxi') {
    assert(text(route.pickupEdge)&&Number.isFinite(route.pickupStation)&&route.pickupStation>=0 &&
      route.destination===0,'taxi route');
  } else {
    assert(config.pilot==='tram' && (text(route.line)||Number.isSafeInteger(route.line)) &&
      Array.isArray(route.stops)&&route.stops.length===5&&route.stops.every(text)&&
      new Set(route.stops).size===5,'tram route');
  }
  assert(Array.isArray(inputs.machine)&&inputs.machine.length>=3&&inputs.machine.every(text),'machine inventory');
  assert(Array.isArray(inputs.profile),'initial profile inventory');
  assert(inputs.instrumentation?.frameTrace===true && sha(inputs.instrumentation.monitor) &&
    Array.isArray(inputs.instrumentation.captures) && text(inputs.instrumentation.diagnostics),'monitor provenance');
  assert(['start','step','session'].every(k=>Number.isFinite(inputs.deadlines?.[k])&&inputs.deadlines[k]>0),
    'deadline table');
  assert(text(inputs.criteria)&&text(inputs.timing),'criteria and timing definitions');
  assert(['traffic','trams','crowd','walker','taxi'].every(k=>inputs.initialActors?.[k]!=null),'initial actors');
  return {route,mapSha256,...Object.fromEntries(keys.map(k=>[k+'Sha256',hash(inputs[k])]))};
}

export function verifyTape(commands,rows,measurement,outer,initial) {
  const {readyMs,doneMs,completedFrames}=measurement;
  assert(Number.isFinite(readyMs)&&readyMs>=0&&Number.isFinite(doneMs)&&doneMs>readyMs&&
    Number.isFinite(outer.elapsed)&&doneMs<=outer.elapsed,'invalid monitor boundaries');
  const start=initial.trams.time;
  assert(start.real_frames===0&&start.world_steps===0&&start.pending===null,'need settled known start');
  let at=readyMs,count=0,epoch=initial.pause_menu.scene_epoch,tick=0;
  assert(nat(epoch)&&epoch>0);
  for(const sample of commands) {
    const {cmd,completed,frames}=sample;
    assert(Number.isFinite(sample.at)&&sample.at>=at&&sample.at<=doneMs,'command outside timing boundaries');
    at=sample.at;
    // Native save acknowledges only the slot. It does not consume an input.
    if(cmd.op==='save' && cmd.slot==='hand:2' && measurement.scenario==='tram' &&
        sample.epoch===undefined && sample.tick===undefined && frames===undefined &&
        completed===undefined) continue;
    assert(sample.epoch===epoch && nat(sample.tick)&&sample.tick>=tick,'unverified epoch change or tick regression');
    tick=sample.tick;
    if(cmd.op==='step'||cmd.op==='pad_step') {
      assert((cmd.dt===1/60 || (cmd.op==='pad_step' && cmd.dt===undefined && cmd.count===1)) &&
        nat(cmd.count)&&cmd.count>0 && nat(completed)&&completed<=cmd.count,
        'invalid completed inputs');
      count+=completed;
    } else assert(completed==null,'unexpected completion on non-step command');
    assert.equal(frames,count,'external frame discontinuity');
  }
  assert(count>0 && count===completedFrames && count===rows.length,'external input count mismatch');
  verifySession(initial.random_streams.session);
  let {seed,draws:previous}=initial.random_streams.session;
  for(const [i,row] of rows.entries()) {
    assert(Array.isArray(row)&&row.length===3&&row[0]&&typeof row[0]==='object'&&!Array.isArray(row[0]),
      'invalid controls at frame '+(i+1));
    const [,draws,state]=row;
    assert(draws>=previous,'RNG rewind at frame '+(i+1));
    verifySession({seed,draws,state});
    previous=draws;
  }
  return {completedFrames:count,fullTrace:true,timing:{readyMs,doneMs}};
}

function receipt(dir) {
  const get=n=>load(join(dir,n+'.json')),pilot=existsSync(join(dir,'trial/result.json'));
  assert(pilot!==existsSync(join(dir,'comparison.json')),'missing or ambiguous runner');
  const runner=pilot?'pilot':'original',r=get(pilot?'trial/result':'comparison'),c=r.config;
  const initial=get(pilot?'trial/0-initial':'live'),owner=get('owner'),launch=get('beta-launch');
  assert(c.runner===runner && c.map===map && c.source===source && c.seed===11 &&
    c.replay===false && c.ordinaryStart===true && c.isolatedProfile===true,'runner or known-start mismatch');
  assert(['L1','L2','L3','L4'].includes(c.level)&&Array.isArray(c.suppressed)&&
    (c.level==='L1'||!c.suppressed.length),'invalid diagnostic level');
  assert(sha(owner.digest)&&owner.digest===launch.digest&&launch.source.startsWith(source)&&
    launch.map.includes(map)&&owner.args.includes('--test-replay-trace'),'frozen launch evidence');
  const projection=initialProjection(initial);
  assert(initial.physics.r2_requested&&initial.physics.r2_ready&&projection.build.commit===c.build&&
    projection.clock===c.clock&&projection.seeded.session.seed===c.seed,'initial dependencies');
  assert.deepEqual(projection,r.initial,'runner projection mismatch');
  assert(projection.worldSteps===0&&projection.realFrames===0&&initial.trams.time.pending===null,
    'reference must begin at a settled frame zero');
  const args=owner.args.map((x,i)=>['--save-dir','--test-port'].includes(owner.args[i-1])?'[private]':x);
  const {runner:role,...common}=c;
  const identity={config:common,binary:owner.digest,source:launch.source,args,
    initial:projection,scene:fingerprint(replayState(initial))};
  return {get,runner,r,c,initial,identity};
}

const stages={foot:['selected','walking','arrival'],tram:['driver','active','saved','reloaded'],
  taxi:['called','kerb','approach','seated','choice','terminal','exit','walk']};

export function adapt(dir,inputs,route,mapSha256) {
  dir=realpathSync(dir);
  const {get,initial,identity,r,c,runner}=receipt(dir);
  const outer=get('result'),measurement=get('measurement'),ready=get('bench-ready');
  assert(outer.exit?.code===0&&outer.exit.signal==null&&!outer.waterSeen&&!outer.error&&
    r.completed===true&&!r.failure&&r.journeyExercised!==false&&!r.receipt?.variant,
    'retain incomplete attempt in ledger without successful evidence');
  assert.equal(outer.waterSeen,false);
  assert.equal(measurement.scenario,c.pilot);
  assert.deepEqual(measurement.initialFiles,inputs.profile,'initial profile differs');
  assert.deepEqual(actors(initial),inputs.initialActors,'actor evidence differs from runner start');
  assert(ready.pointer_ui?.focused && ready.pointer_ui.panel==='none' && ready.ground_ready &&
    ready.physics.ready && !ready.start_screen?.open && !ready.restoring && !ready.game.paused &&
    !ready.save.busy && ready.trams.time.real_frames===0,'unproven monitor readiness');
  const protocol=protocolFor(c,route,inputs,mapSha256);
  const trace=join(dir,'actual-controls.jsonl'),commands=join(dir,'actual-commands.jsonl');
  const rows=lines(trace),coverage=verifyTape(lines(commands),rows,measurement,outer,initial);
  if(runner==='pilot') {
    assert(!r.gaps?.length && r.metrics.completedSteps===rows.length,'pilot tape gap');
    const tape=lines(join(dir,'trial/effective.jsonl'));
    assert.equal(tape.length,rows.length);
    tape.forEach(({index,controls,rng},i)=>{
      assert(index===i && rng.seed===c.seed);
      assert.deepEqual([controls,rng.draws,rng.state],rows[i],'pilot row '+i);
    });
  }
  const journey=Object.fromEntries(stages[c.pilot].map(k=>[k,get('bench-'+k)]));
  if(c.pilot==='tram') {
    journey.stops=route.stops.map((_,i)=>get(runner==='pilot'?
      'trial/'+(i+5)+'-tram-shift-stop-'+(i+1):'tram-shift-stop-'+(i+1)));
  }
  checkJourney(c.pilot,journey,route);
  if(c.pilot==='tram') {
    const tram=journey.driver.trams.runtime;
    assert.equal(tram.actors.find(a=>a.id===tram.vehicle)?.line,route.line,'tram line mismatch');
    assert.equal(journey.reloaded.trams.time.real_frames,rows.length,'uncovered frames after save');
    assert.equal(journey.reloaded.trams.time.pending,null);
    verifySession(journey.reloaded.random_streams.session);
  }
  const end=journey.arrival??journey.walk??journey.saved;
  assert.equal(end.trams.time.real_frames,rows.length,'uncovered endpoint');
  assert.equal(end.trams.time.pending,null,'endpoint inside input');
  assert.deepEqual(end.random_streams.session,{seed:c.seed,draws:rows.at(-1)[1],state:rows.at(-1)[2]},
    'endpoint RNG mismatch');
  return {protocol,trace,...coverage,journey,provenance:{runner,identity,commands,
    controlsSha256:fileHash(trace),commandsSha256:fileHash(commands),inputsSha256:hash(inputs),
    measurementSha256:fileHash(join(dir,'measurement.json'))}};
}

// The two planned runners must share one immutable known-start identity.
// Never substitute it for either runner's observed initial status.
export function preflight(file) {
  const spec=load(file),path=name=>resolve(dirname(file),name);
  assert.equal(spec.version,'sop-pilot-preflight/1');
  const {identity,c,initial}=receipt(path(spec.reference));
  assert(sha(spec.mapSha256)&&fileHash(path(spec.mapIndex))===spec.mapSha256,'map index mismatch');
  assert.equal(fileHash(path(spec.binary)),identity.binary,'binary mismatch');
  const monitor=fileHash(path(spec.monitor));
  const runners={};
  for(const role of ['original','pilot']) {
    const plan=spec[role],inputs=load(path(plan.inputs));
    assert.deepEqual(inputs.initialActors,actors(initial),'known-start actor mismatch');
    assert.equal(inputs.instrumentation?.monitor,monitor,'monitor mismatch');
    const protocol=protocolFor(c,plan.route,inputs,spec.mapSha256);
    runners[role]={protocol,wrapperSha256:fileHash(path(plan.wrapper))};
  }
  assert.deepEqual(runners.original.protocol,runners.pilot.protocol,'planned protocols differ');
  const lock={version:spec.version,identity,runners};
  return {...lock,lockSha256:fingerprint(lock),qualification:false};
}

export function matchLock(lock,role,evidence) {
  assert(['pilot','original'].includes(role)&&role===evidence.provenance.runner,'runner mismatch');
  const planned=lock.runners[role].protocol;
  const exclusions=[...differences(lock.identity,evidence.provenance.identity).map(k=>'different '+k),
    ...differences(planned,evidence.protocol).map(k=>'different protocol.'+k)];
  assert(!exclusions.length,exclusions.join(', '));
}

// Historical sidecars already contain digests. Recheck the retained preimages
// and actual receipts without representing the missing pre-run lock as verified.
export function auditPair(planFile,pair) {
  const base=dirname(planFile),specs=load(planFile).attempts.filter(x=>x.pair===pair);
  assert(specs.length===2 && specs.every(s=>s.retry===0) &&
    ['pilot','original'].every(role=>specs.some(s=>s.runner===role)),
    'audit needs one original and one pilot, no retries');
  const attempts=specs.map(spec=>{
    const dir=resolve(base,spec.dir),file=resolve(base,spec.evidence),ev=load(file);
    const inputs=load(file.replace(/\.json$/,'-inputs.json'));
    const a=adapt(dir,inputs,ev.protocol.route,ev.protocol.mapSha256);
    assert.equal(a.provenance.runner,spec.runner);
    assert.equal(realpathSync(resolve(base,ev.trace)),realpathSync(a.trace),'different trace file');
    for(const k of ['protocol','timing','fullTrace','completedFrames','journey'])
      assert(same(a[k],ev[k]),'inconsistent historical '+k);
    const attempt=readAttempt(spec,base);
    assert(attempt.completed&&!attempt.problems.length,attempt.problems.join(', '));
    assert.equal(a.provenance.identity.scene,attempt.conditions.scene);
    return attempt;
  });
  const reasons=differences(attempts[0].conditions,attempts[1].conditions).map(k=>'different '+k);
  return {pair,qualification:false,preflightVerified:false,reasons,
    attempts:attempts.map(a=>({runner:a.runner,frames:a.observedFrames,scene:a.conditions.scene,
      times:a.times,verified:a.completed}))};
}

function cli([mode,file,...args]) {
  if(mode==='audit') return auditPair(file,args[0]);
  const lock=preflight(file);
  if(mode==='check') return lock;
  const [expected,role,dir,inputsFile]=args;
  assert.equal(lock.lockSha256,expected,'preflight changed');
  if(mode==='start') {
    const s=load(role);
    assert.deepEqual(initialProjection(s),lock.identity.initial,'different initial projection');
    assert.equal(fingerprint(replayState(s)),lock.identity.scene,'different scene');
    return {startMatched:true,qualification:false,lockSha256:expected};
  }
  assert.equal(mode,'adapt');
  assert(['original','pilot'].includes(role),'unknown role');
  assert.notEqual(realpathSync(dir),realpathSync(resolve(dirname(file),load(file).reference)),
    'known-start reference cannot be counted as a new run');
  const p=lock.runners[role].protocol;
  const ev=adapt(dir,load(inputsFile),p.route,p.mapSha256);
  matchLock(lock,role,ev);
  ev.provenance.lockSha256=expected;
  ev.provenance.inputsFile=realpathSync(inputsFile);
  return ev;
}

if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href) {
  try { console.log(JSON.stringify(cli(process.argv.slice(2)))); }
  catch(e) { console.error('Excluded: '+e.message.slice(0,480));process.exitCode=1; }
}

// Offline L1 recovery study. No scene commands, steering, retries or arrival credit.
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join,win32} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {routeSummary} from '../rust-courier-route.mjs';
import {usableWalk,continuedWalkIndex} from '../rust-courier-walk.mjs';
import {diagnoseFoot,navigationObservation,distinctFootLaunches} from './foot-checkpoint.mjs';
import {tramProof} from './tram-checkpoint.mjs';
import {sourceActions} from './trace.mjs';
import {conditions} from './session.mjs';
import {accounting} from './taxi-startup.mjs';
import {boundaryDifference,startupMismatch} from './taxi-checkpoint.mjs';
import {digest} from './oracle.mjs';

const pin={name:'Bozděchova',point:[-4398.8,1187.7]};
const xy=p=>[p.x,p.y];
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);

// native_walk_observation.rs retains the first 1024 calls, not the winning
// edge. A rejected candidate can end on a cell without ever testing a fence.
export function walkGround(s,role) {
  assert(role==='initial'||role==='inline','unknown walking query role');
  const tick=role==='initial'?0:164,h=s.replay_checkpoint;
  const route=usableWalk(s,pin.point,7),position=xy(s.game.walker);
  assert(h.world_steps===tick&&h.real_frames===tick&&s.trams.time.world_steps===tick&&
    s.trams.time.real_frames===tick&&h.epoch===s.pause_menu.scene_epoch&&h.pending_input===false&&
    s.trams.time.pending===null&&route.reached&&!route.nearest_path&&route.gap===0,'stale walking query');
  assert.deepEqual(s.satnav.goal,pin);
  if(tick===0) assert(!('replay_walk_query' in s)&&!s.batch,'expected initial WalkRoute');
  else {
    assert(s.batch.completed===1&&s.batch.requested===1&&s.batch.reason==='complete');
    assert.deepEqual(s.replay_walk_query,{world_steps:tick,epoch:h.epoch,x:pin.point[0],y:pin.point[1]});
  }
  const summary={role,tick,epoch:h.epoch,position,revision:route.revision,routeHash:digest(route),
    firstBlocked:null,firstFence:null,firstBlockingFence:null,firstUnknown:null,complete:false,
    clearance:'unknown',edge:null};
  if(!('walk_ground' in s)) return {...summary,status:'absent'};
  const record=s.walk_ground;
  assert.deepEqual(Object.keys(record).sort(),['omitted','probes']);
  const {probes,omitted}=record;
  assert(Array.isArray(probes)&&probes.length<=1024&&Number.isSafeInteger(omitted)&&omitted>=0&&
    (!omitted||probes.length===1024),'invalid ground prefix');
  const counts={level:0,terrain:0,cell:0,fence:0,unready:0,unloaded:0};
  const sizes={level:4,terrain:3,cell:6,fence:5,unready:2,unloaded:3};
  const height=z=>z===null||Number.isFinite(z);
  const level=n=>Number.isInteger(n)&&n>=-2147483648&&n<=2147483647;
  let charges=0,unknown=0;
  for(const [index,probe] of probes.entries()) {
    const keys=Object.keys(probe),tag=keys[0],v=probe[tag];
    assert(keys.length===1&&Object.hasOwn(sizes,tag)&&Array.isArray(v)&&v.length===sizes[tag]&&
      v.slice(0,2).every(Number.isFinite),'malformed ground probe '+index);
    const [x,y,a,z,value,doorstep]=v,at={index,position:[x,y]};
    if(index===0) assert((tag==='level'||tag==='unready')&&same(at.position,position)&&
      (tag!=='level'||a===route.from.level),'different query origin');
    counts[tag]++;
    // Foot::ready charges for each level and cell. Only failed readiness
    // calls emit a separate probe. unloaded_tile has no charge.
    charges+=tag==='level'||tag==='cell'?2:tag==='unloaded'?0:1;
    let missing=false;
    if(tag==='level') {
      assert(level(a)&&height(z),'invalid level');
      missing=z===null;
    } else if(tag==='terrain') {
      assert(height(a),'invalid terrain');
      missing=a===null;
    } else if(tag==='cell') {
      assert(level(a)&&height(z)&&Number.isInteger(value)&&value>=0&&value<=255&&
        typeof doorstep==='boolean'&&(value!==0||!doorstep),'invalid cell');
      missing=z===null;
      if(value) summary.firstBlocked??={...at,level:a,height:z,value,doorstep,fence:null};
    } else if(tag==='fence') {
      assert(Number.isFinite(a)&&height(z)&&(value===null||typeof value==='boolean'),'invalid fence');
      const fence={...at,up:a,height:z,result:value};
      summary.firstFence??=fence;
      if(value===true) summary.firstBlockingFence??=fence;
      missing=z===null||value===null;
    } else if(tag==='unloaded') {
      assert(typeof a==='boolean','invalid unloaded flag');
      missing=a;
    } else missing=true;
    if(missing) {
      unknown++;
      summary.firstUnknown??={...at,tag,values:v.slice(2)};
    }
  }
  const calls=route.world_queries;
  assert(Number.isSafeInteger(calls)&&calls>0&&calls<=131072&&charges<=calls&&
    (!omitted||calls-charges<=2*omitted),'inconsistent world query count');
  // A complete Ready response ends with Foot::access to the emitted first
  // point. Validate the observed suffix, without extending it onto any edge.
  const steps=Math.max(1,Math.ceil(route.start_gap/.4));
  const tail=probes.length-1-5*steps;
  const dx=route.points[0][0]-position[0],dy=route.points[0][1]-position[1];
  const nx=-.25*dy/(route.start_gap||1),ny=.25*dx/(route.start_gap||1);
  let suffix=tail>0&&Number.isFinite(probes[tail]?.level?.[3])&&same(probes[tail]?.level?.slice(0,3),[...position,route.from.level]);
  for(let i=1;suffix&&i<=steps;i++) {
    const k=tail+5*i;
    const support=probes[k-4].level,cells=probes.slice(k-3,k).map(p=>p.cell);
    const x=position[0]+dx*i/steps,y=position[1]+dy*i/steps;
    const offsets=[[0,0],[nx,ny],[-nx,-ny]];
    suffix=!!support&&Number.isFinite(support[3])&&
      Math.abs(support[3]-probes[i===1?tail:k-9].level[3])<=.75&&same(support.slice(0,3),[x,y,route.from.level])&&
      offsets.every(([ox,oy],j)=>same(cells[j],[x+ox,y+oy,support[2],support[3],0,false]))&&
      same(probes[k].fence,[support[0],support[1],0,support[3],false]);
  }
  const complete=suffix&&!omitted&&!unknown&&counts.level>0&&counts.cell>0&&counts.fence>0&&
    calls===charges&&probes.at(-1)?.fence?.[4]===false;
  return {...summary,status:complete?'recorded':'incomplete',complete,counts,unknown,
    finishObserved:suffix&&!omitted,recorded:probes.length,omitted,charges,worldQueries:calls,prefixHash:digest(record)};
}

function blockedStep(s,way) {
  const {world_steps:tick,epoch}=tramProof(s).sync;
  const {walker:w,walker_support:support}=s.game,n=s.satnav,b=s.batch,g=b.post_tick_foot_probes;
  assert(b.completed===1&&b.requested===1&&b.reason==='complete'&&b.dt===1/60,'incomplete step');
  assert(navigationObservation(s,tick).metadata.settled,'pending navigation');
  assert.deepEqual(n.target,{...pin,job:false});
  assert(n.shown&&n.walking&&!n.driving&&n.hold===null&&n.walking_search===false&&n.reached&&
    n.revision===way.revision&&s.navigation.revision===way.revision&&n.points===way.points.length&&
    Number.isInteger(n.arrivals)&&Number.isSafeInteger(n.plans)&&n.length===way.length&&
    Number.isFinite(n.station)&&n.station>=0&&n.station<=n.length&&distance(xy(w),pin.point)>7,'different walking line');
  // Support.grounded forces terrain selection in support.rs. The actual Walker
  // uses z, perch, jump animation and flight (player.rs and ce295e034 people.ts).
  assert(s.game.driving===false&&s.game.boarding.play===null&&s.game.view==='eye'&&
    w.down===0&&w.flight===null&&w.z===0&&w.perch===0&&['run','jog','walk'].includes(w.animation.name)&&
    support.level===0&&support.overboard===null&&g.level===0&&Number.isFinite(g.height)&&
    support.gz===g.height,'not grounded on the street');
  const c=s.crowd.person_contacts;
  assert(c.profile==='native_known_person_contacts'&&c.sequence===tick&&c.fault===null&&c.carrier===null&&c.receipt.updated===true&&
    c.receipt.hits===0&&c.receipt.held===0&&c.events.length===0&&c.mutations===0&&
    c.mutation_records_truncated===false&&c.mutation_records.length===0,'traffic contact or incomplete ledger');
  const {draws,state}=s.random_streams.session;
  assert.deepEqual(b.controls_draws_state,[[{aim:null,cap:null,handbrake:false,jump:false,
    run:true,steer:0,strafe:false,throttle:.8},draws,state]],'different effective input');
  assert(w.speed>0&&Number.isFinite(w.vx)&&Number.isFinite(w.vy)&&w.vx!==0&&w.vy!==0&&
    same(g.from,xy(w))&&same(g.to,xy(w)),'walker progressed or lacks motion');
  // Both axes failed, so the second probe uses the same x. The post-step
  // stencil is corroboration only, not a solver contact or wall identifier.
  for(const [probe,point] of [[g.x,[w.x+w.vx*b.dt,w.y]],[g.y,[w.x,w.y+w.vy*b.dt]]]) {
    assert.deepEqual(probe.point,point,'stale probe');
    const cells=probe.cell_doorstep;
    assert(probe.fence===false&&cells.length===5&&cells.every(c=>same(c,[0,false])||same(c,[255,true]))&&
      cells[0][0]===0&&cells.some(c=>c[1]),'missing simultaneous doorstep evidence');
  }
  return {tick,epoch,position:xy(w)};
}

export function recoveryStudy({initial,previous,current,way,index,attempts}) {
  const result={diagnosticOnly:true,qualified:false,clearance:'unknown',candidate:false};
  try {
    assert(attempts===0,'single study attempt exhausted');
    assert(way.state==='ready'&&way.profile==='native_known_foot'&&way.reached===true&&
      way.nearest_path===false&&way.start_access===true&&Number.isInteger(index)&&index>0&&
      index<way.points.length&&same(xy(way.goal),pin.point),'invalid retained route');
    assert.deepEqual(initial.walk_route,way,'different steering response');
    const start=walkGround(initial,'initial'),fresh=walkGround(current,'inline');
    result.ground={start,fresh};
    assert.equal(start.epoch,fresh.epoch,'different query epochs');
    const last=blockedStep(current,way);
    const [x,y]=pin.point;
    assert.deepEqual(current.replay_walk_query,{world_steps:last.tick,epoch:last.epoch,x,y},'stale query');
    const route=usableWalk(current,pin.point,7);
    assert(route.reached&&!route.nearest_path&&route.gap===0,'incomplete fresh route');
    const target=route.points.find(p=>distance(p,last.position)>=.2);
    assert(target&&distance(target,way.points[index])>.2&&!same(route.points,way.points)&&
      !continuedWalkIndex(way,index,route,current.game.walker,.2),'same retained geometry or target');
    result.alternative={tick:last.tick,position:last.position,retainedTarget:way.points[index],
      firstTarget:target,startGap:route.start_gap,geometry:digest(route.points)};
    assert(previous,'missing preceding settled Step and contact ledger');
    const prior=blockedStep(previous,way);
    assert(prior.epoch===last.epoch&&prior.tick+1===last.tick&&same(prior.position,last.position)&&
      previous.satnav.arrivals===current.satnav.arrivals&&previous.satnav.plans===current.satnav.plans&&
      previous.satnav.station===current.satnav.station&&
      Math.abs(current.progress.clock-previous.progress.clock-1/60)<1e-9,'nonconsecutive or changed approach');
    assert(start.complete&&fresh.complete,'incomplete walking ground evidence');
    return {...result,candidate:true,reason:'different connector for one ordinary steering study'};
  } catch(error) {
    return {...result,reason:error.message.split('\n')[0]};
  }
}

export function auditObstruction(dir) {
  const report=diagnoseFoot(dir);
  assert(!report.arrived&&report.postTick?.firstBoth===163&&report.freshJunctionRoute?.method==='step'&&
    report.postTick.finalTick===405&&report.steering.lastFrame===164,'need completed atomic obstruction');
  const read=name=>readFileSync(join(dir,name),'utf8');
  const current=JSON.parse(read('junction-164.json'));
  let previous;
  try { previous=JSON.parse(read('junction-163.json')); }
  catch(e) { if(e.code!=='ENOENT') throw e; }
  if(previous) {
    const row=read('axes.jsonl').trim().split('\n').map(JSON.parse).find(x=>x.tick===163);
    assert.deepEqual(previous.batch.post_tick_foot_probes,row.ground);
    assert.deepEqual(previous.game.walker,row.walk);
    assert.deepEqual(previous.satnav,row.satnav);
    assert.deepEqual(previous.random_streams.session,row.session);
  }
  const way=JSON.parse(read('trial/routes.jsonl').trim()).route;
  const initial=JSON.parse(read('trial/2-courier-pilot-actual-walking-way.json'));
  const decision=recoveryStudy({initial,previous,current,way,index:report.steering.index,attempts:0});
  return {...decision,obstruction:{firstBoth:report.postTick.firstBoth,stationary:report.postTick.stationary,
    finalTick:report.postTick.finalTick,stencil:report.postTick.stencil},contactEvidence:{
      priorReply:!!previous,currentMissing:current.crowd?.person_contacts?.missing??null}};
}

// Pure decision. The owner appends the single returned record before branching,
// including denial. Never reset that history within a study.
export function decideRecovery(evidence,history) {
  assert(Array.isArray(history)&&history.length===0,'recovery decision already consumed');
  const {initial,previous,current,way,index}=evidence;
  const study=recoveryStudy({initial,previous,current,way,index,attempts:0});
  const base={version:1,tick:164,attempt:1,consumed:true,eligible:false};
  if(!study.candidate) return {...base,reason:study.reason};
  const {firstTarget:target,position}=study.alternative;
  const w=current.game.walker,d=distance(position,target);
  const angle=Math.atan2(target[1]-w.y,target[0]-w.x)-w.h;
  const yaw=Math.atan2(Math.sin(angle),Math.cos(angle));
  if(index!==1||!Number.isFinite(yaw)||target[0]>=w.x||Math.abs(yaw)<=1e-4||
    previous.satnav.arrivals!==initial.satnav.arrivals||previous.satnav.plans!==initial.satnav.plans)
    return {...base,reason:'different west approach or pin history'};
  const proof=s=>({sync:s.replay_checkpoint,walker:s.game.walker,clock:s.progress.clock,
    rng:s.random_streams,ground:s.batch.post_tick_foot_probes,contacts:s.crowd.person_contacts,
    controls:s.batch.controls_draws_state,satnav:s.satnav});
  return {...base,eligible:true,epoch:study.ground.fresh.epoch,pin:structuredClone(pin),index,
    evidence:digest([study.ground,proof(previous),proof(current)]),
    geometry:study.alternative.geometry,target:[...target],targetIndex:current.walk_route.points.indexOf(target),
    yaw,heading:w.h+yaw,input:{throttle:d<1?.4:.8,run:d>3&&distance(position,pin.point)>14}};
}

function studyTape(dir) {
  const json=name=>JSON.parse(readFileSync(join(dir,name+'.json'),'utf8'));
  const rows=name=>readFileSync(join(dir,'trial',name+'.jsonl'),'utf8').trimEnd().split('\n').map(s=>JSON.parse(s));
  const evidence={initial:json('trial/2-courier-pilot-actual-walking-way'),previous:json('junction-163'),
    current:json('junction-164'),way:rows('routes')[0].route,index:1};
  return {evidence,owner:json('owner'),manifest:json('trial/manifest'),result:json('trial/result'),
    commands:rows('commands'),batches:rows('batch-trace'),effective:rows('effective'),samples:rows('source')};
}

function prefix(tape) {
  const {samples,commands,effective,batches,evidence}=tape;
  const end=batches.findIndex(b=>b.worldSteps===164&&b.completed===1);
  assert(end>=1&&batches[end-1].worldSteps===163&&batches[end-1].completed===1,
    'missing adjacent completed obstruction steps');
  for(const [tick,s] of [[163,evidence.previous],[164,evidence.current]]) {
    const row=samples[tick],batch=batches[end+tick-164];
    assert(batch.epoch===s.replay_checkpoint.epoch&&batch.offset===tick-1&&!batch.pending&&
      batch.reason==='complete'&&row.tick===tick&&s.progress.clock===row.clock);
    assert.deepEqual(row.actors.walker,[...xy(s.game.walker),s.game.walker.h]);
    assert.deepEqual(row.rng,s.random_streams.session);
    assert.deepEqual(row.effective,s.batch.controls_draws_state[0][0]);
    assert.deepEqual(row.world.goal,pin.point);
  }
  return {commands:commands.slice(0,batches[end].command+1),batches:batches.slice(0,end+1),
    effective:effective.slice(0,164),samples:samples.slice(0,165)};
}

// Compare the first changed steering decision and continuous ordinary motion.
// This alone is never an arrival proof. diagnoseFoot checks the full saved
// input/owner tape and live consecutive arrival event on the successful path.
export function verifyRecoveryTape(baseline,study,history) {
  assert(Array.isArray(history)&&history.length===1,'need exactly one recorded recovery decision');
  const expected=decideRecovery(baseline.evidence,[]);
  assert(expected.eligible,'ineligible original obstruction');
  assert.deepEqual(decideRecovery(study.evidence,[]),expected,'different settled obstruction');
  assert.deepEqual(history[0],expected,'different recorded decision');
  const original=prefix(baseline),actual=prefix(study);
  for(const key of Object.keys(original)) assert(same(original[key],actual[key]),'changed prefix '+key);
  const {commands,samples,batches,effective}=study;
  const tail=commands.slice(original.commands.length);
  assert.deepEqual(tail[0],{tick:164,cmd:{op:'orbit',yaw:expected.yaw,pitch:0}},'wrong first heading');
  assert.deepEqual(tail[1],{tick:164,cmd:{op:'step',dt:1/60,count:1,input:expected.input}},
    'wrong first walking input');
  let frame=164,attempt=original.batches.length,from=0;
  for(const [offset,{tick,cmd}] of tail.entries()) {
    assert(tick===frame,'nonconsecutive command');
    if(cmd.op==='orbit') {
      assert((offset===0||frame>164)&&Number.isFinite(cmd.yaw)&&cmd.pitch===0,'extra first turn');
      continue;
    }
    assert(cmd.op==='step'&&cmd.count===1&&cmd.dt===1/60,'nonwalking command');
    if(frame===164) assert.deepEqual(cmd.input,expected.input,'changed first input during hold');
    const b=batches[attempt++];
    assert(b.command===offset+original.commands.length&&b.offset===frame&&[0,1].includes(b.completed)&&
      b.epoch===expected.epoch&&b.worldSteps===frame+b.completed,'different attempt');
    if(!b.completed) continue;
    const before=samples[frame],now=samples[++frame];
    assert.deepEqual(now.inputs,sourceActions(tail.slice(from,offset+1)),'detached source input');
    from=offset+1;
    assert.deepEqual(now.effective,effective[frame-1].controls);
    assert.deepEqual(now.rng,effective[frame-1].rng);
    assert(now.tick===frame&&now.world.driving===false&&now.actors.cab===null&&now.actors.tram===null&&
      Math.abs(now.clock-before.clock-1/60)<1e-9&&distance(before.actors.walker,now.actors.walker)<=7.5/60,
      'discontinuous on-foot motion');
    if(frame===165) {
      assert.equal(now.actors.walker[2],expected.heading,'first turn not applied');
      assert.deepEqual(now.effective,{...samples[164].effective,...expected.input});
    }
    if(frame<samples.length-1||now.world.goal!==null) {
      assert.deepEqual(now.world.goal,pin.point,'lost original pin');
      assert.equal(now.world.arrivals,samples[164].world.arrivals,'premature event');
    }
  }
  assert(frame>=165&&frame===effective.length&&samples.length===frame+1&&attempt===batches.length&&
    tail.at(-1).cmd.op==='step'&&batches.at(-1).completed===1,'incomplete recovery tape');
  return {decision:expected,matchedThrough:164,continuedThrough:frame};
}

// The helper's check() combines two limits. The no-progress assertion
// has a separate message and its own per-waypoint best-distance counter.
export function walkingStop(message,steps,maxSteps,wallMs) {
  assert([steps,maxSteps,wallMs].every(x=>Number.isSafeInteger(x)&&x>=0)&&maxSteps>0);
  if(message==='actual walking route is obstructed') return 'helper no-progress assertion';
  if(message!=='bounded ordinary walking approach exhausted') return 'other walking failure';
  if(steps>=maxSteps) return wallMs>=120000?'step limit reached, deadline also possible':'step limit';
  assert(wallMs>=120000,'bounded failure without evidence of either limit');
  return '120 s walking deadline';
}

function failedContinuation(dir,tape,proof,baseline) {
  const {commands,batches,samples,effective,result:r}=tape;
  const read=name=>readFileSync(join(dir,name),'utf8');
  const json=name=>JSON.parse(read(name+'.json'));
  const rows=name=>read(name+'.jsonl').trimEnd().split('\n').map(s=>JSON.parse(s));
  const events=rows('trial/events'),holds=rows('trial/holds');
  const summary=json('trial/3-courier-pilot-walk-summary'),failed=json('trial/failed-state');
  const w=summary.courier_walk,last=w.last_control,final=samples.at(-1),n=failed.satnav;
  const m=r.metrics,d=r.firstDivergence,end=proof.continuedThrough,cut=proof.matchedThrough;
  assert(r.completed===false&&r.journeyExercised===false&&!r.gaps.length&&
    d.stage==='walk'&&d.tick===end&&r.failure.includes(d.message)&&
    r.marks[3]?.name==='courier-pilot-walk-summary'&&r.marks[3].tick===end&&
    w.steps===end&&w.batching.steps===end&&last.steps===end&&w.step_allowance.profile==='default_courier'&&
    w.step_allowance.max_steps===7200,'incomplete walking failure');
  assert.deepEqual(d.command,commands.at(-1));
  assert.deepEqual(w.goal,pin.point);
  assert.deepEqual(n.goal,pin);
  assert.deepEqual(n.target,{...pin,job:false});
  assert.deepEqual(summary.satnav,n);
  assert.deepEqual(summary.game.walker,failed.game.walker);
  assert.deepEqual(last.after,final.actors.walker.slice(0,2));
  assert.deepEqual(last.before,samples[end-last.count].actors.walker.slice(0,2));
  assert.deepEqual(last.after,xy(failed.game.walker));
  assert.deepEqual(final.rng,failed.random_streams.session);
  assert.deepEqual(final.world.goal,pin.point);
  assert(n.arrivals===samples[cut].world.arrivals&&final.world.arrivals===n.arrivals&&
    n.walking&&n.shown&&n.station>=0&&n.station<=n.length&&Number.isFinite(n.length)&&
    Math.abs(distance(last.after,pin.point)-n.pin_distance)<1e-8,'missing live remaining distance');
  const native=failed.trams.time;
  assert([native.world_steps,native.real_frames,failed.physics.scene.steps,failed.replay_checkpoint.world_steps,
    m.finalTime.worldSteps,m.finalTime.realFrames,m.completedSteps,m.effectiveFrames].every(x=>x===end)&&
    native.pending===null&&Math.abs(native.world_time-end/60)<1e-8&&
    Math.abs(w.batching.game_elapsed_delta_s-native.world_time)<1e-8&&
    last.clock===final.clock&&final.clock===failed.progress.clock,'different native walking time');

  const actual=rows('actual-commands').filter(x=>x.cmd.op!=='walk_route');
  const controls=rows('actual-controls');
  assert(commands.length===m.commands&&events.length===commands.length&&actual.length===commands.length&&
    batches.length===m.batches&&controls.length===end,'incomplete command or timing tape');
  for(const [i,e] of events.entries()) {
    assert(Number.isFinite(e.wall_ms)&&e.wall_ms>=(events[i-1]?.wall_ms??0)&&
      e.op===commands[i].cmd.op&&same(actual[i].cmd,commands[i].cmd)&&e.tick===actual[i].tick&&
      e.realFrames===actual[i].frames,'different command event '+i);
  }
  for(const [i,e] of effective.entries())
    assert(same(controls[i],[e.controls,e.rng.draws,e.rng.state]),'different recorded controls '+i);
  const retry=()=>({count:0,reasons:{},untilNextEventMs:0});
  const replay=retry(),continuation=retry();
  let hold=0,split;
  for(const b of batches) {
    const e=events[b.command];
    assert(e.op==='step'&&e.tick===b.worldSteps&&e.completed===b.completed&&e.reason===b.reason&&
      actual[b.command].completed===b.completed&&actual[b.command].epoch===b.epoch,'different batch timing');
    if(b.completed&&b.worldSteps===cut) split=e.wall_ms;
    if(b.completed) continue;
    const h=holds[hold++],next=events[b.command+1];
    assert(h.tick===b.worldSteps&&same(h.rng.session,b.rng)&&next.op==='step'&&
      same(commands[b.command].cmd,commands[b.command+1].cmd),'unbound hold or retry');
    const costs=b.offset<cut?replay:continuation;
    costs.count++;
    costs.reasons[b.reason]=(costs.reasons[b.reason]??0)+1;
    costs.untilNextEventMs+=next.wall_ms-e.wall_ms;
  }
  assert(hold===holds.length&&hold===batches.length-end,'missing hold receipt');
  let firstMove=null,lastMove=null;
  for(let i=cut+1;i<=end;i++) {
    const from=samples[i-1].actors.walker.slice(0,2),to=samples[i].actors.walker.slice(0,2);
    if(!same(from,to)) {
      firstMove??=i;
      lastMove={tick:i,from,to,metres:distance(from,to)};
    }
  }
  const measurement=json('measurement'),setup=json('setupTime').elapsed;
  const walk=r.stages.find(x=>x.name==='walk').wall_ms,finalEvent=events.at(-1).wall_ms;
  const ordered=xs=>xs.every((x,i)=>Number.isFinite(x)&&x>=(xs[i-1]??0));
  assert(measurement.completedFrames===end&&measurement.scenario==='foot'&&
    ordered([measurement.readyMs,setup,measurement.doneMs,measurement.elapsed])&&
    ordered([m.setup_ms,walk,split,finalEvent,d.observed_ms,m.wall_ms])&&
    Math.abs(m.wall_ms-m.runtime_ms-m.setup_ms)<1e-6,'inconsistent phase timing');
  const control=JSON.parse(readFileSync(join(baseline,'measurement.json'),'utf8'));
  assert(control.scenario==='foot'&&control.completedFrames===405&&
    ordered([control.readyMs,control.doneMs,control.elapsed]),'missing failed control timing');
  const batchStart=events.find(e=>e.op==='step'&&e.completed===1&&e.tick===end-last.count);
  assert(batchStart&&batchStart.wall_ms>=walk&&batchStart.wall_ms<=finalEvent,'missing last batch boundary');
  const reason=walkingStop(d.message,end,w.step_allowance.max_steps,w.batching.wall_ms);
  return {reason,attempts:1,exhausted:true,decision:proof.decision,
    progress:{firstMove,lastMove,stationaryTail:end-(lastMove?.tick??cut),directMetres:n.pin_distance,
      liveLineMetres:n.length-n.station,station:n.station,liveLength:n.length,arrivals:n.arrivals,
      lastBatch:{from:end-last.count,to:end,metres:distance(last.before,last.after)}},
    limits:{helperWallMs:w.batching.wall_ms,deadlineMs:120000,steps:end,maxSteps:w.step_allowance.max_steps,
      simulationSeconds:native.world_time},holds:{replay,continuation},
    timingMs:{wrapperSetup:setup,ownerReady:measurement.readyMs,sessionSetup:m.setup_ms,
      lastBatchStartSinceWalk:batchStart.wall_ms-walk,lastStepSinceWalk:finalEvent-walk,
      controlTotal:control.elapsed,controlAndStudy:control.elapsed+measurement.elapsed,
      sessionToWalk:walk,sessionToMatchedStep:split,walkToMatchedStep:split-walk,
      matchedStepToLastStep:finalEvent-split,matchedStepToRejection:d.observed_ms-split,
      sessionTotal:m.wall_ms,ownerDone:measurement.doneMs,total:measurement.elapsed,
      teardown:measurement.elapsed-measurement.doneMs,telemetryCost:null},
    timingLimits:'Owner and session clocks have separate origins. Retry intervals include processing and the next reply. No matched telemetry-off control.'};
}

export function auditRecovery(baseline,dir) {
  const report={diagnosticOnly:true,qualified:false,original:'unverified',recovered:false};
  try {
    assert(auditObstruction(baseline).candidate,'missing eligible baseline');
    report.original='obstructed without arrival';
    const a=studyTape(baseline),b=studyTape(dir);
    distinctFootLaunches(a.owner,b.owner);
    assert(a.manifest.level==='L2'&&b.manifest.level==='L2');
    assert.deepEqual(conditions(a.manifest),conditions(b.manifest));
    const history=JSON.parse(readFileSync(join(dir,'recovery.json'),'utf8'));
    const proof=verifyRecoveryTape(a,b,history);
    report.matchedThrough=proof.matchedThrough;
    report.continuedThrough=proof.continuedThrough;
    if(b.result.completed===false) return {...report,...failedContinuation(dir,b,proof,baseline)};
    const recovered=diagnoseFoot(dir),original=diagnoseFoot(baseline);
    assert.equal(recovered.initial,original.initial,'different initial state');
    assert.deepEqual(recovered.preJunction,original.preJunction);
    assert.deepEqual(recovered.freshJunctionRoute,original.freshJunctionRoute);
    assert(recovered.arrived&&recovered.transition?.event.tick===proof.continuedThrough&&
      b.result.completed===true&&b.result.journeyExercised===true&&!b.result.firstDivergence&&!b.result.failure,
      'missing strict recovery arrival');
    return {...report,...proof,recovered:true,arrival:recovered.arrival};
  } catch(error) {
    return {...report,reason:error.message.split('\n')[0]};
  }
}

// Rejected L1 map reselect attempts only. match-0-initial is a difference,
// not a snapshot. Bind the failing last status to the runner's first ready
// publication before using its accounting. Never launch, retry or accept.
function startupReceipt(dir,read,reference=false) {
  const json=name=>JSON.parse(read(join(dir,name+'.json')));
  const owner=json('owner'),launch=json('beta-launch'),pref=json('initial-preference');
  const measurement=json('measurement'),s=json(reference?'trial/0-initial':'last');
  const timeline=read(join(dir,'timeline.jsonl')).trimEnd().split('\n').map(line=>JSON.parse(line));
  const ready=timeline.find(t=>t.startup?.ready===true),bench=json('bench-ready');
  assert(ready&&ready.label==='status'&&ready.tick===0&&ready.frame===s.frames&&
    ready.wall===s.wall_time_ms&&ready.clock===s.progress.clock&&same(ready.startup,s.replay_startup)&&
    same(ready.stream,s.streaming)&&(reference||ready===timeline.at(-1)),'detached gated status');
  assert.equal(startupMismatch(s),null);
  const h=s.replay_checkpoint,g=s.settings.graphics;
  assert(h.start_synchronized===true&&h.world_steps===0&&h.real_frames===0&&h.pending_input===false&&
    h.session_draws===s.random_streams.session.draws&&s.random_streams.session.seed===11&&
    /^[a-f0-9]{64}$/.test(h.draw_order_sha256)&&s.replay_startup.target===1024&&
    s.trams.time.world_steps===0&&s.trams.time.real_frames===0&&s.physics.scene.steps===0&&
    s.progress.clock===133200&&g.stored.tier==='ultra'&&g.automatic.accepted==='ultra'&&
    g.automatic.enabled===false&&g.street_distance.accepted===500,'different startup conditions');
  assert(launch.digest===owner.digest&&launch.source.startsWith('ce295e034')&&
    win32.basename(win32.dirname(launch.map))==='native-beta-1fc762a18d6a','wrong binary or source');
  const args=owner.args.slice();
  for(const flag of ['--save-dir','--test-port']) {
    const i=args.indexOf(flag);
    assert(i>=0&&args.lastIndexOf(flag)===i&&args[i+1],'missing launch argument '+flag);
    if(flag==='--save-dir') {
      assert.equal(win32.normalize(pref.dest),win32.join(args[i+1],'kv-636861726163746572.json'));
      assert.equal(win32.basename(win32.dirname(args[i+1])),win32.basename(dir));
    } else assert(/^\d+$/.test(args[i+1])&&+args[i+1]>0&&+args[i+1]<=65535);
    args[i+1]='<per-launch>';
  }
  assert.deepEqual(measurement.initialFiles,['kv-636861726163746572.json']);
  assert(measurement.scenario==='foot'&&s.detailed_avatar.body==='female-adult-08'&&
    /^[a-f0-9]{64}$/.test(pref.sha),'missing initial profile');
  const p=s.physics,m=s.streaming,ad=p.io.cpu_admission;
  const bytes={...accounting(s),cpu:m.cpu_bytes,gpu:m.gpu_bytes,externalGPU:m.external_gpu_bytes,
    warmed:p.warmed_cooks,reused:p.reused_cooks,owner:p.owner_record_reservation_bytes,
    aggregateOwner:p.aggregate_owner_record_reservation_bytes,pendingConversion:p.pending_conversion_pin_bytes,
    pendingCook:p.pending_cook_construction_reservation_bytes,pendingPrior:p.pending_prior_scene_reservation_bytes,
    pendingSource:p.pending_source_pin_bytes};
  assert(Object.values(bytes).every(v=>Number.isSafeInteger(v)&&v>=0),'incomplete accounting');
  assert.deepEqual(ad.charged_now,ad.memory_plan.charged);
  const timing={readyMs:measurement.readyMs,gatedStatusMs:ready.sec*1000,
    doneMs:measurement.doneMs,totalMs:measurement.elapsed};
  assert(Object.values(timing).every(Number.isFinite)&&0<=timing.readyMs&&
    timing.readyMs<=timing.gatedStatusMs&&timing.gatedStatusMs<=timing.doneMs&&
    timing.doneMs<=timing.totalMs,'inconsistent startup timings');
  return {s,json,owner,measurement,bytes,timing,
    bench:{published:bench.replay_startup.published,cpu:bench.streaming.cpu_bytes,
      retained:bench.physics.retained_cook_bytes},
    conditions:{args,launch,preference:pref.sha,build:s.native_build,walker:s.game.walker,
      random:s.random_streams,checkpoint:h,publication:s.replay_startup,navigation:s.navigation,
      colliders:p.scene.static_colliders}};
}

export function reselectionFailures(reference,dirs,read=path=>readFileSync(path,'utf8')) {
  assert(dirs.length>0,'missing failed attempts');
  const ref=startupReceipt(reference,read,true),manifest=ref.json('trial/manifest');
  assert(manifest.level==='L2'&&manifest.replay===true&&manifest.pilot==='foot'&&
    manifest.destination===pin.name&&manifest.build===ref.s.native_build.commit,'wrong reference');
  const owners=[ref.owner];
  const attempts=dirs.map(dir=>{
    const v=startupReceipt(dir,read),study=v.json('study'),result=v.json('result');
    for(const owner of owners) distinctFootLaunches(owner,v.owner);
    owners.push(v.owner);
    assert(study.level==='L1'&&study.method==='one map reselection on matched obstruction'&&
      study.source==='ce295e034'&&study.qualified===false&&win32.basename(study.ref)===win32.basename(reference)&&
      v.measurement.completedFrames===0,'not a pre-input L1 failure');
    assert(same(ref.conditions,v.conditions),'different launch or initial world conditions');
    const difference=boundaryDifference(ref.s,v.s);
    assert(difference&&difference.field==='streaming.cpu_bytes','different failure stage');
    assert.deepEqual(v.json('match-0-initial'),{d:difference},'unbound first mismatch');
    assert(result.error?.split('\n')[0].endsWith(JSON.stringify(difference)),'missing live rejection');
    const delta=Object.fromEntries(Object.keys(ref.bytes).map(k=>[k,v.bytes[k]-ref.bytes[k]]));
    const changedKeys=(x,y)=>[...new Set([...Object.keys(x),...Object.keys(y)])].filter(k=>!same(x[k],y[k]));
    return {directory:win32.basename(dir),difference,delta,bench:v.bench,timing:v.timing,
      changedStatusGroups:changedKeys(ref.s,v.s),changedStreaming:changedKeys(ref.s.streaming,v.s.streaming),
      changedPhysics:changedKeys(ref.s.physics,v.s.physics),
      residualCPU:delta.cpu-delta.retained_cook_bytes};
  });
  return {level:'L1',diagnosticOnly:true,qualified:false,outcome:'startup rejected',cause:'unresolved',
    cookIdentities:null,journeysExercised:0,reference:{level:'L2',bytes:ref.bytes,bench:ref.bench,
      gatedStatusMs:ref.timing.gatedStatusMs},attempts,
    failedWallMs:attempts.reduce((sum,v)=>sum+v.timing.totalMs,0)};
}

function courierPerson(s,h,step){
  const crowd=s.crowd.state,owner=s.taxi_mission.runtime.handoff_owner;
  const poses=crowd.poses.filter(p=>same(p.id,h.person));
  assert(s.crowd.sequence===s.trams.time.world_steps&&crowd.mission.pending===false&&
    same(crowd.mission.active,h.person)&&same(owner.people[step-1],h.person)&&
    poses.length===1&&same(xy(poses[0]),h.target),'unbound job actor');
  assert(typeof poses[0].state==='string'&&poses[0].state.length&&poses[0].state!=='down'&&
    poses[0].grave===false,'down or unavailable job actor');
}

// A bounded array of consecutive native Step replies. The first is the
// timeline anchor. Only subsequent from/to pairs have a witnessed prior pose.
// native_scripted_batch::foot_probes re-queries after the tick, never naming
// the solver contact, wall or cause of a correction.
function courierProbes(frames,{before,after,first,end,w,active}){
  const a=before.tick,b=after.tick,epoch=end.pause_menu.scene_epoch;
  assert(Array.isArray(frames)&&b>a&&b-a<=48&&frames.length===b-a+1,'incomplete contact window');
  const controls=w.controls.filter(c=>first.trams.time.world_steps+c.steps-c.count<a&&
    first.trams.time.world_steps+c.steps>=b);
  assert(controls.length===1&&controls[0].index===w.waypoint_index&&same(controls[0].target,w.target)&&
    same(controls[0].input,{throttle:1,run:true}),'unbound helper control');
  let prior,firstBlocked=null,firstBoth=null,lastMoved=null,cityActivity=0;
  for(const [i,s] of frames.entries()){
    const tick=a+i,t=s.trams.time,p=s.physics,m=s.taxi_mission.runtime;
    const {walker:v,walker_support:support}=s.game,pos=xy(v),batch=s.batch;
    assert(t.world_steps===tick&&t.real_frames===tick&&t.pending===null&&s.trams.hold===null&&
      p.scene.steps===tick&&p.ready===true&&p.scene.fault===false&&p.r2?.active===true&&
      p.r2.pending_contacts===false&&p.r2.pending_knock_confirmation===0&&
      [s.pause_menu.scene_epoch,s.trams.epoch,p.epoch,p.scene.epoch,m.epoch].every(e=>e===epoch)&&
      s.navigation.revision===end.navigation.revision&&
      Math.abs(s.progress.clock-before.clock-i/60)<1e-8,'stale or pending recipient step');
    const h=active(s,2);
    assert(h.near===false&&same(h.person,end.taxi_mission.runtime.handoff.person)&&
      same(m.me,pos)&&Number.isInteger(s.detailed_avatar.choice)&&s.detailed_avatar.choice===end.detailed_avatar.choice&&
      s.game.view==='eye'&&s.game.paused===false&&s.game.boarding.play===null&&s.gamepad.using===false&&
      s.ground_ready===true&&v.z===0&&v.perch===0&&v.down===0&&v.flight===null&&
      support.overboard===null&&support.level===0&&Number.isFinite(support.gz)&&
      v.speed>0&&[...pos,v.vx,v.vy,v.h].every(Number.isFinite)&&v.vx<0&&v.vy>0&&
      same([v.vx,v.vy],controls[0].velocity)&&v.h===controls[0].heading,'wrong controlled walker or heading');
    courierPerson(s,h,2);
    assert(!s.error&&batch.requested===1&&batch.completed===1&&batch.reason==='complete'&&
      batch.dt===1/60,'single settled Step required');
    const {draws,state}=s.random_streams.session;
    assert(Number.isSafeInteger(draws)&&Number.isSafeInteger(state));
    assert.deepEqual(batch.controls_draws_state,[[{aim:null,cap:null,handbrake:false,jump:false,
      run:true,steer:0,strafe:false,throttle:1},draws,state]],'different effective courier input');
    const c=s.crowd.person_contacts;
    assert(c.profile==='native_known_person_contacts'&&c.sequence===tick&&c.fault===null&&
      c.receipt.updated===true&&c.mutation_records_truncated===false&&Array.isArray(c.events)&&
      Array.isArray(c.mutation_records)&&c.mutations===c.mutation_records.length&&Array.isArray(c.missing)&&
      Number.isInteger(c.receipt.hits)&&c.receipt.hits>=0&&Number.isInteger(c.receipt.held)&&
      c.receipt.held>=0&&Object.hasOwn(c,'carrier'),'incomplete contact ledger');
    if(c.carrier!==null||c.receipt.hits||c.receipt.held||c.events.length||c.mutations)cityActivity++;
    if(!i){
      assert.deepEqual(pos,before.position,'wrong preceding pose');
      prior=batch.post_tick_foot_probes?.from;
      assert(prior?.length===2&&prior.every(Number.isFinite),'missing prior anchor position');
    }
    const g=batch.post_tick_foot_probes;
    assert(g&&same(g.from,prior)&&same(g.to,pos)&&g.level===support.level&&
      g.height===support.gz,'stale or absent foot probes');
    const blocked=[];
    // Y starts at the actual post-X position even on a sliding step.
    for(const [axis,point,k] of [['x',[prior[0]+v.vx*batch.dt,prior[1]],0],
      ['y',[pos[0],prior[1]+v.vy*batch.dt],1]]){
      const probe=g[axis],cells=probe?.cell_doorstep;
      assert(same(probe?.point,point)&&probe.fence===false&&cells?.length===5&&
        cells.every(cell=>same(cell,[0,false])||same(cell,[255,true])),'unknown or stale axis stencil');
      const hit=cells.some(cell=>cell[1]);
      assert(!hit||cells.every((cell,j)=>cell[1]===(j===3)),'not the isolated +Y doorstep signature');
      assert(pos[k]===(hit?prior[k]:point[k]),'movement contradicts post-step probe');
      if(hit)blocked.push(axis);
    }
    assert(i||!blocked.length,'first sample already obstructed');
    if(!same(pos,prior))lastMoved=tick;
    if(blocked.length)firstBlocked??={tick,axes:blocked};
    if(blocked.length===2)firstBoth??=tick;
    prior=pos;
  }
  assert(same(prior,after.position)&&frames.at(-1).progress.clock===after.clock,'detached window end');
  return {anchor:a,through:b,firstBlocked,firstBoth,lastMoved,cityActivity,
    signature:firstBlocked?'post-step +Y doorstep':'no blocked probe observed',
    collisionOwner:'unproven',causality:'unproven'};
}

// The delivery helper tests d < .55 before advancing. Its index is sparse:
// infer the intervening decision only from the actual step and orbit sequence.
function parcelTurn({tape,timeline,first,end,w,path,through}){
  const radius=.55,start=609,from=path.points[2],to=path.points[3];
  const samples=tape.filter(x=>x.tick>=start&&x.tick<=through);
  const rows=timeline.filter(x=>x.tick>=start-1&&x.tick<=through);
  const steps=rows.filter(x=>x.label==='step'),orbits=rows.filter(x=>x.label==='orbit');
  assert(samples.length===through-start+1&&steps.length===samples.length+1&&
    steps[0].tick===start-1&&rows.length===steps.length+1&&orbits.length===1,'incomplete turn or extra command');
  assert(w.records.length===1&&w.queries===1&&w.ready_paths===1&&w.way_revision===path.revision&&
    w.detours.length===0&&path.points.length>4,'retained recipient route unverified');
  const input={throttle:1,run:true},effective={aim:null,cap:null,handbrake:false,jump:false,
    run:true,steer:0,strafe:false,throttle:1};
  let turn=null;
  for(const [i,x] of samples.entries()){
    const tick=start+i,prior=steps[i],row=steps[i+1],pos=prior.position;
    const {walker:v,batch:b,contact:c,session:r}=x,g=b.post_tick_foot_probes;
    assert(x.tick===tick&&x.prior===tick-1&&row.tick===tick&&row.ready===true&&row.ground===true&&
      row.view==='eye'&&row.driving===false&&row.paused===false&&Math.abs(row.clock-prior.clock-1/60)<1e-8&&
      x.revision===path.revision&&same(x.handoff,end.taxi_mission.runtime.handoff)&&
      same(xy(v),row.position)&&same(g?.from,pos)&&same(g.to,row.position),'detached turn step at '+tick);
    assert(b.requested===1&&b.completed===1&&b.reason==='complete'&&b.dt===1/60&&
      same(x.input,input)&&same(b.controls_draws_state,[[effective,r.draws,r.state]])&&
      r.seed===end.random_streams.session.seed&&Number.isSafeInteger(r.state)&&Number.isSafeInteger(r.draws)&&
      (!i||r.draws>=samples[i-1].session.draws),'different turn controls or RNG at '+tick);
    assert(c.sequence===tick&&c.profile==='native_known_person_contacts'&&c.receipt.updated===true&&
      c.receipt.hits===0&&c.receipt.held===0&&c.carrier===null&&c.fault===null&&c.events.length===0&&
      c.mutation_records_truncated===false&&c.mutations===0&&c.mutation_records.length===0,
      'contact or incomplete turn ledger at '+tick);
    const gap=distance(pos,from);
    if(!turn&&gap<radius){
      const orbit=orbits[0],previous=samples[i-1]?.walker;
      assert(i>0&&orbit.tick===prior.tick&&same(orbit.position,pos)&&orbit.clock===prior.clock&&
        rows.indexOf(orbit)===rows.indexOf(prior)+1&&rows.indexOf(row)===rows.indexOf(orbit)+1,
        'early or missing waypoint orbit');
      const heading=Math.atan2(to[1]-pos[1],to[0]-pos[0]);
      assert(Math.abs(heading-previous.h)>1e-4&&Math.abs(heading-v.h)<1e-12,'wrong turn heading');
      turn={orbitTick:orbit.tick,previousGap:distance(steps[i-1].position,from),gap,
        priorHeading:previous.h,firstStep:tick,heading:v.h};
    }
    const target=turn?to:from,bearing=Math.atan2(target[1]-pos[1],target[0]-pos[0]);
    assert(distance(pos,target)>=radius&&Math.abs(bearing-v.h)<=1e-4&&
      (!i||tick===turn?.firstStep||v.h===samples[i-1].walker.h)&&
      v.down===0&&v.perch===0&&v.flight===null&&v.z===0&&v.speed>0&&
      Math.abs(v.vx-Math.cos(v.h)*v.speed)<1e-12&&Math.abs(v.vy-Math.sin(v.h)*v.speed)<1e-12,
      'early skip or different approach heading at '+tick);
    // The full settled proof covers the first Y block. Check every earlier
    // sampled step for actual translation and clear post-step stencils.
    if(tick<through){
      const next=[pos[0]+v.vx*b.dt,pos[1]+v.vy*b.dt];
      assert(same(next,row.position)&&same(g.x.point,[next[0],pos[1]])&&same(g.y.point,next)&&
        g.level===0&&Number.isFinite(g.height)&&[g.x,g.y].every(p=>p.fence===false&&
          p.cell_doorstep.length===5&&p.cell_doorstep.every(cell=>same(cell,[0,false]))),
        'incomplete or obstructed approach at '+tick);
    }
  }
  assert(turn,'no witnessed waypoint transition');
  const base=first.trams.time.world_steps;
  const before=w.controls.filter(c=>base+c.steps===turn.orbitTick-1);
  const after=w.controls.filter(c=>base+c.steps-c.count===turn.firstStep&&base+c.steps>=through);
  assert(before.length===1&&after.length===1,'missing helper turn anchors');
  for(const [c,index,heading] of [[before[0],2,turn.priorHeading],[after[0],3,turn.heading]]){
    const tick=base+c.steps,row=timeline.find(x=>x.label==='step'&&x.tick===tick);
    const sample=tape.find(x=>x.tick===tick&&x.batch.completed===1);
    assert(c.index===index&&same(c.target,path.points[index])&&same(c.input,input)&&
      same(c.before,steps[tick-c.count-start+1]?.position)&&same(c.after,row?.position)&&
      row.clock===c.clock&&same(c.after,xy(sample.walker))&&sample.walker.h===heading&&c.heading===heading&&
      same(c.velocity,[sample.walker.vx,sample.walker.vy]),'contradictory helper waypoint summary');
  }
  return {...turn,radius,start,through,steps:samples.length,firstInput:samples[turn.firstStep-start].input,
    revision:path.revision,routeRecord:w.records[0].index,refreshObserved:false,
    decision:'consistent with helper 2 to 3, index inferred between sparse controls'};
}

// R1202A records the entire requested window, including clear approach and
// stationary tail. The last two distinct timeline poses lie *inside* it.
// Keep the capture bounds independent of supplied data so trimming either
// end cannot redefine a shorter successful observation.
function parcelAxis({rows,i,frames,read,dir,end}){
  const a=652,b=664;
  const tape=read(join(dir,'parcel-axis.jsonl')).trim().split('\n').map(JSON.parse);
  const window=x=>x.tick>=a&&x.tick<=b;
  const steps=rows.filter(window),axis=tape.filter(window);
  assert(rows[i].tick>=a&&rows[i+1].tick<b&&steps.length===axis.length&&
    steps.length>=b-a+1&&steps.length<=b-a+2,'incomplete parcel timeline');
  const previous=rows.filter(x=>x.tick===a-1);
  assert(previous.length===1,'missing preceding parcel timeline pose');
  if(frames!==undefined)assert(Array.isArray(frames)&&frames.length===b-a+1,'incomplete settled parcel window');
  const saved=[];
  for(let tick=a;tick<=b;tick++){
    const k=tick-a,row=steps[k],record=axis[k];
    const raw=read(join(dir,'settled-'+tick+'.json')),s=JSON.parse(raw);
    if(frames!==undefined)assert(same(frames[k],s),'supplied frame differs from settled-'+tick);
    assert(row.tick===tick&&s.trams.time.world_steps===tick&&row.clock===s.progress.clock&&
      row.view==='eye'&&row.driving===false&&row.paused===false&&row.ready===true&&row.ground===true&&
      same(row.position,xy(s.game.walker))&&same(s.batch.post_tick_foot_probes?.from,(k?steps[k-1]:previous[0]).position),
      'detached parcel timeline at '+tick);
    assert(same(record,{tick,prior:tick-1,input:{throttle:1,run:true},batch:s.batch,walker:s.game.walker,
      contact:s.crowd.person_contacts,revision:s.navigation.revision,handoff:s.taxi_mission.runtime.handoff,
      session:s.random_streams.session}),'detached parcel-axis record at '+tick);
    assert(record.session.seed===end.random_streams.session.seed&&Number.isInteger(record.session.seed)&&
      (!k||record.session.draws>=axis[k-1].session.draws),'different parcel RNG stream');
    saved.push(s);
  }
  // The next command can hold a prefix at the same tick with an advanced
  // clock. It is outside the completed window and proves no extra motion.
  const tail=axis.length-(b-a+1);
  if(tail){
    const held=axis.at(-1),batch=held.batch,row=steps.at(-1),prior=axis.at(-2);
    assert(same(held,{...prior,prior:b,batch})&&batch.requested===1&&batch.completed===0&&
      batch.dt===1/60&&batch.reason==='preparing'&&same(batch.controls_draws_state,[])&&
      !Object.hasOwn(batch,'post_tick_foot_probes')&&row.tick===b&&same(row.position,steps.at(-2).position)&&
      Math.abs(row.clock-steps.at(-2).clock-1/60)<1e-8,'contradictory trailing parcel hold');
  }
  return {tape,frames:saved,before:steps[0],after:steps[b-a],tail};
}

// R1201A pedestrian delivery uses fixed job spots. No manual pin, west
// recovery or inference of a wall from the helper's progress watchdog.
export function auditCourier(dir,read=file=>readFileSync(file,'utf8'),frames=undefined){
  const json=name=>JSON.parse(read(join(dir,name+'.json')));
  const plan=json('plan'),timeline=read(join(dir,'timeline.jsonl')).trim().split('\n').map(JSON.parse);
  const tick=s=>s.trams.time.world_steps,position=s=>xy(s.game.walker),mission=s=>s.taxi_mission.runtime;
  const actions=timeline.filter(x=>x.label==='interact'),queries=timeline.filter(x=>x.label==='walk_route');
  const start=mission(json('courier-sender-actual-walking-way')),done=start.progress.courier_done;
  assert.equal(plan.recipe,'pedestrian');
  assert(Number.isInteger(done)&&Number.isInteger(start.run));
  let index=0;
  function active(s,step){
    const m=mission(s),goal=xy(step===1?plan.from:plan.to);
    assert.deepEqual([m.id,m.state,m.step,m.run,m.epoch,m.progress.courier_done,s.game.driving],
      ['courier','on',step,start.run,start.epoch,done,false]);
    assert.deepEqual(m.plan,plan,'changed delivery plan');
    assert.deepEqual([s.satnav.goal,s.satnav.target.job],[null,true],'expected job, not manual pin');
    assert.deepEqual([m.handoff.target,s.satnav.target.point],[goal,goal],'moving or changed job target');
    assert.deepEqual([m.handoff.pickup,m.handoff.exchanged,m.handoff_owner.exchanged],[step===1,false,[step===2,false]]);
    return m.handoff;
  }
  function leg(label,step){
    const first=json('courier-'+label+'-actual-walking-way'),end=json('courier-'+label+'-walk-summary');
    const w=end.courier_walk,goal=active(first,step).target,h=active(end,step);
    assert.deepEqual(w.goal,goal);
    assert.equal(tick(first)+w.steps,tick(end));
    assert(w.records.length);
    let path;
    for(const record of w.records){
      assert.equal(record.index,index);
      path=json('path'+index);
      const q=queries[index++];
      assert.equal(record.sha256,digest(path),'changed path');
      assert.equal(record.bytes,Buffer.byteLength(JSON.stringify(path)));
      for(const [key,value] of Object.entries(JSON.parse(JSON.stringify(routeSummary(path)))))assert.deepEqual(record[key],value);
      assert(q.tick>=tick(first)&&q.tick<=tick(end)&&same(q.position,xy(path.from)),'detached query');
      if(record===w.records[0]){
        assert.equal(q.tick,tick(first));
        assert.deepEqual(path,usableWalk(first,goal,2.5));
      }
      assert.deepEqual(xy(path.goal),goal);
    }
    assert.equal(path.revision,end.navigation.revision);
    assert.deepEqual(path.points[w.waypoint_index],w.target);
    return {first,end,h,w,path};
  }
  function exchange(label,step,{end,h}){
    const at=json(label),arrival=json('courier-'+label+'-ordinary-foot-arrival'),after=json(label+'-done');
    assert(h.near===true&&Number.isInteger(h.person?.slot)&&Number.isInteger(h.person.generation)&&
      distance(position(end),h.target)<2.8,'unproven handoff range or actor');
    for(const s of [end,at,arrival]){
      courierPerson(s,h,step);
      assert.deepEqual(active(s,step),h);
      assert.equal(tick(s),tick(end));
      assert.deepEqual(position(s),position(end));
    }
    const action=actions[step-1];
    assert(action?.tick===tick(end)&&same(action.position,position(end)),'missing ordinary interaction');
    assert.equal(tick(after),tick(end)+2);
    assert.deepEqual(mission(after).handoff_owner.last_release.person,h.person,'wrong released actor');
    return after;
  }
  const sender=exchange('sender',1,leg('sender',1));
  active(sender,2);
  const recipient=leg('recipient',2),{first,end,h,w,path}=recipient;
  assert.equal(tick(sender),tick(first));
  assert.deepEqual(position(sender),position(first));
  assert.equal(index,queries.length);
  const report={level:'L1',qualified:false,senderDone:tick(sender),job:plan.to.name,
    target:h.target,targetEvidence:'fixed job spot at observed boundaries',tick:tick(end),
    position:position(end),distance:distance(position(end),h.target),revision:path.revision,
    waypoint:w.waypoint_index,point:w.target,steps:w.steps,near:h.near};
  const error=json('result').error;
  if(!error){
    assert.equal(frames,undefined,'contact window only applies to a stalled leg');
    assert.equal(actions.length,2,'missing recipient interaction');
    const delivered=exchange('recipient',2,recipient),after=json('after');
    for(const s of [delivered,after]){
      const m=mission(s);
      assert.deepEqual([m.state,m.id,m.step,m.progress.courier_done,tick(s)],['idle',null,null,done+1,tick(delivered)]);
    }
    return {...report,outcome:'recipient exchanged',recipientDone:tick(delivered),
      moneyDelta:after.progress.money-end.progress.money};
  }
  assert.match(error,/actual walking route is obstructed/);
  assert.equal(actions.length,1);
  assert.equal(h.near,false);
  const last=json('last'),p=end.game.walker,support=end.game.walker_support,c=w.last_control;
  assert.deepEqual(active(last,2),h);
  assert.deepEqual([tick(last),position(last)],[tick(end),position(end)]);
  assert.deepEqual([c.steps,c.index,c.target,c.before,c.after,c.heading,c.clock,c.input],
    [w.steps,w.waypoint_index,w.target,position(end),position(end),p.h,end.progress.clock,{throttle:1,run:true}]);
  const rows=timeline.filter(x=>x.label==='step'&&x.tick>tick(first)&&x.tick<=tick(end));
  const i=rows.findLastIndex(x=>!same(x.position,position(end)));
  assert(i>=0&&rows[i+1]&&rows.at(-1).tick===tick(end)&&rows.every((x,k)=>x.position?.length===2&&
    x.position.every(Number.isFinite)&&(!k||x.tick>=rows[k-1].tick)),'missing movement bracket');
  const ground=p.z===0&&p.down===0&&p.perch===0&&p.flight===null&&support.overboard===null&&
    Number.isFinite(support.gz)&&Number.isFinite(support.level)&&rows.at(-1).ground===true;
  const ledger=end.crowd?.person_contacts;
  const current=ledger?.sequence===tick(end)&&ledger.receipt?.updated===true&&ledger.fault===null;
  const quiet=current&&ledger.receipt.hits===0&&ledger.receipt.held===0&&ledger.carrier===null&&
    ledger.events?.length===0&&ledger.mutations===0&&ledger.mutation_records_truncated===false;
  const pushes=w.controls.flatMap(row=>(row.mutations??[]).flatMap(m=>m.CivilianPush?
    [distance(row.after,m.CivilianPush.from),distance(row.after,m.CivilianPush.to)]:[]));
  let contactWindow=null,turn=null;
  if((rows[i].tick>=652&&rows[i+1].tick<664)||existsSync(join(dir,'parcel-axis.jsonl'))||existsSync(join(dir,'settled-652.json'))){
    const observed=parcelAxis({rows,i,frames,read,dir,end});
    contactWindow={...courierProbes(observed.frames,{...observed,first,end,w,active}),
      source:'settled steps and parcel-axis',followingHolds:observed.tail};
    assert(contactWindow.lastMoved===rows[i+1].tick&&contactWindow.firstBoth===contactWindow.lastMoved+1,
      'inconsistent final movement or missing simultaneous probes');
    turn=parcelTurn({tape:observed.tape,timeline,first,end,w,path,through:contactWindow.firstBlocked.tick});
  }else if(frames!==undefined){
    assert(rows[i+1].tick-rows[i].tick>1,'dense timeline requires parcel-axis and settled steps');
    contactWindow={...courierProbes(frames,{before:rows[i],after:rows[i+1],first,end,w,active}),
      source:'external steps, no same-run axis tape'};
  }
  return {...report,contactWindow,turn,outcome:ground?'grounded stall at final sample':'stall, ground unproven',
    cause:'unresolved pending evidence',lastDifferent:rows[i].tick,firstFinalPosition:rows[i+1].tick,
    requested:c.input,heading:p.h,supportLevel:support.level,actor:h.person,
    contacts:quiet?'final city ledger quiet':current?'city contact or incomplete ledger':'unproven',
    closestSampledCivilianPush:pushes.length?Math.min(...pushes):null,
    missingChannels:ledger?.missing??null,playerContact:'unproven across stall',
    axisProbes:contactWindow?.source==='settled steps and parcel-axis'?'verified window, final summary excluded':
      end.batch?.post_tick_foot_probes?'requires separate validation':'absent'};
}

if(import.meta.main) {
  const args=process.argv.slice(2);
  assert((args[0]==='--courier'&&[2,3].includes(args.length))||args.length===1||(args.length===3&&args[0]==='--recovery')||
    (args.length>=3&&args[0]==='--startup'),
    'expected failed directory, --courier directory [steps.json], --recovery eligible-baseline study, or --startup reference failed-dir ...');
  const result=args[0]==='--courier'?auditCourier(args[1],undefined,
    args[2]?JSON.parse(readFileSync(args[2],'utf8')):undefined):args[0]==='--startup'?reselectionFailures(args[1],args.slice(2)):
    args.length===1?auditObstruction(args[0]):auditRecovery(args[1],args[2]);
  console.log(JSON.stringify(result,null,2));
  process.exitCode=args[0]==='--courier'&&result.outcome==='recipient exchanged'?0:1;
}

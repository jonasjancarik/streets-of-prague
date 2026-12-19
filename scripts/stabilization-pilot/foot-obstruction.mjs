// Offline L1 recovery study. No scene commands, steering, retries or arrival credit.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {usableWalk,continuedWalkIndex} from '../rust-courier-walk.mjs';
import {diagnoseFoot,navigationObservation} from './foot-checkpoint.mjs';
import {tramProof} from './tram-checkpoint.mjs';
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

if(import.meta.main) {
  assert.equal(process.argv.length,3,'expected one finished atomic obstruction directory');
  console.log(JSON.stringify(auditObstruction(process.argv[2]),null,2));
  process.exitCode=1; // the original journey failed
}

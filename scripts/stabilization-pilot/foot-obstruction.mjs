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

export function recoveryStudy({previous,current,way,index,attempts}) {
  const result={diagnosticOnly:true,qualified:false,clearance:'unknown',candidate:false};
  try {
    assert(attempts===0,'single study attempt exhausted');
    assert(way.state==='ready'&&way.profile==='native_known_foot'&&way.reached===true&&
      way.nearest_path===false&&way.start_access===true&&Number.isInteger(index)&&index>0&&
      index<way.points.length&&same(xy(way.goal),pin.point),'invalid retained route');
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
  return recoveryStudy({previous,current,way,index:report.steering.index,attempts:0});
}

if(import.meta.main) {
  assert.equal(process.argv.length,3,'expected one finished atomic obstruction directory');
  console.log(JSON.stringify(auditObstruction(process.argv[2]),null,2));
  process.exitCode=1; // the original journey failed
}

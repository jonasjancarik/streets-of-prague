import assert from 'node:assert/strict';
import { isDeepStrictEqual as same } from 'node:util';
import { boarding, digest } from './oracle.mjs';
import { replayState, verifySession } from '../rust-replay-checkpoint.mjs';

export const taxiVersion='sop-taxi-prefix/3';
const count=n=>Number.isSafeInteger(n)&&n>=0;
const positive=n=>count(n)&&n>0;
const tile=t=>Array.isArray(t)&&t.length===2&&t.every(Number.isSafeInteger);
const generations=rows=>Array.isArray(rows)&&rows.length>0&&
  rows.every(r=>tile(r?.tile)&&positive(r.generation))&&
  new Set(rows.map(r=>r.tile.join(','))).size===rows.length;
const reservations=['pending_conversion_pin_bytes','pending_cook_construction_reservation_bytes',
  'pending_source_pin_bytes','pending_prior_scene_reservation_bytes'];

// Diagnostic only. Do not normalize missing values to null or dump whole actor lists.
const show=value=>value===undefined?{missing:true}:
  value!==null&&typeof value==='object'?{sha256:digest(value)}:value;
export function differentField(expected,actual,field='') {
  if(same(expected,actual)) return null;
  if(expected && actual && typeof expected==='object' && typeof actual==='object' &&
    Array.isArray(expected)===Array.isArray(actual)) {
    for(const k of new Set([...Object.keys(expected),...Object.keys(actual)])) {
      const path=Array.isArray(expected)?field+'['+k+']':(field?field+'.':'')+k;
      const diff=differentField(expected[k],actual[k],path);
      if(diff) return diff;
    }
  }
  return {field,expected:show(expected),actual:show(actual)};
}

// R1189 publishes this only until the first mutating command releases the gate.
export function startupMismatch(s) {
  const g=s.replay_startup;
  if(!positive(g?.target)) return {field:'replay_startup.target',expected:'positive integer',actual:show(g?.target)};
  return differentField(g.target,g.published,'replay_startup.published') ??
    differentField(g.published,s.trams?.runtime?.pictures?.published,'trams.runtime.pictures.published') ??
    differentField(false,g.workers_busy,'replay_startup.workers_busy') ??
    differentField(true,g.ready,'replay_startup.ready') ??
    differentField(true,s.presentation_frame_ready,'presentation_frame_ready');
}

export function boundaryDifference(expected,s) {
  const fields=v=>({
    replay_startup:v.replay_startup,replay_checkpoint:v.replay_checkpoint,
    random_streams:v.random_streams,progress:v.progress,trams:{runtime:{pictures:v.trams?.runtime?.pictures}},
    physics:{preparing:v.physics?.preparing,scene:{static_colliders:v.physics?.scene?.static_colliders,
      shape_reservation_bytes:v.physics?.scene?.shape_reservation_bytes},
      ...Object.fromEntries(reservations.map(k=>[k,v.physics?.[k]]))},
    navigation:v.navigation,gamepad:v.gamepad,pickup_traffic:v.pickup_traffic,
    streaming:v.streaming,time:v.trams?.time});
  return differentField(fields(expected),fields(s)) ??
    differentField(replayState(expected),replayState(s));
}

// Add evidence to the existing R1176 groups only at the two taxi boundaries.
// Return all outstanding readiness failures so the raw mismatches survive.
export function taxiProof(name,s) {
  const initial=name==='initial';
  assert(initial||name==='before-boarding');
  const p=s.physics,n=s.navigation,v=p.scene,t=s.trams.time,g=s.gamepad,
    m=s.streaming,h=s.replay_checkpoint,r=s.random_streams;
  const issues=[];
  const need=(ok,key)=>{if(!ok) issues.push(key);};
  verifySession(r.session);
  if(initial) {
    const mismatch=startupMismatch(s);
    if(mismatch) issues.push(mismatch.field);
  }
  need(typeof r.place_entropy==='string' && /^\d+$/.test(r.place_entropy) &&
    count(r.transit?.fare_draws)&&count(r.transit.line_waits)&&
    (r.transit.fare_draws===0?r.transit.last_fare_draw===null:
      Number.isFinite(r.transit.last_fare_draw)&&r.transit.last_fare_draw>=0&&r.transit.last_fare_draw<1),
    'random streams');
  need(positive(v.epoch)&&[s.pause_menu.scene_epoch,s.trams.epoch,p.epoch].every(e=>e===v.epoch),
    'scene epoch');
  need(count(t.world_steps)&&count(t.real_frames)&&v.steps===t.world_steps&&
    t.world_steps===t.real_frames&&Number.isFinite(t.world_time)&&Number.isFinite(s.progress.clock)&&
    (initial?t.world_steps===0:t.world_steps>0),'clock or step');
  need(t.pending===null&&t.fixed_remainder_s===0&&s.trams.hold===null&&
    p.held_source_prefix===false&&p.r2_consumer_wait===null,'retained input');
  need(p.r2_requested===true&&p.r2_ready===true&&p.ready===true&&p.world_ready===true&&
    v.fault===false&&p.error===null,'Rapier readiness');
  // No R2 readback exists before the first physical step.
  need(initial?p.r2===null:p.r2?.active===true&&p.r2.pending_contacts===false&&
    p.r2.pending_knock_confirmation===0,'R2 readback');
  need(positive(v.static_colliders)&&positive(v.shape_reservation_bytes)&&positive(v.chunks),
    'collider inventory');
  need(p.preparing===false,'physics.preparing');
  need(p.io?.upgrade?.pending===null,'physics replacement');
  for(const key of reservations) need(p[key]===0,key);
  need(m.pending_jobs===0&&m.required_missing===0&&m.failed===0&&
    [m.cpu_bytes,m.gpu_bytes,m.external_gpu_bytes].every(count),'streaming readiness');
  need(positive(s.trams.runtime.pictures?.published)&&s.trams.runtime.pictures.missing===null,
    'tram publication');
  need(n?.pending_tiles===0&&n.failed_tiles===0&&same(n.errors,[])&&n.city_hold===null&&
    count(n.revision)&&generations(n.tiles)&&n.ready_tiles===n.tiles.length,'navigation generations');
  need(generations(p.installed)&&Array.isArray(p.required)&&p.required.length>0&&
    p.required.every(x=>tile(x)&&p.installed.some(y=>same(y.tile,x)))&&
    p.installed.every(x=>n?.tiles?.some(y=>same(x,y))),'installed tile generations');
  need(s.ground_ready===true&&s.start_screen?.open===false&&s.restoring===false&&
    s.save?.busy===false&&s.game.paused===false,'ordinary gameplay readiness');
  need(s.pointer_ui?.focused===true&&s.pointer_ui.panel==='none'&&s.pointer_ui.pressed===false&&
    typeof g?.using==='boolean'&&(count(g.connected)||(initial&&g.connected===null&&!g.using))&&g.controls&&g.error===null&&
    g.event_backpressure===false,'input ownership');
  need(Array.isArray(s.traffic.poses)&&Array.isArray(s.trams.runtime.actors)&&
    Array.isArray(s.crowd.state?.poses)&&s.taxi_mission.runtime&&s.game.walker&&
    s.game.driving===false&&s.game.boarding.play===null,'actors or mission');
  if(initial) need(s.taxi.state==='Off'&&s.taxi.agent===null,'ordinary taxi start');
  else {
    boarding(s);
    need(s.taxi.agent?.id && Array.isArray(s.pickup_traffic)&&
      s.pickup_traffic.some(x=>same(x.id,s.taxi.agent.id)),'pickup traffic owner');
  }
  need(h?.version===1&&h.start_synchronized===true&&h.epoch===v.epoch&&
    h.real_frames===t.real_frames&&h.world_steps===t.world_steps,'native synchronized boundary');
  need(h?.session_draws===r.session.draws&&typeof h.draw_order_sha256==='string'&&
    /^[0-9a-f]{64}$/.test(h.draw_order_sha256),'native RNG consumer order');
  need(h?.input_owner===(g?.using?'pad':'scripted')&&h.pending_input===false,
    'native input owner');
  const groups={
    taxiPhysics:[p.preparing,v.static_colliders,v.shape_reservation_bytes,v.chunks,
      v.detached,p.world_ready,p.r2_ready,...reservations.map(k=>p[k])],
    taxiNavigation:n, taxiPad:g, taxiPickup:s.pickup_traffic,
    ...(initial?{taxiStartup:s.replay_startup}:{}),taxiSync:h, taxiReadiness:issues,
  };
  return {issues,groups:Object.fromEntries(Object.entries(groups).map(([k,value])=>
    [k,value===undefined?'absent':digest(value)]))};
}

// Captured on each L2 step response, including partial and zero-frame holds.
// Keep the per-attempt fields compact. Full actor sets remain in the marks.
export function taxiFrame(s,stage) {
  const h=s.replay_checkpoint,t=s.trams.time,r=s.random_streams,a=s.taxi.agent;
  verifySession(r.session);
  assert(h?.version===1 && h.start_synchronized===true && h.epoch===s.physics.scene.epoch &&
    h.world_steps===t.world_steps && h.real_frames===t.real_frames &&
    h.session_draws===r.session.draws && typeof h.draw_order_sha256==='string' &&
    /^[0-9a-f]{64}$/.test(h.draw_order_sha256),'missing or stale ordered RNG evidence');
  assert(typeof h.pending_input==='boolean' && ['pad','scripted','pause','start','unfocused'].includes(h.input_owner),
    'missing input ownership');
  assert(Number.isFinite(s.progress.clock)&&Number.isFinite(s.progress.money)&&
    Number.isFinite(s.taxi.metres)&&Number.isFinite(s.taxi.scale)&&
    typeof s.taxi.note==='string'&&typeof s.taxi.state==='string'&&
    Object.hasOwn(s.taxi,'destination'),'missing taxi clock or meter');
  assert(r.transit&&typeof r.place_entropy==='string'&&s.taxi_mission.runtime&&
    Array.isArray(s.traffic.poses),'missing city evidence');
  if(a!==null) assert(count(a?.id?.generation)&&count(a.id.slot)&&Number.isFinite(a.fare)&&
    typeof a.firm==='string'&&typeof a.route_edge==='string'&&typeof a.stop_edge==='string'&&
    typeof a.final==='boolean'&&(a.left===null||Number.isFinite(a.left))&&
    [a.x,a.y,a.heading,a.speed,a.station,a.stop_station].every(Number.isFinite),'missing taxi actor');
  const {state,destination,metres,scale,note}=s.taxi;
  return {stage,clock:s.progress.clock,sync:h,transit:r.transit,entropy:r.place_entropy,
    state,destination,metres,scale,note,wallet:s.progress.money,
    actor:a===null?null:{id:a.id,firm:a.firm,fare:a.fare,x:a.x,y:a.y,speed:a.speed,
      heading:a.heading,edge:a.route_edge,station:a.station,stop:a.stop_edge,
      stopStation:a.stop_station,left:a.left,final:a.final},
    mission:digest(s.taxi_mission.runtime),
    traffic:digest(s.traffic.poses.map(p=>[p.id,p.class,p.transform.origin,p.h,p.loose]))};
}

export function assertTaxiControl(reference) {
  assert.equal(reference.taxiCheckpointVersion,taxiVersion,'need fresh synchronized taxi control');
  assert(reference.completed && reference.journeyExercised && !reference.config.replay &&
    reference.receipt?.paid>0 && !reference.failure,'need uninterrupted paid control');
  const {marks,inputs,batches,effective,metrics}=reference;
  const at=marks.findIndex(m=>m.name==='before-boarding');
  assert(at>=0);
  assert.deepEqual(marks.slice(at).map(m=>m.name),
    ['before-boarding','seated','destination','exit','end'],'missing taxi continuation');
  const end=marks.at(-1);
  assert(end.commands===inputs.length&&end.samples===effective.length&&end.batches===batches.length&&
    end.commands===metrics.commands&&end.samples===metrics.completedSteps&&end.batches===metrics.batches,
    'truncated taxi control');
  assert(marks[at].batches<end.batches&&batches.every(b=>b.taxiFrame?.sync?.version===1),
    'missing taxi frame evidence');
}

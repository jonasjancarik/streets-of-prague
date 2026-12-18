import assert from 'node:assert/strict';
import { isDeepStrictEqual as same } from 'node:util';
import { boarding, digest } from './oracle.mjs';
import { verifySession } from '../rust-replay-checkpoint.mjs';

export const taxiVersion='sop-taxi-prefix/1';
const count=n=>Number.isSafeInteger(n)&&n>=0;
const positive=n=>count(n)&&n>0;
const tile=t=>Array.isArray(t)&&t.length===2&&t.every(Number.isSafeInteger);
const generations=rows=>Array.isArray(rows)&&rows.length>0&&
  rows.every(r=>tile(r?.tile)&&positive(r.generation))&&
  new Set(rows.map(r=>r.tile.join(','))).size===rows.length;
const reservations=['pending_conversion_pin_bytes','pending_cook_construction_reservation_bytes',
  'pending_source_pin_bytes','pending_prior_scene_reservation_bytes'];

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
  need(typeof h?.input_owner==='string'&&h.input_owner.trim().length>0&&h.pending_input===false,
    'native input owner');
  const groups={
    taxiPhysics:[p.preparing,v.static_colliders,v.shape_reservation_bytes,v.chunks,
      v.detached,p.world_ready,p.r2_ready,...reservations.map(k=>p[k])],
    taxiNavigation:n, taxiPad:g, taxiPickup:s.pickup_traffic,
    taxiSync:h, taxiReadiness:issues,
  };
  return {issues,groups:Object.fromEntries(Object.entries(groups).map(([k,value])=>
    [k,value===undefined?'absent':digest(value)]))};
}

import assert from 'node:assert/strict';
import { isDeepStrictEqual as same } from 'node:util';
import { createHash } from 'node:crypto';
import { verifySession, replayState, checkpoint } from '../rust-replay-checkpoint.mjs';

export const version = 'sop-pilot/1';
export const map = 'beta-1fc762a18d6a';
export const source = 'ce295e034';
export const digest = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
export const unresolved = 'unresolved pending evidence';
export const normal = 'normal gameplay supported by TypeScript';
export const classes = [unresolved, normal, 'test defect', 'confirmed game defect'];
export const tick = s => s.trams.time.world_steps;
export const session = s => s.random_streams.session;
export const ready = s => !s.start_screen?.open && s.ground_ready && !s.restoring &&
  s.physics.ready && !s.game.paused && !s.save.busy;
export const distance = (w, p) => Math.hypot(w.x - p.x, w.y - p.y);

// ce295e034 src/taxi.ts, src/main.ts and src/satnav.ts
export const fare = metres => {
  assert(Number.isFinite(metres) && metres >= 0);
  return 5 * Math.round((45 + metres / 1000 * 24) / 5);
};
export function approach(s) {
  const w = s.game.walker, c = s.taxi.agent;
  assert.equal(s.game.view, 'eye');
  const angle = Math.atan2(c.y - w.y, c.x - w.x) - w.h - (s.game.orbit_yaw??0);
  return { throttle: Math.cos(angle), steer: Math.sin(angle), run:true };
}
export function boarding(s) {
  assert.equal(s.taxi.state, 'Waiting');
  assert(s.taxi.wait >= 0 && s.taxi.wait <= 90);
  assert(distance(s.game.walker, s.taxi.agent) < 7, 'outside pickup radius');
}
export function checkArrival(s, point, before) {
  const n = s.satnav;
  assert.equal(n.arrivals, before + 1);
  assert.equal(n.last_arrival, 'picked', 'nearest footpath is not the selected destination');
  assert.equal(n.goal, null);
  assert(!s.game.driving && !s.game.boarding.play);
  assert(Math.hypot(s.game.walker.x-point[0], s.game.walker.y-point[1]) < 7);
}

export function evidence(s) {
  const m = s.taxi_mission.runtime, r = s.trams.runtime, p = s.physics;
  return {
    tick: tick(s), clock: s.progress.clock, money: s.progress.money, rng: s.random_streams,
    walker: s.game.walker, view: s.game.view, taxi: s.taxi,
    shift: { id:m.id, run:m.run, state:m.state, left:m.left, pay:m.pay,
      served:m.tram_shift, vehicle:m.tram_vehicle, progress:m.progress },
    tram: { id:r.vehicle, driving:r.driving, manual:r.manual, doors:r.passengers,
      actor:r.actors.find(a=>a.id===r.vehicle), time:s.trams.time },
    navigation:s.satnav, stream:s.streaming, physicsReady:p.ready, prefix:p.held_source_prefix,
    missing:p.required.filter(t=>!p.installed.some(i=>same(t,i.tile))),
  };
}

export function boundary(name, s, inputs, effective) {
  const state = replayState(s);
  // R1176 groups plus the unscaled clock and pending source continuation.
  return checkpoint(name, { ...state, time:s.trams.time, prefix:s.physics.held_source_prefix,
    support:s.physics.source_consumer_support, epoch:s.pause_menu.scene_epoch }, inputs, effective);
}

export function traceRows(s) {
  const b = s.batch, rows = b.controls_draws_state;
  assert(Array.isArray(rows) && rows.length === b.completed, 'need --test-replay-trace');
  return rows.map(([controls, draws, state], i) => {
    const rng = { seed:session(s).seed, draws, state };
    verifySession(rng);
    assert(controls && typeof controls === 'object', 'missing effective control');
    if (i === rows.length-1) assert.deepEqual(rng, session(s));
    return { controls, rng };
  });
}

// Compare in recording order. An absent sample must never count as a match.
export function firstDifference(expected, actual) {
  for (let i=0; i<Math.max(expected.length,actual.length); i++) {
    const a=expected[i], b=actual[i];
    if (same(a,b)) continue;
    const field = [...new Set([...Object.keys(a??{}), ...Object.keys(b??{})])]
      .find(k=>!same(a?.[k], b?.[k]));
    return { index:i, tick:b?.tick??a?.tick, field:field??'length',
      expected:a?.[field], actual:b?.[field] };
  }
  return null;
}

export function checkReload(s, saved) {
  assert.equal(s.pause_menu.scene_epoch, saved.epoch + 1);
  assert.equal(s.progress.money, saved.money);
  assert.equal(s.progress.clock, saved.clock);
  const m = s.taxi_mission.runtime;
  for (const k of ['tram_done','done','failed','earned'])
    assert.equal(m.progress[k], saved.counters[k], 'reload ' + k);
  assert.equal(m.tram_shift, null);
  assert(!s.trams.runtime.driving && !s.game.driving && s.taxi.state === 'Off');
}

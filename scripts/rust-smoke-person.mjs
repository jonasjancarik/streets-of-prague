// Ordinary-controls helper for the existing owned native traffic harness.
// The caller owns binary/readiness/GPU lock/evidence/cleanup. No actor placement,
// reset, travel, force, velocity, health or animation injection is permitted here.
import assert from 'node:assert/strict';

const speed = c => Math.hypot(c.vx, c.vy);
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const wrap = v => Math.atan2(Math.sin(v), Math.cos(v));
const contacts = s => s.crowd?.person_contacts;
const point = (c, forward, left) => [
  c.x + Math.cos(c.h) * forward - Math.sin(c.h) * left,
  c.y + Math.sin(c.h) * forward + Math.cos(c.h) * left,
];
function local(c, w) {
  const x = w.x - c.x, y = w.y - c.y;
  return [x * Math.cos(c.h) + y * Math.sin(c.h), -x * Math.sin(c.h) + y * Math.cos(c.h)];
}
function valid(s) {
  assert.equal(s.handling, 'physical');
  assert(s.ground_ready && Number.isFinite(s.ground) && !s.blocked, 'person route lost actual ready support');
  assert(!s.error, s.error);
  assert(!s.game.driving && !s.game.boarding.play, 'person route must remain ordinary on-foot play');
  assert(!s.game.paused, 'person route cannot advance while paused');
  assert(s.game.walker.down <= 0 && !s.game.walker.flight, 'unexpected knock/fall during parked-hatch scenario');
  assert(contacts(s), 'run the installed person pass with --crowd');
  assert.equal(contacts(s).fault, null, 'actual person contact owner faulted');
  assert([s.game.walker.x, s.game.walker.y, s.game.walker.h, s.game.walker.z, s.game.walker.perch].every(Number.isFinite));
  return s;
}
// Current TPV input is source strafe composition: desired world velocity is
// projected into the ACTUAL body heading each frame. Negative throttle uses the
// source 2m/s backward speed, positive3.6 and sideways3. No hidden yaw setter.
function controls(s, target, pace = 1.4) {
  const w = s.game.walker, dx = target[0] - w.x, dy = target[1] - w.y;
  const d = Math.hypot(dx, dy), v = Math.min(pace, d * 3);
  const vx = d ? dx / d * v : 0, vy = d ? dy / d * v : 0;
  const forward = vx * Math.cos(w.h) + vy * Math.sin(w.h);
  const left = -vx * Math.sin(w.h) + vy * Math.cos(w.h);
  return {throttle: clamp(forward / (forward >= 0 ? 3.6 : 2), -1, 1), steer: clamp(left / 3, -1, 1)};
}
function stableCar(s, start) {
  assert(speed(s.game.car) < .25, 'parked hatch started moving; record the genuine encounter before retrying a route');
  assert(Math.hypot(s.game.car.x - start.x, s.game.car.y - start.y) < .5 &&
    Math.abs(wrap(s.game.car.h - start.h)) < .12, 'another real actor displaced the parked hatch');
}

/** Run after ordinary on-foot startup/readiness, before entry/impact scenarios.
 * shot(name,view) may settle idle frames, as the existing harness does. Its NPC
 * visibility assertions must reflect the camera rather than demand every NPC
 * remain visible while the player walks round the hatch.
 */
export async function perch({call, step, mark, shot}) {
  await call({op: 'view', view: 'third'});
  let s = valid(await call({op: 'status'}));
  const start = structuredClone(s.game.car), initialWalked = s.game.distance_walked;
  const geometry = start.interaction_geometry, spec = start.physical_spec;
  assert.equal(start.class, 'hatch', 'this first ordinary-control route qualifies the actual parked hatch');
  assert(geometry && spec && [geometry.length, geometry.width, spec.height, ...spec.cabin].every(Number.isFinite),
    'actual serialized hatch dimensions/cabin are required');
  assert(speed(start) < .15, 'scenario requires the genuinely parked initial hatch');
  const front = geometry.length / 2 + .75, side = geometry.width / 2 + .6;
  const observations = {jump: false, max_perch: 0, carrier: false, mutations: 0, mutation_records: [], route: [], initial: {
    player: [s.game.walker.x, s.game.walker.y], car: [start.x, start.y, start.h], health: s.progress.health,
  }};
  const observe = current => {
    valid(current); stableCar(current, start);
    observations.jump ||= current.game.walker.animation.name === 'jump';
    observations.max_perch = Math.max(observations.max_perch, current.game.walker.perch);
    observations.carrier ||= contacts(current).carrier === 2;
    observations.mutations += current.crowd.contact_mutations ?? 0;
    for (const mutation of contacts(current).mutation_records ?? []) {
      if (observations.mutation_records.length < 64 &&
        (mutation.PlayerCarry || mutation.PlayerPush || mutation.PlayerKnock)) {
        observations.mutation_records.push({sequence: contacts(current).sequence, mutation});
      }
    }
  };
  async function take(input = {}) { s = await step(input); observe(s); return s; }
  async function free(at) {
    // Check actual native world samples; never infer a free floor from a model
    // class, rectangle, or a cleared/absent tile. Dynamic cars remain live.
    for (const [dx, dy] of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]) {
      const p = await call({op: 'surface', x: at[0] + dx, y: at[1] + dy, level: s.game.walker_support.level ?? 0});
      assert(p.ready && p.cell === 0 && Number.isFinite(p.height),
        `actual parked route is blocked/unready at ${at}: ${JSON.stringify(p)}`);
    }
  }
  async function walk(forward, left, name, {jump = false, frames = 600, pace = 1.4} = {}) {
    await free(point(s.game.car, forward, left));
    let reached = false, first = true;
    for (let i = 0; i < frames; i++) {
      const at = point(s.game.car, forward, left), w = s.game.walker;
      if (Math.hypot(w.x - at[0], w.y - at[1]) < .12) { reached = true; break; }
      await take({...controls(s, at, pace), ...(jump && first ? {jump: true} : {})});
      first = false;
    }
    assert(reached, `ordinary controls did not reach ${name}; actual local pose=${local(s.game.car, s.game.walker)}`);
    for (let i = 0; i < 24; i++) await take();
    observations.route.push({name, local: local(s.game.car, s.game.walker), player: [s.game.walker.x, s.game.walker.y], perch: s.game.walker.perch});
    mark(`person-${name}`, s);
  }
  mark('person-parked-start', s);
  // Clockwise around the physical body's clear perimeter. The west side stays
  // near the parked car instead of stepping blindly into the moving lane.
  for (const [u,v,name] of [[-front,-side,'rear-east'],[front,-side,'front-east'],
    [front,side,'front-west'],[-front,side,'rear-west'],[-front,-side,'rear-east-return']]) {
    await walk(u, v, name);
    assert(s.game.walker.perch < .05, 'walking the clear perimeter unexpectedly climbed onto the car');
  }
  assert(s.game.distance_walked - initialWalked > 10, 'perimeter route did not genuinely walk round the hatch');
  const cabin = (spec.cabin[0] + spec.cabin[1]) / 2;
  await walk(cabin, -side, 'jump-approach');
  await shot('person-before-jump', 'third'); s = valid(await call({op: 'status'}));
  // One Space edge while moving onto the actual cabin. Source topAt/perch, not
  // jump z alone, must establish the retained carrier identity.
  await walk(cabin, 0, 'onto-roof', {jump: true, frames: 360, pace: 1.4});
  for (let i = 0; i < 45; i++) await take();
  assert(observations.jump, 'ordinary Space did not start the actual jump action');
  assert(observations.carrier && contacts(s).carrier === 2, 'source contacts did not retain the foreground hatch as carrier');
  assert(s.game.walker.perch > spec.height * .75, 'jump animation did not produce a genuine car-roof perch');
  mark('person-perched', s);
  for (const view of ['third','eye','overhead']) await shot(`person-perched-${view}`, view);
  await call({op: 'view', view: 'third'}); s = valid(await call({op: 'status'}));
  await walk(cabin, -side, 'stepped-off');
  for (let i = 0; i < 60; i++) await take();
  assert(s.game.walker.perch < .02 && contacts(s).carrier === null, 'ordinary step-off did not release the perch/carrier');
  assert(s.progress.health >= observations.initial.health, 'parked climb caused an unrelated injury');
  await shot('person-stepped-off', 'third'); s = valid(await call({op: 'status'}));
  mark('person-parked-complete', s);
  observations.final = {player: [s.game.walker.x, s.game.walker.y], perch: s.game.walker.perch,
    carrier: contacts(s).carrier, health: s.progress.health, walked: s.game.distance_walked - initialWalked};
  return {state: s, receipt: observations};
}

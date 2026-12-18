// Diagnostic comparisons only. A matching public observer state is a necessary
// condition for replay continuation. It cannot certify hidden solver or IO state.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';

const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');

export function verifySession({ seed, state, draws }, expectedSeed = 11) {
  // A robustness test must supply its independently chosen seed. Never
  // infer it from the candidate's reported state.
  assert(Number.isSafeInteger(expectedSeed) && expectedSeed > 0 && expectedSeed < 2147483647);
  assert.equal(seed, expectedSeed);
  assert(Number.isSafeInteger(draws) && draws >= 0);
  // Check state independently without drawing from the session or mutating it.
  let power = BigInt(draws), base = 16807n, expected = BigInt(seed);
  while (power) {
    if (power & 1n) expected = expected * base % 2147483647n;
    power >>= 1n;
    base = base * base % 2147483647n;
  }
  assert.equal(state, Number(expected), 'session state diverges from its draw count');
}

export function replayState(s, expectedSeed = 11) {
  assert(s.random_streams?.session, 'observer omitted random_streams.session before replay checkpoint');
  verifySession(s.random_streams.session, expectedSeed);
  const { physics: p, traffic } = s;
  assert(s.progress && s.game && s.streaming && s.taxi && traffic.state);
  assert(Number.isSafeInteger(p.scene.steps));
  // R2 has no readback before the first physical step. Keep that absence
  // explicit so a later or incompatible first readback cannot compare equal.
  return {
    tick: p.scene.steps, ready: p.ready, random: s.random_streams, progress: s.progress,
    game: s.game, motion: s.motion, pointer: s.pointer_ui,
    taxi: s.taxi, dispatch: s.taxi_mission, navigation: s.satnav,
    traffic: traffic.poses, trafficState: traffic.state, crowd: s.crowd.state,
    bus: s.buses.runtime, tram: s.trams.runtime, police: s.police.runtime,
    heat: s.police.heat, fire: s.fire.runtime, fireScope: s.fire.precredit_pages,
    fireTarget: s.fire.source_target, fireNavigation: s.fire.navigation_tiles,
    physical: p.poses, hasR2: p.r2 != null, hold: p.r2_consumer_wait,
    contacts: p.r2?.contacts ?? null, owned: p.r2?.owned_four_wheel ?? null,
    proxies: p.r2?.proxies ?? null, installed: p.installed, required: p.required,
    streaming: s.streaming, replacement: p.io?.upgrade?.pending ?? null,
  };
}

export function checkpoint(name, state, inputs, effective) {
  const groups = Object.fromEntries(Object.entries(state).map(([k, v]) =>
    [k, v === undefined ? 'absent' : hash(v)]));
  return { name, tick: state.tick, inputs: hash(inputs), effective: hash(effective), groups };
}

export function compareCheckpoint(current, baseline) {
  assert(baseline, 'missing replay checkpoint');
  const changed = Object.keys(current.groups).filter(k => current.groups[k] !== baseline.groups[k]);
  assert.deepEqual(current, baseline, 'replay mismatch before ' + current.name + ': ' +
    (changed.join(', ') || 'input, timing or checkpoint order'));
}

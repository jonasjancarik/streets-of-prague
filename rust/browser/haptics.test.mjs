// SYNTHETIC tests: plain objects imitate public API shapes. No browser, device or haptic hardware is exercised.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHaptics } from './haptics.mjs';
import { BrowserHaptics } from './haptic-feedback.mjs';

let unhandled = 0;
process.on('unhandledRejection', () => { unhandled++; });

const err = (name) => Object.assign(new Error(name), { name });
const flush = () => new Promise((r) => setImmediate(r));
function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return { promise, resolve, reject };
}
function rumble(play = () => Promise.resolve('complete'), effects = ['dual-rumble']) {
  const a = {
    effects, calls: [], resets: 0,
    playEffect(type, params) { a.calls.push({ type, ...params }); return play(); },
    reset() { a.resets++; return Promise.resolve('complete'); },
  };
  return a;
}
function legacy() {
  const a = { calls: [], pulse(v, ms) { a.calls.push([v, ms]); return Promise.resolve(true); } };
  return a;
}
const pad = (vibrationActuator, hapticActuators, connected = true) => ({ connected, vibrationActuator, hapticActuators });
const make = (pads, xr = []) => createHaptics({ getGamepads: () => pads, getXRInputSources: () => xr });

test('defaults and unsupported targets are silent no-ops', () => {
  assert.equal(createHaptics().pulse(1, 50), 0);
  const h = make([null, pad(), pad(rumble(undefined, ['trigger-rumble'])), pad(undefined, [{}])], [{ gamepad: null }, {}]);
  assert.equal(h.pulse(1, 50), 0);
  const odd = createHaptics({ getGamepads: () => { throw new Error('x'); }, getXRInputSources: () => 42 });
  assert.equal(odd.pulse(1, 50), 0);
});

test('clamps strength and duration, ignores non-finite input', () => {
  const a = rumble();
  const h = make([pad(a)]);
  assert.equal(h.pulse(5, 1000), 1);
  assert.deepEqual(a.calls[0], { type: 'dual-rumble', duration: 200, startDelay: 0, strongMagnitude: 1, weakMagnitude: 1 });
  h.pulse(0.25, 12.4);
  assert.equal(a.calls[1].duration, 12);
  assert.equal(a.calls[1].strongMagnitude, 0.25);
  for (const [s, d] of [[NaN, 50], [0.5, Infinity], [-1, 50], [0.5, -5], ['1', 50]]) assert.equal(h.pulse(s, d), 0);
  assert.equal(a.calls.length, 2);
});

test('prefers playEffect, falls back to legacy pulse, dedupes and bounds targets', () => {
  const shared = rumble();
  const old = legacy();
  const gp = pad(shared, [legacy()]);
  const h = make([gp, gp, pad(shared), pad(undefined, [old, old])], [{ gamepad: gp }]);
  assert.equal(h.pulse(0.5, 100), 2);
  assert.equal(shared.calls.length, 1);
  assert.equal(gp.hapticActuators[0].calls.length, 0);
  assert.deepEqual(old.calls, [[0.5, 100]]);
  assert.equal(make([], [{ gamepad: pad(rumble()) }]).pulse(1, 10), 1);
  assert.equal(make(Array.from({ length: 10 }, () => pad(undefined, [legacy(), legacy()]))).pulse(1, 10), 8);
  assert.equal(make(Array.from({ length: 10 }, () => pad(rumble()))).pulse(1, 10), 6);
});

test('rejected or throwing effects disable only that target', async () => {
  const bad = rumble(() => Promise.reject(err('NotSupportedError')));
  const fallback = legacy();
  const hidden = rumble(() => Promise.reject(err('InvalidStateError')));
  const thrower = rumble(() => { throw err('TypeError'); });
  const h = make([pad(bad, [fallback]), pad(hidden), pad(thrower)]);
  assert.equal(h.pulse(1, 50), 2);
  await flush();
  assert.equal(h.status().unsupported, 2);
  assert.equal(h.pulse(1, 50), 2);
  await flush();
  assert.equal(fallback.calls.length, 1);
  assert.equal(thrower.calls.length, 1);
  assert.equal(hidden.calls.length, 2);
  assert.equal(h.status().pending, 0);
});

test('disconnected gamepads are skipped', () => {
  const a = rumble();
  const gp = pad(a, undefined, false);
  assert.equal(make([gp], [{ gamepad: gp }]).pulse(1, 50), 0);
  assert.equal(a.calls.length, 0);
});
test('duplicate or absent devices in iterables cannot make sampling unbounded', () => {
  let samples=0;
  function* absent(){while(true){samples++;yield null;}}
  assert.equal(createHaptics({getGamepads:absent,getXRInputSources:absent}).pulse(1,10),0);
  assert.equal(samples,32);
});
test('host impact feedback respects Source preference, scrape gap, pause and disposal', async () => {
  let now=0;const phone=[],store=new Map([['haptics','off']]),button={setAttribute(){}};
  const d=deferred(),a=rumble(()=>d.promise);
  const h=new BrowserHaptics(button,{clock:()=>now,vibrate:p=>phone.push(p),storage:{getItem:k=>store.get(k),setItem:(k,v)=>store.set(k,v)},getGamepads:()=>[pad(a)]});
  h.gate(true);assert.equal(h.crash(20),false);h.setEnabled(true);assert.equal(store.get('haptics'),'on');assert.equal(a.calls.length,1);
  now=121;assert.equal(h.crash(20),true);assert.deepEqual(phone.at(-1),[60,30,40]);assert.equal(h.crash(7),false);
  h.gate(false);assert.equal(a.resets,1);assert.equal(phone.at(-1),0);now=500;assert.equal(h.crash(20),false);
  h.gate(true);assert.equal(h.crash(7),true);h.dispose();assert.equal(h.crash(20),false);assert.equal(phone.at(-1),0);
  d.reject(err('InvalidStateError'));await flush();assert.equal(unhandled,0);
});

test('stop resets only own unsettled effects; disable and dispose block work', async () => {
  const d1 = deferred();
  const d2 = deferred();
  const queue = [d1.promise, d2.promise];
  const a = rumble(() => queue.shift());
  const h = make([pad(a)]);
  h.pulse(1, 100);
  h.pulse(1, 100);
  d1.resolve('preempted');
  await flush();
  assert.equal(h.status().pending, 1);
  h.stop();
  h.stop();
  assert.equal(a.resets, 1);
  assert.equal(h.status().pending, 0);
  h.setEnabled(false);
  assert.equal(h.pulse(1, 100), 0);
  h.setEnabled(true);
  h.dispose();
  h.setEnabled(true);
  assert.equal(h.pulse(1, 100), 0);
  assert.deepEqual({ ...h.status() }, { enabled: false, disposed: true, pending: 0, unsupported: 0, lastTargets: 1 });
  d2.resolve('preempted');
  await flush();
  assert.equal(h.status().pending, 0);
});

test('settled effects are not reset; late settlement leaves no stale state or unhandled rejection', async () => {
  const a = rumble(() => Promise.resolve('preempted'));
  const h = make([pad(a)]);
  h.pulse(1, 50);
  await flush();
  h.stop();
  assert.equal(a.resets, 0);
  const d = deferred();
  const b = rumble(() => d.promise);
  b.reset = () => { b.resets++; return Promise.reject(err('InvalidStateError')); };
  const h2 = make([pad(b)]);
  h2.pulse(1, 50);
  h2.setEnabled(false);
  d.reject(err('NotSupportedError'));
  await flush();
  assert.equal(b.resets, 1);
  assert.equal(h2.status().pending, 0);
  assert.ok(Object.isFrozen(h2.status()));
  assert.equal(unhandled, 0);
});

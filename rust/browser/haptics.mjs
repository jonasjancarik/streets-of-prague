// haptics.mjs - dependency-free Gamepad / WebXR-gamepad haptics helper using public browser APIs only.
// Specified path (Gamepad ED): gamepad.vibrationActuator.playEffect('dual-rumble', params) and reset().
// Optional legacy path (Gamepad Extensions, unverified here): gamepad.hapticActuators[i].pulse(value, ms), feature-detected.
const MAX_GAMEPADS = 6;
const MAX_ACTUATORS = 8;
const MAX_MS = 200;
const empty = () => [];
const getter = (f) => (typeof f === 'function' ? f : empty);

function* items(get, limit) {
  let src;
  try { src = get(); } catch { return; }
  if (src == null || typeof src[Symbol.iterator] !== 'function') return;
  try { let n = 0; for (const value of src) { yield value; if (++n >= limit) break; } } catch { /* optional device disappeared */ }
}

export function createHaptics({ getGamepads, getXRInputSources, enabled = true } = {}) {
  let getPads = getter(getGamepads);
  let getXR = getter(getXRInputSources);
  let on = Boolean(enabled);
  let disposed = false;
  let seq = 0;
  let unsupportedCount = 0;
  let lastTargets = 0;
  const unsupported = new WeakSet();
  const pending = new Map(); // actuator -> token of OUR still-unsettled playEffect (max 8 entries)

  const isObj = (a) => a !== null && typeof a === 'object';
  const canEffect = (a) => isObj(a) && !unsupported.has(a) && typeof a.playEffect === 'function' &&
    !(a.effects && typeof a.effects.includes === 'function' && !a.effects.includes('dual-rumble'));
  const canPulse = (a) => isObj(a) && !unsupported.has(a) && typeof a.pulse === 'function';

  function markUnsupported(a, err) {
    const name = err && err.name;
    if ((name === 'NotSupportedError' || name === 'TypeError') && !unsupported.has(a)) {
      unsupported.add(a);
      unsupportedCount++;
    }
  }
  const untrack = (a, token) => { if (pending.get(a) === token) pending.delete(a); };
  function watch(p, a, token, mark) {
    try {
      if (p && typeof p.then === 'function') {
        p.then(() => untrack(a, token), (err) => { untrack(a, token); if (mark) markUnsupported(a, err); });
        return;
      }
    } catch { /* hostile thenable */ }
    untrack(a, token);
  }

  function targets() {
    const pads = new Set(); // identity dedupe: an XR gamepad may also appear in getGamepads()
    const add = (gp) => { if (isObj(gp) && gp.connected !== false) pads.add(gp); };
    for (const gp of items(getPads, 16)) { if (pads.size >= MAX_GAMEPADS) break; add(gp); }
    for (const src of items(getXR, 16)) { if (pads.size >= MAX_GAMEPADS) break; add(isObj(src) ? src.gamepad : null); }
    const out = new Map(); // actuator -> 'effect' | 'pulse', identity-deduplicated
    for (const gp of pads) {
      if (out.size >= MAX_ACTUATORS) break;
      try {
        const v = gp.vibrationActuator;
        if (canEffect(v)) { if (!out.has(v)) out.set(v, 'effect'); continue; }
        const list = gp.hapticActuators;
        const n = list && typeof list.length === 'number' ? Math.min(list.length, MAX_ACTUATORS) : 0;
        for (let i = 0; i < n && out.size < MAX_ACTUATORS; i++) {
          const a = list[i];
          if (canPulse(a) && !out.has(a)) out.set(a, 'pulse');
        }
      } catch { /* hostile getter: skip this gamepad */ }
    }
    return out;
  }

  function pulse(strength, durationMs) {
    if (!on || disposed || !Number.isFinite(strength) || !Number.isFinite(durationMs)) return 0;
    const s = Math.min(1, Math.max(0, strength));
    const d = Math.round(Math.min(MAX_MS, Math.max(0, durationMs)));
    if (s === 0 || d === 0) return 0; // zero is a no-op, not a stop
    let n = 0;
    for (const [a, kind] of targets()) {
      try {
        if (kind === 'effect') {
          const p = a.playEffect('dual-rumble', { duration: d, startDelay: 0, strongMagnitude: s, weakMagnitude: s });
          const token = ++seq;
          pending.delete(a);
          pending.set(a, token);
          if (pending.size > MAX_ACTUATORS) {
            const oldest = pending.keys().next().value;
            try { watch(oldest.reset(), oldest, 0, false); } catch { /* optional target disappeared */ }
            pending.delete(oldest);
          }
          watch(p, a, token, true);
        } else {
          watch(a.pulse(s, d), a, 0, true);
        }
        n++;
      } catch (err) {
        markUnsupported(a, err);
      }
    }
    lastTargets = n;
    return n;
  }

  function stop() {
    // Reset only actuators whose playEffect promise from this utility is still unsettled.
    for (const a of pending.keys()) {
      try { watch(a.reset(), a, 0, false); } catch { /* reset missing or threw */ }
    }
    pending.clear();
  }
  function setEnabled(value) {
    if (disposed) return;
    on = Boolean(value);
    if (!on) stop();
  }
  function dispose() {
    if (disposed) return;
    stop();
    disposed = true;
    on = false;
    getPads = getXR = empty;
  }
  const status = () => Object.freeze({ enabled: on, disposed, pending: pending.size, unsupported: unsupportedCount, lastTargets });
  return Object.freeze({ pulse, stop, setEnabled, dispose, status });
}

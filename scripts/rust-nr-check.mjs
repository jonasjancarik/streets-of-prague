// GPU integration check. Run once with a prepared worker and once with
// --missing to exercise the ordinary renderer after an unavailable runtime.
// node scripts/rust-nr-check.mjs --bin game.exe --map BANK --out DIR [--missing | --dlss-nr-preset full] [--render-tests TEST_EXE]
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { checkIn } from './game-lock.mjs';
import { command } from './rust-control.mjs';
import { confirmsPort } from './rust-portable-smoke.mjs';
import { defaultBank, pictureLog, sceneLaunch, verifyScene, waitForMachine } from './rust-scene.mjs';
import { pointer } from './rust-ui-pointer-check.mjs';

// Compare the visible pixels at native size, independently of the renderer's
// telemetry. The transient district title occupies the upper half.
function checkHud(out, name, hidden) {
  const require = createRequire(import.meta.url);
  const { PNG } = require(join(dirname(require.resolve('playwright-core/package.json')), 'lib/utilsBundle.js'));
  const load = suffix => PNG.sync.read(readFileSync(join(out, name + suffix + '.png')));
  const result = load('.nr-output');
  const final = load('');
  const { width, height } = final;
  assert.equal(result.width, width);
  assert.equal(result.height, height);
  let edgeChanges = 0, middleChanges = 0;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const i = 4 * (y * width + x);
    if (result.data[i] === final.data[i] && result.data[i + 1] === final.data[i + 1] &&
        result.data[i + 2] === final.data[i + 2]) continue;
    if (x > width / 4 && x < 3 * width / 4 && y > height / 2 && y < 3 * height / 4) middleChanges++;
    else edgeChanges++;
  }
  if (hidden) assert.equal(edgeChanges, 0, 'No-HUD capture differs from NR output');
  else assert(edgeChanges > 1000, 'HUD missing');
  assert.equal(middleChanges, 0, 'Unexpected differences inside the unobstructed scene');
  console.log(name, 'HUD pixels outside center', edgeChanges);
}

const str = { type: 'string' };
const { values: o } = parseArgs({ options: {
  menu: { type: 'boolean' }, 'menu-reload': str,
  bin: str, map: str, out: str, 'render-tests': str, missing: { type: 'boolean' }, 'dlss-nr-preset': str,
} });
const reload = o['menu-reload'];
const menu = o.menu || Boolean(reload);
if (menu) assert(!o.missing && !o['dlss-nr-preset']);
const preset = menu ? 'saved' : o['dlss-nr-preset'];
if (!menu && preset !== undefined) assert(!o.missing && ['full', 'lite'].includes(preset), 'Use full or lite without --missing');
assert(o.bin && o.out, 'Supply --bin PATH and a new --out DIR');
const root = resolve(import.meta.dirname, '..');
const main = dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'],
  { cwd: root, encoding: 'utf8' }).trim());
const bank = resolve(o.map ?? defaultBank(main));
const set = { bank, data: join(bank, 'praha_now'), assets: join(root, 'public') };
const options = { season: 175, life: true, trams: true, weather: 'clear', 'gpu-backend': 'vulkan' };
verifyScene(set, main, options);
const out = resolve(o.out);
mkdirSync(dirname(out), { recursive: true });
mkdirSync(out);
const place = JSON.parse(readFileSync(join(root, 'scripts/rust-look-spots.json'))).andel;
const { port, args } = await sceneLaunch({ save: join(out, 'profile'), place, hour: 14,
  quality: 'high', set, options, width: '1152', height: '720' });
if (reload) {
  const key = 'kv-' + Buffer.from('dlssNR').toString('hex') + '.json';
  writeFileSync(join(out, 'profile', key), readFileSync(join(resolve(reload), 'profile', key)));
}
args.push('--dlss-nr');
if (preset) args.push('--dlss-nr-preset', preset);
const env = { ...process.env, NO_COLOR: '1', RUST_LOG: pictureLog() + ',sop_render::dlss_nr=info', SOP_NR_TIMINGS: '1' };
if (o.missing) {
  env.SOP_NR_HOME = join(out, 'absent-worker');
  delete env.SOP_NR_CAPTURE;
} else {
  env.SOP_NR_CAPTURE = '1';
}
await waitForMachine();
const slot = await checkIn('bench', o.missing ? 'DLSS NR fallback' : 'DLSS NR resize');
let log = '', child, done;
try {
  await slot.take();
  if (o['render-tests']) {
    const test = 'dlss_nr::motion::tests::vulkan_depth_and_motion_pixels';
    const output = execFileSync(resolve(o['render-tests']), ['--exact', test, '--ignored', '--nocapture'],
      { cwd: root, encoding: 'utf8', windowsHide: true, timeout: 90_000, stdio: ['ignore', 'pipe', 'inherit'] });
    console.log(output.trim());
    assert(output.includes('1 passed'), 'NR Vulkan test was not found in the supplied test binary');
  }
  child = spawn(resolve(o.bin), args, { cwd: root, windowsHide: true, env });
  for (const pipe of [child.stdout, child.stderr]) pipe.on('data', data => { log += data; });
  done = new Promise(resolve => {
    child.once('error', error => { log += String(error); });
    child.once('close', resolve);
  });
  const until = Date.now() + 420_000;
  const check = () => {
    if (child.exitCode !== null || Date.now() >= until) throw Error('Game ended or timed out\n' + log.slice(-900));
    if (!o.missing && log.includes('DLSS NR disabled')) throw Error('NR stopped\n' + log.slice(-900));
  };
  while (!confirmsPort(log, port)) { check(); await delay(100); }
  const call = async request => {
    for (;;) {
      check();
      try { return await command(request, port); } catch (e) {
        if (request.op !== 'status' || !/timeout|restoring/.test(e.message)) throw e;
        await delay(200);
      }
    }
  };
  const wait = async (label, condition, timeout = 60_000) => {
    const start = Date.now();
    for (;;) {
      const s = await call({ op: 'status' });
      if (s.failure) throw Error(JSON.stringify(s.failure));
      if (condition(s)) return s;
      if (Date.now() - start > timeout) throw Error(`Timed out waiting for ${label}, panel=${s.pointer_ui?.panel}, paused=${s.game?.paused}`);
      await delay(150);
    }
  };
  const step = count => call({ op: 'step', input: {}, dt: 1 / 60, count });
  const capture = async (name, size, offset = 0, hidden = false) => {
    const began = Date.now();
    const marker = o.missing ? 'DLSS NR disabled' : 'DLSS NR Vulkan pre-HUD frame';
    while (!log.slice(offset).includes(marker)) {
      if (Date.now() - began > 60_000) throw Error('Missing result for ' + name);
      await step(3);
      await delay(80);
    }
    await step(24);
    if (name === 'walking') {
      // Explicit simulation steps let the camera move before the capture
      // request redraws that exact pose. Check the preceding motion plane.
      for (let i = 0; i < 6; i++) {
        await call({ op: 'step', input: { aim: { h: Math.PI / 2, mag: 0.6 } }, dt: 1 / 60, count: 3 });
      }
    }
    for (;;) {
      try { await call({ op: 'capture', path: join(out, name + '.png'), hide_hud: hidden }); break; }
      catch (e) {
        if (!/preparing|preparation pending|not ready for capture/.test(e.message) || Date.now() - began > 75_000) throw e;
        await step(6);
      }
    }
    const frame = JSON.parse(readFileSync(join(out, name + '.json')));
    assert.deepEqual(frame.size, [1152, 720]);
    assert(Boolean(frame.hud_omitted) === hidden && frame.shared_lighting?.active);
    if (!o.missing) {
      assert.deepEqual(frame.dlss_nr?.size, size);
      assert(frame.dlss_nr.rgb_mae > 0 && frame.dlss_nr.geometry_pixels > 0);
      const live = frame.shared_lighting.dlss_nr;
      assert.equal(live?.direct_preset ?? null, preset ? (preset === 'full' ? 1 : 2) : null);
      assert(live?.active && !live.failed && live.frames >= frame.dlss_nr.frame, JSON.stringify(live));
      assert.deepEqual(live.extent, size);
      if (name === 'walking') {
        const motion = frame.dlss_nr.previous_motion;
        assert(motion?.moving_pixels > 0 && motion.max_motion_px > 0.05, JSON.stringify(motion));
        assert(live.peak_moving > 0);
      }
      if (name === 'initial' || hidden) checkHud(out, name, hidden);
      console.log(name, live);
    } else {
      assert(frame.shared_lighting.dlss_nr?.failed && !frame.shared_lighting.dlss_nr.active);
    }
    console.log(name, frame.dlss_nr ?? 'original world with HUD');
    return frame.shared_lighting.dlss_nr;
  };
  await wait('loaded scene', s => s.ready && s.graphics.ready && s.ground_ready && s.physics.ready &&
    s.physics.r2_ready && !s.streaming?.required_missing && s.streaming?.fine_ready >= 9, 240_000);
  await call({ op: 'view', view: 'eye' });
  await step(90);
  if (menu) {
    const ui = pointer(call);
    const status = () => call({ op: 'status' });
    const checkValues = async (preset, strengths) => {
      const s = await status();
      assert.equal(s.graphics_mode, 'enhanced');
      assert.deepEqual(s.settings.neural, { preset, strengths });
      console.log(s.settings.neural, s.settings.last);
    };
    const picture = async (name, preset, strengths) => {
      await checkValues(preset, strengths);
      await delay(800);
      await step(8);
      await call({ op: 'capture', path: join(out, name + '.png') });
      const frame = JSON.parse(readFileSync(join(out, name + '.json')));
      const nr = frame.shared_lighting.dlss_nr;
      assert.deepEqual(nr.strengths, strengths);
      assert.equal(nr.suspended, preset === null);
      assert(!nr.failed && nr.active === (preset !== null));
      if (preset) {
        assert.equal(nr.direct_preset, preset);
        console.log(name, frame.dlss_nr.rgb_mae);
      }
    };
    const max = [100, 100, 100, 100], custom = [80, 70, 55, 100];
    if (reload) {
      await picture('restored', 1, custom);
    } else {
      await picture('lite', 2, max);
      await call({ op: 'pause_menu', action: 'toggle' });
      await ui.ready('pause');
      await ui.settings('Overview', 'Graphics', 'ImageQuality', 'Neural');
      await picture('menu', 2, max);
      for (const [i, row] of ['NrIntensity','NrStructure','NrTone','NrSkin'].entries()) {
        await ui.row(row, 'decrease');
        const levels = [...max]; levels[i] = 95;
        await checkValues(2, levels);
        await ui.row(row, 'increase');
      }
      await ui.row('NrIntensity');
      await picture('zero', 2, [0,100,100,100]);
      await ui.row('NrReset');
      await checkValues(2, max);
      await ui.row('NrModel', 'decrease');
      await picture('off', null, max);
      await ui.row('NrModel');
      await picture('lite-again', 2, max);
      await ui.row('NrModel');
      await picture('full', 1, max);
      await ui.row('NrProfile', 'decrease');
      await picture('realistic', 1, [90,90,75,100]);
      await ui.row('NrProfile', 'decrease');
      await picture('natural', 1, [80,70,60,100]);
      await ui.row('NrTone', 'decrease');
      await picture('custom', 1, custom);
      await ui.game('settings');
      await ui.close('pause');
      await wait('play', s => !s.game.paused && s.pointer_ui.panel === 'none');
      await call({ op: 'view', view: 'overhead' });
      await picture('overhead', 1, custom);
    }
  } else {
  await capture('initial', [1152, 720]);
  if (o.missing) {
    await call({ op: 'view', view: 'overhead' });
    await capture('fallback-overhead', [1152, 720]);
    assert.equal(log.match(/DLSS NR disabled/g)?.length, 1);
    assert(!log.includes('DLSS NR Vulkan pre-HUD frame') && log.includes('prepare-live.ps1'));
  } else {
    await capture('no-hud', [1152, 720], 0, true);
    await capture('walking', [1152, 720]);
    const ui = pointer(call);
    for (const [direction, name, size] of [
      ['increase', 'scaled', [864, 540]], ['decrease', 'restored', [1152, 720]],
    ]) {
      await call({ op: 'pause_menu', action: 'toggle' });
      await ui.ready('pause');
      await ui.settings('Overview');
      const offset = log.length;
      for (let i = 1; i <= 3; i++) {
        await ui.row('Sharpness', direction);
        await wait(name + ' scale ' + i, s => s.settings.graphics.view.sharpness === (direction === 'increase' ? i : 3 - i));
      }
      await ui.game('settings');
      await ui.close('pause');
      await wait('unpaused', s => !s.game.paused && s.pointer_ui.panel === 'none');
      const state = await capture(name, size, offset);
      assert(state.resets >= (name === 'scaled' ? 2 : 3));
    }
    // Same-size depth rebindings change history without replacing the worker.
    // Recreate only this test game's device at 1x, as in the AA recovery test.
    for (const samples of [1, 4]) {
      await call({ op: 'pause_menu', action: 'toggle' });
      await ui.ready('pause');
      const before = await ui.settings('Overview', 'Graphics', 'ImageQuality');
      const aa = s => s.settings.graphics.antialiasing;
      const credit = s => {
        const q = s.settings.graphics.resolution;
        assert.equal(q.current_credit[1], q.target_owned_gpu_bytes, 'Unfunded NR target');
        assert.deepEqual(q.display_extent, [1152, 720]);
        assert.deepEqual(q.render_extent, [1152, 720]);
      };
      assert(aa(before).live_ready);
      assert.notEqual(aa(before).physical_samples, samples);
      const offset = log.length;
      await ui.row('Antialiasing');
      const changed = await wait('AA ' + samples, s => aa(s).physical_samples === samples);
      credit(changed);
      await ui.game('settings');
      await ui.close('pause');
      await wait('unpaused', s => !s.game.paused && s.pointer_ui.panel === 'none');
      const active = await capture('aa-' + samples, [1152, 720], offset);
      assert(log.slice(offset).includes('"samples":' + samples), 'Wrong NR depth binding');
      if (samples === 1) {
        await call({ op: 'pause_menu', action: 'toggle' });
        await ui.ready('pause');
        const paused = await ui.settings('Overview', 'Graphics', 'ImageQuality');
        const recoveryOffset = log.length;
        await call({ op: 'gpu_destroy' });
        const restored = await wait('test window GPU recovery', s => s.graphics.ready &&
          !s.graphics.initializing && s.graphics.generation > paused.graphics.generation &&
          s.settings?.graphics?.antialiasing?.live_ready, 120_000);
        assert.equal(aa(restored).physical_samples, 1);
        assert.equal(restored.physics.epoch, paused.physics.epoch);
        credit(restored);
        await ui.game('settings');
        await ui.close('pause');
        await wait('unpaused', s => !s.game.paused && s.pointer_ui.panel === 'none');
        const recovered = await capture('recovered-1', [1152, 720], recoveryOffset);
        assert.equal(recovered.sessions, 1);
        assert(recovered.resets >= 1 && active.sessions >= 3);
      } else {
        assert.equal(active.sessions, 1);
        assert(active.resets >= 2);
      }
    }
  }
  }
  await call({ op: 'shutdown' });
  assert.equal(await Promise.race([done, delay(15_000, 'timeout', { ref: false })]), 0);
  assert(!/uncaptured GPU error|DeviceLost|panicked at|stack overflow/.test(log));
  if (!o.missing) {
    assert(!log.includes('DLSS NR disabled'));
    if (preset) assert(log.includes('DLSS NR in-process Vulkan 310.9.16'));
    const created = (log.match(/CreateFeature1 = 0x00000001/g) ?? []).length;
    assert(created >= (reload ? 1 : menu ? 3 : 4));
    assert.equal((log.match(/ReleaseFeature = 0x00000001/g) ?? []).length, created);
  }
  console.log('Passed');
} finally {
  if (child && child.exitCode === null) child.kill();
  if (done) await done;
  slot.out();
  writeFileSync(join(out, 'run.log'), log);
}

// Live street comparison with a private save and one game at a time.
// node scripts/rust-compare.mjs --baseline old.exe --candidate new.exe --mode quick
// node scripts/rust-compare.mjs --baseline old.exe --candidate new.exe --startup-only --trams --river
// node scripts/rust-compare.mjs --baseline old.exe --control --mode thorough --hours 14,22
// node scripts/rust-compare.mjs --baseline game.exe --candidate game.exe --dlss-nr --mode quick
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as delay } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { checkIn } from './game-lock.mjs';
import { command } from './rust-control.mjs';
import { confirmsPort } from './rust-portable-smoke.mjs';
import { defaultBank, sceneBackend, sceneLaunch, verifyScene, waitForMachine, walkingLens } from './rust-scene.mjs';
import { fileHash } from './rust-test-assets.mjs';
import { measure, pairs, report, startup } from './rust-compare-report.mjs';

const root = resolve(import.meta.dirname, '..');
const read = file => JSON.parse(readFileSync(file, 'utf8'));
const write = (file, value) => writeFileSync(file, JSON.stringify(value, null, 2));
const string = { type: 'string' };

export function plan(args) {
  const { values: o } = parseArgs({ args, options: {
    baseline: string, candidate: string, control: { type: 'boolean' }, 'dry-run': { type: 'boolean' },
    mode: string, out: string, spot: string, hours: string, views: string, size: string,
    quality: string, map: string, assets: string, 'baseline-assets': string, weather: string, reflections: string, ao: string, fov: string,
    trams: { type: 'boolean' }, river: { type: 'boolean' }, 'gpu-backend': string, 'startup-only': { type: 'boolean' },
    'solstice-gi': { type: 'boolean' },
    'dlss-nr': { type: 'boolean' },
    'nr-vs-worker': string,
    'emissive-voxels': { type: 'boolean' },
    'window-spill': { type: 'boolean' },
    'window-shadows': { type: 'boolean' },
    'shop-view': { type: 'boolean' },
    'solstice-full': string, 'full-only': { type: 'boolean' },
    reverse: { type: 'boolean' },
  } });
  assert(o.baseline && Boolean(o.candidate) !== Boolean(o.control), 'Supply --baseline PATH and either --candidate PATH or --control');
  const mode = o.mode ?? 'quick', spot = o.spot ?? 'borivojova', quality = o.quality ?? 'high';
  const size = o.size ?? '1600x900', views = (o.views ?? 'eye,overhead').split(',');
  if (o['baseline-assets']) {
    assert(!o.control && !o['emissive-voxels'], 'Use one asset set for same-build comparisons');
  }
  const hours = (o.hours ?? '14').split(',').map(h => h.trim() ? Number(h) : NaN);
  assert(['quick','thorough'].includes(mode), 'Use --mode quick or thorough');
  assert(['lowest','low','medium','high','ultra'].includes(quality) && /^[1-9]\d*x[1-9]\d*$/.test(size), 'Invalid quality or size');
  assert(hours.every(h => h >= 0 && h < 24) && new Set(hours).size === hours.length, 'Invalid hours');
  assert(views.every(v => ['eye','overhead'].includes(v)) && new Set(views).size === views.length, 'Invalid views');
  const places = read(join(root, 'scripts/rust-look-spots.json'));
  assert(Object.hasOwn(places, spot), `Unknown spot ${spot}`);
  const order = mode === 'quick' ? (o.reverse ? 'BA' : 'AB') : (o.reverse ? 'BAAB' : 'ABBA');
  const runs = hours.flatMap(hour => [...order].map(c => ({ hour, role: c === 'A' ? 'baseline' : 'candidate' })));
  const weather = o.weather ?? 'clear';
  assert(['clear','cloudy','rain','storm','mist','snow'].includes(weather), 'Invalid weather');
  assert(o.reflections === undefined || ['none','lights','mirror'].includes(o.reflections), 'Invalid reflections');
  assert(o.ao === undefined || ['off','on','1','2','3','street'].includes(o.ao), 'Invalid ambient shading');
  const startupFrames = o['startup-only'] ? 900 : 0;
  const settings = { mode, spot, quality, size, hours, startupFrames, river: Boolean(o.river),
    views: startupFrames ? [] : views, laps: startupFrames ? 0 : mode === 'quick' ? 1 : 4,
    'gpu-backend': sceneBackend(o['gpu-backend']),
    life: true, weather, reflections: o.reflections, ao: o.ao, trams: Boolean(o.trams || places[spot].trams), season: 175 };
  const fov = walkingLens(o.fov ?? places[spot].fov);
  if (o['nr-vs-worker'] !== undefined) {
    assert(o['dlss-nr'] && ['full', 'lite'].includes(o['nr-vs-worker']), 'Use --dlss-nr --nr-vs-worker full or lite');
    settings.nrVsWorker = o['nr-vs-worker'];
  }
  if (o['dlss-nr']) {
    assert(!o.control && !startupFrames && settings['gpu-backend'] !== 'dx12',
      'NR requires a Vulkan walking comparison with a candidate');
    assert(!o['baseline-assets'] && !o['emissive-voxels'] && !o['solstice-gi'] && !o['solstice-full'],
      'Keep the same assets and lighting in both NR runs');
    settings.dlssNr = true;
    settings['gpu-backend'] = 'vulkan';
  }
  if (o['window-shadows']) {
    assert(o['emissive-voxels'] && o['shop-view'] && !o.control && !o['window-spill'], 'Compare window shadows separately from window spill');
    settings.windowShadows = true;
  }
  if (o['window-spill']) {
    assert(o['emissive-voxels'] && o['shop-view'] && !o.control, 'Window spill requires a modelled shop comparison');
    settings.windowSpill = true;
  }
  if (o['shop-view']) {
    assert((o['emissive-voxels'] || o['baseline-assets']) && !startupFrames && /^(bistro|books|pharmacy)-/.test(spot),
      'Use --shop-view with --emissive-voxels or --baseline-assets and a modelled shop preset');
    settings.shopView = true;
    settings.laps = 0;
  }
  if (o['emissive-voxels']) {
    assert(!startupFrames && !o['solstice-full'] && !o['solstice-gi'] && views.includes('eye'),
      'Emissive voxels require a street walk with native GI');
    settings.emissiveVoxels = true;
    settings.voxelControl = Boolean(o.control);
  }
  assert(!o['full-only'] || o['solstice-full'], '--full-only requires --solstice-full');
  if (o['solstice-full']) {
    assert(!o.control && !startupFrames && !o['solstice-gi'] && views[0] === 'eye');
    assert(['lit','no-gi','unlit','clusters','voxels','diffuse'].includes(o['solstice-full']));
    settings.solsticeFull = o['solstice-full'];
    if (o['full-only']) settings.fullOnly = true;
  }
  if (o['solstice-gi']) {
    assert(!o.control, 'Supply a candidate binary for Solstice GI');
    settings.solsticeGi = true;
  }
  if (fov !== undefined) settings.fov = fov;
  return { o, settings, place: places[spot], runs: settings.fullOnly ? runs.filter(r => r.role === 'candidate') : runs };
}

function snapshot(s) {
  return { frame: s.frames, view: s.game.view, x: s.game.walker.x, y: s.game.walker.y,
    light: s.indirect_light, walls: s.close_facades?.visible_walls, cars: s.parking?.live?.accepted, clock: s.progress?.clock };
}

async function waitFor(call, condition, label, timeout = 120_000) {
  const until = Date.now() + timeout;
  let last;
  do {
    const s = await call({ op: 'status' });
    if (s.failure || s.tile_errors?.length) throw Error(JSON.stringify(s.failure ?? s.tile_errors.slice(0, 1)));
    if (condition(s)) return s;
    last = { frame: s.frames, missing: s.streaming?.required_missing, fine: s.streaming?.fine_ready,
      cars: s.parking?.live?.accepted, wait: s.parking?.wait, fronts: s.close_facades?.visible_walls };
    await delay(300);
  } while (Date.now() < until);
  throw Error('Timed out waiting for ' + label + ' ' + JSON.stringify(last));
}

function ready(s, view) {
  const c = s.close_facades;
  return s.ready && s.ground_ready && s.game.view === view && s.streaming?.required_missing === 0 &&
    s.parking?.live?.accepted > 0 && (view === 'overhead' || (c && !c.pending_jobs &&
    c.visible_walls >= Math.min(c.high_walls, c.considered_interest)));
}

// Aim is camera-relative at eye height and world-relative from above.
// Follow a short stretch of pavement both ways with continuous live input.
async function walk(call, first, heading, laps) {
  let walker = first;
  for (let lap = 0; lap < laps; lap++) for (const metres of [2,0,2,0]) {
    const until = Date.now() + 6000;
    for (;;) {
      const dx = first.x + metres * Math.cos(heading) - walker.x;
      const dy = first.y + metres * Math.sin(heading) - walker.y;
      const distance = Math.hypot(dx, dy);
      if (distance < .34) break;
      if (Date.now() >= until) {
        const s = await call({ op: 'status' });
        throw Error('Could not reach the next walking target. ' + JSON.stringify({
          ...snapshot(s), remaining: distance, missing: s.streaming?.required_missing, wait: s.parking?.wait,
        }));
      }
      let h = Math.atan2(dy, dx), mag = Math.min(.74, distance * .7);
      if (first.view === 'eye') {
        const d = h - walker.h, forward = Math.cos(d) / (Math.cos(d) > 0 ? 3.6 : 2), side = Math.sin(d) / 3;
        h = Math.atan2(forward, -side);
        mag = Math.min(.88, mag * 2.35 * Math.hypot(forward, side));
      }
      const s = await call({ op: 'input', input: { aim: { h, mag } } });
      walker = s.game.walker;
      await delay(160);
    }
  }
  const last = await call({ op: 'status' });
  await call({ op: 'input', input: {} });
  assert(ready(last, first.view), 'Incomplete scene at end of walk');
  return snapshot(last);
}

async function driveViews(call, ctx) {
  const { settings, place, out, name } = ctx;
  const heading = (90 - place.at[2]) * Math.PI / 180;
  await waitFor(call, s => s.ready && s.graphics?.ready && s.ground_ready && s.physics?.r2_ready &&
    s.streaming?.required_missing === 0 && s.streaming?.fine_ready >= 9, 'city loading', 240_000);
  await delay(8000);
  const windows = [];
  for (const view of settings.views) {
    await call({ op: 'view', view });
    if (view === 'eye') {
      const s = await call({ op: 'status' });
      const turn = heading - s.game.walker.h;
      await call({ op: 'orbit', yaw: Math.atan2(Math.sin(turn), Math.cos(turn)), pitch: place.pitch ?? -.06, fov: settings.fov });
    }
    await delay(2500);
    if (view === 'eye' && ctx.fullReady) {
      const deadline = Date.now() + 120000;
      while (!ctx.fullReady()) {
        assert(Date.now() < deadline, 'Full Solstice never drew a frame');
        await delay(250);
      }
      await delay(1600);
    }
    const settled = () => waitFor(call, s => ready(s, view), view + ' fronts and population');
    let readyState = await settled();
    if (settings.windowShadows || ctx.editions) {
      const deadline = Date.now() + 90000;
      for (;;) {
        await delay(2400);
        const next = await settled();
        if (next.parking.live.accepted === readyState.parking.live.accepted &&
            (!settings.windowShadows || view !== 'eye' || snapshot(next).light.active)) break;
        assert(Date.now() < deadline, 'Shop census or lighting did not settle');
        readyState = next;
      }
    }
    if (view === 'eye' && settings.fov !== undefined) {
      assert(Math.abs(readyState.camera?.fov - settings.fov) < .01, 'This build did not apply the requested walking lens');
    }
    const shot = name + '-' + view + '.png';
    await call({ op: 'capture', path: join(out, shot) });
    if (settings.nrVsWorker) {
      const state = read(join(out, name + '-' + view + '.json')).shared_lighting.dlss_nr;
      assert(state?.active && !state.failed && state.extent.join('x') === settings.size, 'NR inactive or scaled');
      const preset = ctx.role === 'baseline' ? null : settings.nrVsWorker === 'full' ? 1 : 2;
      assert.equal(state.direct_preset ?? null, preset, 'Wrong NR mode');
    }
    await delay(1000);
    if ((settings.emissiveVoxels || ctx.editions) && !settings.shopView) {
      // The first steps can cross a streaming boundary. Exercise the path
      // before timing it, retaining all readiness checks on the measured lap.
      const warm = await settled();
      await walk(call, { ...snapshot(warm), h: warm.game.walker.h }, heading, 1);
      await delay(1200);
    }
    const s = await settled(), first = snapshot(s);
    first.h = s.game.walker.h;
    if (settings.shopView) await delay(7000);
    const last = settings.shopView ? snapshot(await settled()) : await walk(call, first, heading, settings.laps);
    windows.push({ view, first, last, shot });
    if (settings.shopView && view === 'eye') {
      await call({ op: 'orbit', yaw: 0, pitch: -.58, fov: settings.fov });
      await delay(1300);
      await call({ op: 'capture', path: join(out, name + '-sill.png') });
      if (settings.windowShadows) {
        await call({ op: 'orbit', yaw: .55, pitch: -.58, fov: settings.fov });
        await delay(1200);
        await call({ op: 'capture', path: join(out, name + '-side.png') });
        await call({ op: 'view', view: 'third' });
        const third = await waitFor(call, state => ready(state, 'third'), 'third-person shadow check');
        const turn = heading - third.game.walker.h;
        const side = settings.spot === 'bistro-sun' ? 1.65 : .45;
        await call({ op: 'orbit', yaw: Math.atan2(Math.sin(turn), Math.cos(turn)) + side, pitch: -.58 });
        await delay(1800);
        await call({ op: 'capture', path: join(out, name + '-third.png') });
      }
    }
    write(join(out, name + '-windows.json'), windows);
    console.log(`  ${view} frames ${first.frame}–${last.frame}, ${first.cars} parked, ${first.walls} detailed fronts`);
  }
  return windows;
}

export function buildStamp(path) {
  const shop = join(dirname(realpathSync(path)), 'shop-textures-v1.bc3');
  return { path: resolve(path), hash: fileHash(path), shopTextures: existsSync(shop) ? fileHash(shop) : null };
}

async function run(ctx) {
  const { name, out, build, settings, place, hour, set } = ctx;
  assert.deepEqual(buildStamp(build.path), build, 'Binary or shop textures changed before launch');
  const save = join(out, name + '-save'), metrics = join(out, name + '-metrics.json');
  const [width,height] = settings.size.split('x');
  const { port, args } = await sceneLaunch({ save, metrics, place, hour, set, options: settings, width, height, quality: settings.quality });
  const nr = settings.dlssNr && (Boolean(settings.nrVsWorker) || ctx.role === 'candidate');
  if (nr) args.push('--dlss-nr');
  if (settings.nrVsWorker && ctx.role === 'candidate') args.push('--dlss-nr-preset', settings.nrVsWorker);
  const child = spawn(build.path, args, { cwd: root, windowsHide: true, env: { ...process.env,
    ...(nr ? { SOP_NR_TIMINGS: '1' } : {}),
    ...(settings.emissiveVoxels ? {
      SOP_PROBE_GI: '1', SOP_SOLSTICE_GI: '0', SOP_LOCAL_LIGHT: 'on', SOP_FULL: 'off',
      SOP_EMISSIVE_VOXELS: settings.windowShadows || settings.windowSpill || (!settings.voxelControl && ctx.role === 'candidate') ? '1' : '0',
      SOP_WINDOW_SPILL: settings.windowSpill && ctx.role === 'baseline' ? '0' : '1',
      SOP_WINDOW_SHADOWS: settings.windowShadows && ctx.role === 'candidate' ? '1' : '0',
    } : {}),
    ...(settings.solsticeFull ? { SOP_SOLSTICE_GI: '0', SOP_LAB_HOUR: String(hour),
      SOP_PROBE_GI: ctx.role === 'candidate' ? '0' : '1',
      SOP_FULL: ctx.role === 'candidate' ? settings.solsticeFull : 'off' } : {}),
    ...(settings.solsticeGi ? { SOP_SOLSTICE_GI: ctx.role === 'candidate' ? '1' : '0' } : {}),
    NO_COLOR: '1', RUST_LOG: 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn' } });
  let log = '', ended = false, failure;
  for (const io of [child.stdout, child.stderr]) io.on('data', chunk => { log += chunk; });
  const done = new Promise(resolve => {
    child.once('error', e => { failure = e; });
    child.once('close', code => { ended = true; resolve(code); });
  });
  const stop = () => { if (!ended) child.kill(); };
  process.once('exit', stop);
  const deadline = AbortSignal.timeout(420_000);
  deadline.addEventListener('abort', stop, { once: true });
  const call = request => command(request, port, { signal: deadline });
  let windows = [];
  try {
    if (!settings.startupFrames) {
      while (!confirmsPort(log, port)) {
        if (ended) throw failure ?? Error('Game exited during startup: ' + log.slice(-500));
        await delay(100, undefined, { signal: deadline });
      }
      if (settings.solsticeFull && ctx.role === 'candidate') ctx.fullReady = () => {
        if (ended) throw Error(log.slice(-900));
        return log.includes('Solstice full frame');
      };
      if (nr) {
        const until = Date.now() + 150_000;
        while (!log.includes('DLSS NR Vulkan pre-HUD frame')) {
          if (ended || log.includes('DLSS NR disabled') || Date.now() > until) throw Error('NR did not start in ' + name);
          await delay(200, undefined, { signal: deadline });
        }
      }
      windows = await driveViews(call, ctx);
      await call({ op: 'shutdown' });
    }
    assert.equal(await done, 0, failure?.message ?? 'Game did not exit cleanly: ' + log.slice(-500));
  } finally {
    stop();
    await done;
    process.off('exit', stop);
    deadline.removeEventListener('abort', stop);
    writeFileSync(join(out, name + '.log'), log);
  }
  assert.deepEqual(buildStamp(build.path), build, 'Binary or shop textures changed during run');
  if (settings.dlssNr) {
    assert.equal(log.includes('DLSS NR Vulkan pre-HUD frame'), nr, 'NR activation mismatch in ' + name);
    assert(!/DLSS NR disabled|uncaptured GPU error|DeviceLost/.test(log), 'NR failed in ' + name);
  }
  if (settings.solsticeGi) assert.equal(log.includes('Solstice screen GI active'), ctx.role === 'candidate',
    'Solstice activation mismatch in ' + name);
  const trace = read(metrics);
  assert(!log.includes('uncaptured GPU error'), 'Invalid GPU commands in ' + name);
  if (settings.emissiveVoxels) {
    const active = settings.windowShadows || settings.windowSpill || (!settings.voxelControl && ctx.role === 'candidate');
    const eye = windows.find(w => w.view === 'eye');
    assert(eye.first.light.active && eye.last.light.active, 'Native bounce inactive');
    const updates = log.split('\n').filter(l => l.includes('Emissive voxels updated')).map(l => JSON.parse(l).fields);
    assert.equal(updates.some(f => f.emitters > 0), active, 'Voxel activation mismatch in ' + name);
    if (settings.windowShadows) {
      assert(updates.some(f => f.pavement_peak > 0), 'No lit glass in ' + name);
      assert.equal(log.includes('Window shadow drawn'), ctx.role === 'candidate', 'Shadow pass mismatch in ' + name);
    }
    if (settings.windowSpill) {
      assert.equal(updates.some(f => f.glass_triangles > 0), ctx.role === 'candidate', 'Glass geometry mismatch in ' + name);
      if (ctx.role === 'candidate' && settings.spot.startsWith('bistro-') && hour === 22) {
        assert(updates.some(f => f.pavement_peak > 0), 'No light from the bistro panes');
      }
    }
    if (active && settings.shopView) {
      const trade = { bistro: 'noodle', books: 'book', pharmacy: 'pharmacy' }[settings.spot.split('-')[0]];
      assert(updates.some(f => f[trade + '_goods'] > 0), 'Missing modelled merchandise for ' + trade);
    }
  }
  if (settings.solsticeFull && ctx.role === 'candidate') {
    const fields = log.split('\n').filter(l => l.includes('"message":"Solstice full ')).map(l => JSON.parse(l).fields);
    assert(fields.some(f => f.mode === settings.solsticeFull && f.clusters > 0 && f.pages > 0), 'Missing virtual scene');
    for (const w of windows) assert(fields.some(f => {
      const frame = Number(f.frame?.match(/Some\((\d+)\)/)?.[1]);
      return frame >= w.first.frame && frame <= w.last.frame && f.clusters > 0;
    }), 'No Solstice geometry during ' + w.view);
  }
  assert.equal(trace.metadata.data_built, ctx.inputs.map.built, 'Unexpected map edition');
  const nrGpu = [...log.matchAll(/NR GPU session frames=(\d+) p50_ms=([\d.]+) p95_ms=([\d.]+) dropped=(\d+) clipped=(\d+)/g)]
    .map(([, frames, p50, p95, dropped, clipped]) => ({ frames: +frames, p50: +p50, p95: +p95, dropped: +dropped, clipped: +clipped }));
  return { name, role: ctx.role, hour, adapter: trace.metadata.adapter, present: trace.metadata.present, startup: startup(trace, settings),
    ...(nr ? { nrGpu } : {}),
    usedShopTextures: log.includes('using prebuilt shop textures'),
    windows: windows.map(w => measure(trace, w, settings)) };
}

async function main() {
  const { o, settings, place, runs } = plan(process.argv.slice(2));
  const shared = dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim());
  const bank = resolve(o.map ?? defaultBank(shared));
  const set = { bank, data: join(bank, 'praha_now'), assets: resolve(o.assets ?? join(root, 'public')), ao: settings.ao };
  const inputs = verifyScene(set, shared, settings);
  // Castle geometry and light maps are versioned with each renderer.
  const baselineSet = o['baseline-assets'] ? { ...set, assets: resolve(o['baseline-assets']) } : set;
  const skyline = () => [baselineSet, set].map(({assets}) => ({
    assets, geometry: fileHash(join(assets, 'hradcany-horizon.glb')), lights: fileHash(join(assets, 'hradcany-lights.webp')),
  }));
  const editions = baselineSet === set ? null : skyline();
  if (editions) {
    assert.deepEqual(verifyScene(baselineSet, shared, settings), inputs, 'Baseline scene inputs differ');
  }
  const baseline = buildStamp(o.baseline);
  const builds = { baseline, candidate: o.control ? baseline : buildStamp(o.candidate) };
  if (settings.dlssNr) assert.deepEqual(builds.baseline, builds.candidate, 'Use one binary for the NR comparison');
  if (settings.emissiveVoxels) assert.deepEqual(builds.baseline, builds.candidate, 'Use the same binary for the voxel comparison');
  const result = { settings, builds, set, editions, inputs, place, started: new Date().toISOString(), runs: [], comparisons: [], complete: false };
  if (o['dry-run']) { console.log(JSON.stringify({ ...result, plan: runs }, null, 2)); return; }
  const out = resolve(o.out ?? join(root, 'docs/evidence', 'rust-compare-' + Date.now()));
  mkdirSync(dirname(out), { recursive: true });
  mkdirSync(out);
  console.log(`Writing ${runs.length} runs to ${out}`);
  await waitForMachine();
  const slot = await checkIn('bench', 'rust-compare ' + settings.spot);
  const save = () => {
    write(join(out, 'results.json'), result);
    writeFileSync(join(out, 'report.md'), report(result));
  };
  try {
    save();
    await slot.take();
    for (const [i, spec] of runs.entries()) {
      // Another build can consume the map reservation while we queue or walk.
      await waitForMachine();
      const name = (i + 1) + '-' + spec.role;
      console.log(`${name} ${spec.hour}h`);
      const current = spec.role === 'baseline' ? baselineSet : set;
      if (editions) assert.deepEqual(skyline(), editions, 'Skyline assets changed');
      assert.deepEqual(verifyScene(current, shared, settings), inputs, 'Scene data changed');
      const record = await run({ ...spec, name, out, build: builds[spec.role], settings, place, set: current, inputs, editions });
      result.runs.push(record);
      if (!settings.solsticeFull) result.comparisons = pairs(result.runs);
      save();
    }
    assert.deepEqual(verifyScene(set, shared, settings), inputs, 'Scene data changed');
    if (editions) assert.deepEqual(skyline(), editions, 'Skyline assets changed');
    result.complete = true;
    save();
  } catch (e) {
    result.failure = e.message;
    save();
    throw e;
  } finally { slot.out(); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) await main();

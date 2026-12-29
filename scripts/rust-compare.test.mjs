import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildStamp, plan } from './rust-compare.mjs';
import { measure, pairs, report, startup } from './rust-compare-report.mjs';
import { compareStreetGi, pendingRailPictures, pictureLog, sceneLaunch, verifyScene } from './rust-scene.mjs';
import { fileHash, inferFixtures, trafficStamp, verifyFixtures } from './rust-test-assets.mjs';

test('NR isolates the Vulkan candidate and labels a same-build comparison', () => {
  const args = ['--baseline','game','--candidate','game','--dlss-nr'];
  const { settings } = plan(args);
  assert(settings.dlssNr);
  assert.equal(settings['gpu-backend'], 'vulkan');
  for (const extra of [['--gpu-backend','dx12'],['--startup-only'],['--solstice-gi'],['--baseline-assets','other']]) {
    assert.throws(() => plan([...args, ...extra]));
  }
  const build = { hash: 'same' };
  const output = report({ settings, builds: { baseline: build, candidate: build }, runs: [], comparisons: [], complete: false });
  assert.match(output, /A\/B comparison/);
  assert.match(output, /DLSS NR before HUD/);
});

test('different skyline editions can compare default shop views without enabling experiments', () => {
  const args = ['--baseline','rc','--candidate','next','--baseline-assets','rc/public','--shop-view','--spot','bistro-wide'];
  const { settings } = plan(args);
  assert(settings.shopView && !settings.emissiveVoxels);
  assert.equal(settings.laps, 0);
  for (const flag of ['--emissive-voxels','--window-spill','--window-shadows','--startup-only']) {
    assert.throws(() => plan([...args, flag]));
  }
});

test('modelled shop captures hold the camera at the display', () => {
  const args = ['--baseline','game','--candidate','game','--emissive-voxels','--shop-view','--hours','22'];
  assert.throws(() => plan(args));
  const { settings } = plan([...args,'--spot','bistro-sun']);
  assert(settings.shopView);
  assert.equal(settings.laps,0);
  assert(plan([...args,'--spot','bistro-wide','--window-spill']).settings.windowSpill);
  assert(plan([...args,'--spot','bistro-wide','--window-shadows']).settings.windowShadows);
  assert.throws(() => plan([...args,'--spot','bistro-wide','--window-shadows','--window-spill']));
  assert.throws(() => plan([...args,'--spot','bistro-wide','--window-spill','--control']));
  assert.throws(() => plan(['--baseline','game','--candidate','game','--window-spill']));
});

test('emissive voxel comparison isolates native night lighting and supports A/A', () => {
  const args = ['--baseline','game','--candidate','game','--emissive-voxels','--hours','22'];
  const { settings } = plan(args);
  assert(settings.emissiveVoxels && !settings.voxelControl);
  assert(plan(['--baseline','game','--control','--hours','22','--emissive-voxels']).settings.voxelControl);
  assert.throws(() => plan([...args,'--solstice-gi']));
  assert.throws(() => plan([...args,'--views','overhead']));
  const build = {hash:'same'};
  assert.doesNotMatch(report({settings, builds:{baseline:build,candidate:build},runs:[],comparisons:[],complete:false}),/A\/A control/);
});

test('full renderer controls require the eye camera first and exclude the screen experiment', () => {
  const args = ['--baseline','game','--candidate','lab','--solstice-full','unlit','--hours','22'];
  assert.deepEqual(plan([...args,'--full-only']).runs, [{ hour: 22, role: 'candidate' }]);
  assert.throws(() => plan([...args,'--solstice-gi']));
  assert.throws(() => plan([...args,'--views','overhead']));
  assert.throws(() => plan([...args.slice(0,4),'--full-only']));
});

test('Solstice compares the same live scene with candidate-only GI', () => {
  const args = ['--baseline','game','--candidate','game','--solstice-gi'];
  const { settings } = plan(args);
  assert.deepEqual(plan([...args, '--reverse']).runs.map(r => r.role), ['candidate', 'baseline']);
  assert.equal(settings.solsticeGi, true);
  assert.throws(() => plan(['--baseline','game','--control','--solstice-gi']), /candidate/);
  const build = { hash: 'same' };
  const summary = report({ settings, builds: { baseline: build, candidate: build },
    runs: [], comparisons: [], complete: false });
  assert.match(summary, /Solstice screen GI on candidate only/);
  assert.doesNotMatch(summary, /A\/A control/);
});

test('idle world reuse cannot hold a picture for unrequested tram rails', () => {
  const ticket = { tile: [53, 65], generation: 43 };
  const spare = { ticket, required: false, cpu_required: false, gpu_requested: false, gpu_reserved_bytes: 0 };
  const s = { static_tram: { projection: { rails: { tiles: [
    { ticket, ready: false }, { ready: true }, { error: 'unavailable' },
  ] } } } };
  assert.equal(pendingRailPictures(s), 1);
  const check = changes => pendingRailPictures({ ...s,
    physics: { io: { cpu_admission: { coarse_pending: [{ ...spare, ...changes }] } } },
  });
  assert.equal(check({ ticket: structuredClone(ticket) }), 0);
  for (const change of [{ ticket: { ...ticket, generation: 44 } }, { ticket: null }, { required: true },
    { cpu_required: true }, { gpu_requested: true }, { gpu_requested: undefined }, { gpu_reserved_bytes: 1 },
    { upload_part: 0 }]) assert.equal(check(change), 1);
});

test('picture runs can confirm the private port with quiet inherited logging', () => {
  assert.equal(pictureLog('warn'), 'warn,sop_native::test_server=info');
  assert.equal(pictureLog('sop_render=debug,off'), 'sop_render=debug,off,sop_native::test_server=info');
  assert.match(pictureLog(''), /sop_native=info,.*sop_native::test_server=info$/);
});

function temporary(t) {
  const path = mkdtempSync(join(tmpdir(), 'sop-compare-'));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  return path;
}

const args = ['--baseline','one','--candidate','two'];
const { settings, place } = plan(args);

test('a temporary walking lens is opt-in and validated before the game queue', () => {
  assert.equal(settings.fov, undefined);
  for (const fov of ['8', '19.5', '80']) assert.equal(plan([...args, '--fov', fov]).settings.fov, Number(fov));
  for (const bad of ['', 'NaN', '7.9', '80.01']) assert.throws(() => plan([...args, '--fov', bad]), /walking lens/);
});

test('one camera batch per build, AB for quick and ABBA per hour for thorough', () => {
  assert.deepEqual(settings.views, ['eye','overhead']);
  assert.deepEqual(plan(args).runs.map(r => r.role), ['baseline','candidate']);
  const full = plan([...args,'--mode','thorough','--hours','14,22']);
  assert(full.settings.laps > settings.laps);
  assert.deepEqual(full.runs.map(r => r.hour), [14,14,14,14,22,22,22,22]);
  assert.deepEqual(full.runs.map(r => r.role[0]), [...'bccbbccb']);
  assert.throws(() => plan([...args,'--control']));
  assert.throws(() => plan([...args,'--views','unknown']));
  assert.throws(() => plan([...args,'--hours','24']));
  assert.equal(plan(['--baseline','one','--control']).runs.length, 2);
});

test('Újezd tram junction is a named night run with street-only shading', () => {
  const { settings, place } = plan([...args, '--spot','ujezd-vitezna', '--hours','22', '--ao','street']);
  assert.deepEqual(place.at, [50.0811585, 14.4043845, 87]);
  assert.equal(settings.ao, 'street');
  assert.deepEqual(settings.hours, [22]);
});

test('Újezd portraits keep their pitch and use a named lens unless overridden', () => {
  for (const [spot, fov, pitch] of [['ujezd-melnicka', 62, -.133], ['kinskych-tele', 19.2, .075]]) {
    const run = [...args, '--spot', spot, '--size', '864x1151'];
    const named = plan(run);
    assert.equal(named.settings.fov, fov);
    assert.equal(named.place.pitch, pitch);
    assert.equal(plan([...run, '--fov', '35']).settings.fov, 35);
    assert.equal(plan(run).settings.fov, fov);
  }
});

test('scripted and live sessions share the scene, only live collects timings', async t => {
  const dir = temporary(t);
  const set = { bank: dir, data: dir, assets: dir, departures: dir };
  const make = async metrics => {
    const save = join(dir, metrics ? 'live' : 'scripted');
    const { args } = await sceneLaunch({ save, metrics, place, hour: 22, quality: 'high',
      set, options: settings, width: '1600', height: '900' });
    const data = JSON.parse(readFileSync(join(save,'kv-736176653a6175746f.json')));
    assert.equal(data.clock, 86400 + 22*3600);
    assert.deepEqual([data.lat, data.lon, data.heading], place.at);
    assert(args.includes('--traffic') && args.includes('--near-traffic-cache'));
    assert(!args.includes(undefined));
    return args;
  };
  const still = await make(), live = await make(join(dir, 'metrics.json'));
  for (const cmd of [still, live]) assert.equal(cmd[cmd.indexOf('--gpu-backend') + 1], 'auto');
  assert(still.includes('--scripted') && !still.includes('--metrics-out'));
  assert(live.includes('--metrics-out') && !live.includes('--scripted') && !live.includes('--test-render-hz'));
});

test('GI comparisons repeat the whole set once when streaming changes on the same tick', async () => {
  let enabled = true, wanted = 21;
  const call = async cmd => {
    if (cmd.op === 'probe_gi') enabled = cmd.enabled;
    return { game: { elapsed: 10 }, camera: { eye: [3, 5, 6] }, streaming: { wanted, fine_ready: 18 },
      indirect_light: { active: enabled, requested: enabled } };
  };
  const labels = [];
  await compareStreetGi(call, label => { labels.push(label); wanted = 20; });
  assert.deepEqual(labels, ['off', 'off', 'on']);
  assert(enabled);
  await assert.rejects(compareStreetGi(call, () => ({ streaming: { wanted: 21, fine_ready: 18 } })), /both GI attempts/);
  assert(enabled);
});

test('GI comparisons stay on the same tick, restore the requested field and detect fallback', async () => {
  for (const [trial, mode] of [[undefined, 3], ['solari', 6], ['ddgi', 7], ['solari', 9], ['ddgi', 8]]) {
    let light = { active: true, requested: true, ...(trial ? { reference: false, [trial]: { mode } } : {}) };
    let elapsed = 2;
    const call = async ({ op, enabled, reference = false }) => {
      if (op === 'status') return { game: { elapsed }, camera: { eye: [3, 5, 6] }, indirect_light: light };
      assert.equal(op, 'probe_gi');
      const current = !enabled ? 1 : !reference ? mode : mode >= 8 ? mode - 4 : 3;
      light = { active: enabled, requested: enabled, ...(trial ? { reference, [trial]: { mode: current } } : {}) };
    };
    const seen = [];
    await compareStreetGi(call, label => seen.push(label), trial);
    assert.deepEqual(seen, trial ? ['off', 'reference', 'on'] : ['off', 'on']);
    assert.equal(light.active, true);
    assert(!light.reference);
    await assert.rejects(compareStreetGi(call, () => { elapsed++; }, trial), /scene changed/);
    assert.equal(light.active, true);
    if (!trial) await assert.rejects(compareStreetGi(call, assert.fail, 'solari'), /fell back/);
  }
});

test('pictures and comparisons can pin the graphics backend', async t => {
  const dir = temporary(t);
  const set = { bank: dir, data: dir, assets: dir, departures: dir };
  const launch = backend => sceneLaunch({ save: dir, place, hour: 14, quality: 'high', set,
    options: plan([...args, '--gpu-backend', backend]).settings, width: '1600', height: '900' });
  for (const backend of ['vulkan', 'dx12']) {
    const { args: cmd } = await launch(backend);
    assert.equal(cmd[cmd.indexOf('--gpu-backend') + 1], backend);
  }
  assert.throws(() => plan([...args, '--gpu-backend', 'unknown']), /gpu-backend/);
});

test('a different shop texture file makes identical binaries an A/B comparison', t => {
  const dir = temporary(t), exe = join(dir, 'game'), art = join(dir, 'shop-textures-v1.bc3');
  writeFileSync(exe, 'same game');
  const baseline = buildStamp(exe);
  writeFileSync(art, 'optional artwork');
  const candidate = buildStamp(exe);
  assert.equal(baseline.hash, candidate.hash);
  assert.equal(baseline.shopTextures, null);
  assert.equal(candidate.shopTextures, fileHash(art));
  assert.match(report({ settings, runs: [], builds: { baseline, candidate }, comparisons: [], complete: true }), /A\/B comparison/);
});

test('startup separates GPU, presentation and a populated, advancing world', () => {
  const m = trace();
  m.events = [{ name: 'gpu_ready', at_ms: 10 }];
  for (const f of m.frames) f.at_ms = 20 + f.frame * 10;
  m.frames[0].phase = 'loading';
  m.frames[2].required_tiles_missing = 1;
  m.frames[3].ground_valid = false;
  m.frames[4].draw.world_draws = 0;
  // Frame 5 still has the previous step count and frame 6 is held.
  m.frames[6].fixed_step_held = true;
  assert.deepEqual(startup(m), { gpuMs: 10, frameMs: 30, readyMs: 100 });
  m.frames.length = 8;
  assert.equal(startup(m).readyMs, null);
  const runs = [{ name: 'first', windows: [], adapter: 'AdapterInfo { backend: Vulkan }', startup: startup(m) }];
  const builds = { baseline: { hash: 'one' }, candidate: { hash: 'two' } };
  assert.match(report({ settings, runs, builds, comparisons: [], complete: false }),
    /first \| Vulkan \| 0\.01 \| 0\.03 \| unavailable/);
});

test('startup-only comparisons stop after a fixed recording without any walking input', async t => {
  const dir = temporary(t), set = { bank: dir, data: dir, assets: dir, departures: dir };
  const { settings: options, runs } = plan([...args, '--startup-only', '--trams', '--river', '--mode', 'thorough']);
  const { args: cmd } = await sceneLaunch({ save: dir, metrics: join(dir, 'metrics.json'), place, hour: 14,
    set, options, quality: 'high', width: '1600', height: '900' });
  assert.equal(cmd[cmd.indexOf('--gpu-backend') + 1], 'auto');
  assert.equal(cmd[cmd.indexOf('--frames') + 1], '900');
  assert.equal(cmd[cmd.indexOf('--present') + 1], 'fifo');
  assert(cmd.includes('--trams') && cmd.includes('--boats') && !cmd.includes('--scripted'));
  assert.deepEqual(options.views, []);
  const records = runs.map(({ role, hour }, i) => ({ name: String(i), role, hour, windows: [],
    adapter: 'same', present: 'fifo', startup: { readyMs: role === 'baseline' ? 1000 : 500 } }));
  const comparisons = pairs(records);
  assert.deepEqual(comparisons.map(p => p.startupPercent), [-50, -50]);
  const builds = { baseline: { hash: 'old' }, candidate: { hash: 'new' } };
  const output = report({ settings: options, runs: records, builds, comparisons, complete: true });
  assert.match(output, /-50\.00% change in time to a running world/);
  assert.doesNotMatch(output, /Metres|FPS change/);
});

test('startup-only results require complete, correctly sized recordings and a running world', () => {
  const m = trace(), options = { ...settings, startupFrames: m.frames.length };
  for (const f of m.frames) f.at_ms = 200 + f.frame * 10;
  m.metadata.present = 'fifo';
  assert.equal(startup(m, options).readyMs, 220);
  assert.throws(() => startup(m, { ...options, size: '1920x1080' }), /graphics settings/);
  assert.throws(() => startup({ ...m, dropped_frames: 1 }, options), /incomplete/);
  assert.throws(() => startup({ ...m, frames: m.frames.slice(1) }, options), /incomplete/);
  m.frames.at(-1).required_tiles_missing = 1;
  assert.throws(() => startup(m, options), /did not finish/);
  m.frames.at(-1).required_tiles_missing = 0;
  for (const f of m.frames) f.fixed_step_held = true;
  assert.throws(() => startup(m, options), /did not finish/);
});

test('night comparisons pass the same weather, reflection, AO and tram choices to both builds', async t => {
  const dir = temporary(t);
  const { settings: options, runs } = plan([...args, '--weather','rain', '--hours','22',
    '--reflections','mirror', '--ao','1', '--trams', '--gpu-backend', 'vulkan']);
  assert.throws(() => plan([...args, '--gpu-backend','fake']), /gpu-backend/);
  assert.throws(() => plan([...args, '--reflections','oops']));
  assert.throws(() => plan([...args, '--ao','0']));
  assert.throws(() => plan([...args, '--weather','fog']));
  for (const { role, hour } of runs) {
    const save = join(dir, role);
    const set = { bank: dir, data: dir, assets: dir, departures: dir, ao: options.ao };
    const { args: cmd } = await sceneLaunch({ save, metrics: join(save, 'metrics'), place,
      hour, quality: 'high', set, options, width: '1600', height: '900' });
    const data = JSON.parse(readFileSync(join(save,'kv-736176653a6175746f.json')));
    assert.equal(data.weather.kind, 'rain');
    assert.equal(data.clock, 86400 + 22*3600);
    assert.equal(cmd[cmd.indexOf('--reflections') + 1], 'mirror');
    assert.equal(cmd[cmd.indexOf('--gpu-backend') + 1], 'vulkan');
    assert.equal(cmd[cmd.indexOf('--ao') + 1], '1');
    assert(cmd.includes('--trams'));
  }
});

test('fixture checks detect wrong editions and changed tile bytes before compilation', t => {
  const dir = temporary(t), data = join(dir, 'ujezd_now'), record = join(dir, 'verified.json');
  const env = { SOP_SOURCE_DATA: data };
  mkdirSync(join(data, 'tiles'), { recursive: true });
  const index = join(data, 'index.json'), tile = join(data, 'tiles/2_2.json');
  const put = area => writeFileSync(index, JSON.stringify({ area, format: 2, built: 'test', tiles: [[2,2]] }));
  put('praha');
  assert.throws(() => verifyFixtures({ fixtures: 'bridge' }, env), /expected ujezd/);
  put('ujezd');
  writeFileSync(tile, 'first');
  verifyFixtures({ fixtures: 'bridge', record }, env);
  verifyFixtures({ expect: record }, env);
  writeFileSync(tile, 'other');
  assert.throws(() => verifyFixtures({ expect: record }, env), /differs/);
  assert.throws(() => verifyFixtures({ fixtures: 'bridge', record }, env), /EEXIST/);
});

test('only tests that need ordinary traffic require all the car bodies', t => {
  const dir = temporary(t);
  assert.equal(inferFixtures(['native_vehicle_lights']), 'traffic');
  assert.equal(inferFixtures(['native_parking_registry']), undefined);
  assert.equal(inferFixtures(['native_vehicle_lights','--list']), undefined);
  const body = Buffer.from(JSON.stringify({ nodes: [{ name: 'hatch' }] }));
  const header = Buffer.alloc(20);
  header.write('glTF'); header.writeUInt32LE(2, 4); header.writeUInt32LE(body.length + 20, 8);
  header.writeUInt32LE(body.length, 12); header.write('JSON', 16);
  writeFileSync(join(dir,'cars.glb'), Buffer.concat([header, body]));
  assert.throws(() => trafficStamp(dir), /missing traffic bodies.*mini/);
});

test('scene preflight checks bank hashes only for enabled services', t => {
  const bank = temporary(t), data = join(bank, 'praha_now'), set = { bank, data, assets: bank };
  mkdirSync(data);
  writeFileSync(join(data,'index.json'), JSON.stringify({ area: 'praha', format: 2, built: 'test', tiles: [[0,0]] }));
  verifyScene(set, bank, {});
  for (const name of ['buses.json','bus-timetable-0.json']) writeFileSync(join(data,name), '{}');
  for (const name of ['bus-service-v1.bin','near-traffic-v1.bin']) writeFileSync(join(bank,name), 'valid');
  const path = join(bank,'near-traffic-v1.bin');
  writeFileSync(join(bank,'banks-verified.json'), JSON.stringify({ entries: { 'near-traffic-v1.bin': fileHash(path) } }));
  verifyScene(set, bank, { life: true });
  writeFileSync(path, 'wrong');
  assert.throws(() => verifyScene(set, bank, { life: true }), /near-traffic-v1.bin does not match/);
  verifyScene(set, bank, {});
});

function trace() {
  const frames = Array.from({ length: 102 }, (_, frame) => ({
    frame, interval_valid: true, interval_ms: 10, phase: 'interactive', scene_epoch: 2,
    ground_valid: true, camera_clear: true, required_tiles_missing: 0, draw: { world_draws: 3 },
    graphics_tier: 'high', size: [1600,900], position: [.05 * frame, 0],
    completed_world_steps: Math.floor(frame / 2), cpu_work_ms: 2, fixed_step_held: false,
  }));
  const source_gpu_samples = frames.map(({ frame }) => ({ frame, encoder_ms: 3 }));
  return { metadata: { gpu_timing: [true,102,0,0] }, frames, source_gpu_samples };
}
const window = { view: 'eye', first: { frame: 0, x: 0, y: 0, cars: 10 }, last: { frame: 101 }, shot: 'test.png' };

test('measurement keeps slow frames, counts consecutive holds and excludes boundaries', () => {
  const m = trace();
  m.frames[0].interval_ms = 2000;
  m.frames[101].interval_ms = 3000;
  m.frames[20].interval_ms = 110;
  for (const i of [19,20,45]) m.frames[i].fixed_step_held = true;
  const w = measure(m, window, settings);
  assert.equal(w.frames, 100);
  assert.equal(w.ms.max, 110);
  assert.equal(w.heldMs, 130);
  assert.equal(w.longestHoldMs, 120);
  assert.equal(w.fps, 1000 / 11);
  assert.equal(w.gpu.mean, 3);
  m.source_gpu_samples.length = 94;
  assert.equal(measure(m, window, settings).gpu, null);
});

test('gaps, missing geometry, stalled simulation and tier changes invalidate a walk', () => {
  for (const change of [{ frame: 3 }, { required_tiles_missing: 1 }, { ground_valid: false },
    { draw: { world_draws: 0 } }, { scene_epoch: 3 }, { graphics_tier: 'low' }]) {
    const m = trace();
    Object.assign(m.frames[25], change);
    assert.throws(() => measure(m, window, settings));
  }
  const m = trace();
  for (const f of m.frames) f.completed_world_steps = 1;
  assert.throws(() => measure(m, window, settings), /advance/);
});

test('BA pairs use the baseline denominator and report incomparable paths and populations', () => {
  const w = measure(trace(), window, settings);
  const runs = ['candidate','baseline'].map(role => ({ role, name: role, hour: 14, windows: [structuredClone(w)] }));
  const b = runs[0].windows[0];
  b.fps = 120;
  assert(Math.abs(pairs(runs)[0].fpsPercent - 20) < .001);
  b.first.x = 2;
  assert.equal(pairs(runs)[0].fpsPercent, null);
  b.first.x = 0;
  b.first.cars++;
  const builds = { baseline: { hash: 'same' }, candidate: { hash: 'same' } };
  const text = report({ settings, runs, builds, comparisons: pairs(runs), complete: true });
  assert.match(text, /A\/A control/);
  assert.match(text, /Inconclusive.*parking/);
  assert.match(text, /test.png/);
});

test('direct NR comparisons require the same Vulkan game and a known preset', () => {
  const args = ['--baseline','game','--candidate','game','--nr-vs-worker'];
  assert.throws(() => plan([...args,'lite']));
  assert.throws(() => plan([...args,'typo','--dlss-nr']));
  for (const preset of ['full','lite']) {
    const {settings} = plan([...args,preset,'--dlss-nr','--mode','thorough']);
    assert.equal(settings.nrVsWorker,preset);
    assert.equal(settings['gpu-backend'],'vulkan');
    const build = {hash:'a'};
    const result = report({settings, builds:{baseline:build,candidate:build},runs:[],comparisons:[],complete:true});
    assert(result.includes('In-process '+preset+' (FPS)'));
    assert(!result.includes('Without NR'));
  }
});

test('NR totals weight both orders by time and omit a comparison when one walk changed', () => {
  const w = measure(trace(), window, settings);
  const runs = ['baseline', 'candidate', 'candidate', 'baseline'].map((role, i) => ({
    role, name: String(i), hour: 14, windows: [{...structuredClone(w), view: 'eye',
      frames: [100, 80, 120, 500][i], seconds: [1, 1, 1, 3][i]}],
  }));
  const build = { hash: 'same' };
  const summary = () => report({ settings: { ...settings, mode: 'thorough', hours: [14], views: ['eye'], dlssNr: true },
    builds: { baseline: build, candidate: build }, runs, comparisons: pairs(runs), complete: true });
  assert.match(summary(), /150\.0 \| 100\.0 \| -33\.33%/);
  runs[3].windows[0].first.cars++;
  assert.match(summary(), /eye \| — \| — \| inconclusive/);
  assert.doesNotMatch(summary(), /-33\.33%/);
});

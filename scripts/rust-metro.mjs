// Walks through the metro in the native game and photographs it.
//
//   node scripts/rust-metro.mjs --out docs/evidence/metro/miru --at 50.075104,14.437344,200 --plan plan.json
//
// The plan is a list of steps; each has a name and any of:
//   {"name":"hall","enter":1}                 down exit 1 of the nearest station
//   {"stand":[x,y,z],"look":0.3,"pitch":-0.1} a place in the station's own metres
//   {"spot":"door"}                            platform, stairs, machine, door or car of a standing train
//   {"walk":2.5,"ahead":1,"left":0,"run":true}  seconds of walking
//   {"until":"ride","limit":120}              steps until interior.live has that field, or !field
//   {"act":true}  {"view":"third"}  {"key":"confirm"}  {"wait":1}  {"shot":true}
//   {"ops":[{"op":"pause","value":true}]}   any other commands of the game, one after another
//   {"tell":true}  prints where the player is and what the trains do
//   {"measure":8,"input":{"throttle":1}}   with --measure: seconds of real play whose frames are timed
// --map FOLDER takes another built map with its models and timetables, such as .codex-attachments/native-dec23.
// --exits needs no plan: it walks out of every exit that has stairs or a door and photographs the street there.
// --enhanced plays with the Enhanced graphics mode instead of Classic.
// A step without a name takes no picture. --measure plays in real time with sound and writes frame times
// (median, p95, p99) and memory instead of pictures. --save DIR keeps the save there and --resume goes on from it.
import 'data:text/javascript,process.env.SOP_MAX_GAMES="1"';
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { command } from './rust-control.mjs';
import { confirmsPort } from './rust-portable-smoke.mjs';
import { defaultBank, pictureLog, sceneLaunch, verifyScene, waitForMachine } from './rust-scene.mjs';

const { checkIn } = await import('./game-lock.mjs');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim();
const main = dirname(common);
const { values: o } = parseArgs({ options: {
  out: { type: 'string' }, at: { type: 'string' }, plan: { type: 'string' }, hour: { type: 'string', default: '13' }, season: { type: 'string', default: '175' },
  weather: { type: 'string', default: 'clear' }, bin: { type: 'string' }, size: { type: 'string', default: '1600x1000' }, quality: { type: 'string', default: 'ultra' },
  'gpu-backend': { type: 'string' }, life: { type: 'boolean', default: true }, trams: { type: 'boolean', default: false }, save: { type: 'string' }, map: { type: 'string' }, resume: { type: 'boolean' }, measure: { type: 'boolean' }, exits: { type: 'boolean' }, enhanced: { type: 'boolean' },
} });
const bank = o.map ? resolve(o.map) : defaultBank(main), out = resolve(o.out), save = o.save ? resolve(o.save) : join(out, `.save-${process.pid}`);
const set = { game: resolve(o.bin ?? join(root, 'rust/target/release', `sop-native${process.platform === 'win32' ? '.exe' : ''}`)), bank, assets: join(root, 'public'), data: join(bank, 'praha_now') };
const plan = o.exits ? [{ view: 'eye' }] : JSON.parse(readFileSync(o.plan, 'utf8'));
mkdirSync(out, { recursive: true });
verifyScene(set, main, o);
const [width, height] = o.size.split('x');
const slot = await checkIn('game', 'rust-metro.mjs');
await waitForMachine();
const kept = join(save, 'kv-736176653a6175746f.json'), before = o.resume && readFileSync(kept);
const { port, args } = await sceneLaunch({ save, place: { at: o.at.split(',').map(Number) }, hour: Number(o.hour), quality: o.quality, set, options: o, width, height, metrics: o.measure ? join(out, 'metrics.json') : undefined });
if (before) writeFileSync(kept, before);
if (o.enhanced) writeFileSync(join(save, `kv-${Buffer.from('graphicsMode').toString('hex')}.json`), 'enhanced');
await slot.take();
const child = spawn(set.game, args, { windowsHide: true, env: { ...process.env, NO_COLOR: '1', RUST_LOG: `${pictureLog()},sop_native=info` } });
let log = '', s;
for (const io of [child.stdout, child.stderr]) io.on('data', (d) => { log += d; });
const end = Date.now() + 9 * 60_000;
const call = async (v) => {
  for (;;) {
    if (Date.now() > end) throw Error('timed out');
    if (child.exitCode !== null) throw Error(`the game ended with ${child.exitCode}`);
    try { return await command(v, port); } catch (e) {
      if (v.op !== 'status' || !/command timeout/.test(e.message)) throw e;
      await delay(300);
    }
  }
};
/** The objects of an array in a large file of JSON. */
function rows(file, key) {
  const out = [];
  let i = file.indexOf(`"${key}":[`), depth = 0, from = 0, text = false;
  if (i < 0) return out;
  for (i += key.length + 4; i < file.length; i++) {
    const c = file[i];
    if (text) { if (c === 92) i++; else if (c === 34) text = false; }
    else if (c === 34) text = true;
    else if (c === 123) { if (!depth++) from = i; }
    else if (c === 125) { if (!--depth) { const { frame, at_ms, interval_ms, total_ms, encoder_ms } = JSON.parse(file.toString('utf8', from, i + 1)); out.push({ frame, at_ms, interval_ms, total_ms: total_ms ?? encoder_ms }); } }
    else if (c === 93 && !depth) break;
  }
  return out;
}
const live = () => s.metro_trip?.interior?.live;
// One tick at a time where the walk matters, batches elsewhere.
const step = async (n, input = {}) => {
  if (o.measure) {
    await call({ op: 'input', input });
    await delay(n * 1000 / 60);
    await call({ op: 'input', input: {} });
    s = await call({ op: 'status' });
    if (s.failure) throw Error(JSON.stringify(s.failure));
    return;
  }
  while (n > 0) {
    const r = await call({ op: 'step', dt: 1 / 60, input, count: Math.min(n, 60) });
    const done = r.batch?.completed ?? Math.min(n, 60);
    n -= done;
    if (!done) await delay(60);
  }
  s = await call({ op: 'status' });
  if (s.failure) throw Error(JSON.stringify(s.failure));
};
const parts = [];
const began = Date.now(), at = () => `${((Date.now() - began) / 1000).toFixed(0)} s`;
try {
  while (!confirmsPort(log, port)) { if (child.exitCode !== null) throw Error(`the game ended with ${child.exitCode}`); await delay(60); }
  for (;;) {
    s = await call({ op: 'status' });
    if (s.failure) throw Error(JSON.stringify(s.failure));
    if (s.ready && s.graphics.ready && s.ground_ready && s.physics.ready && s.physics.r2_ready && !s.streaming?.required_missing && s.streaming?.fine_ready >= 9) break;
    await delay(200);
  }
  if (!before) await call({ op: 'view', view: 'eye' });
  await step(120);
  for (const from = Date.now(); before ? !live() : !s.metro_trip?.interior?.ready || !s.metro_trip.interior.echo;) {
    if (Date.now() - from > 60_000) throw Error(`the station is not ready: ${JSON.stringify(s.metro_trip.interior)} ${s.metro_trip.readiness}`);
    await step(6);
    await delay(100);
  }
  console.log(`${at()} station ready ${JSON.stringify(s.metro_trip.interior)}`);
  if (o.exits) {
    const { exits, leads } = s.metro_trip.interior;
    exits.forEach((name, i) => {
      if (['shop', 'lift'].includes(leads[i])) return;
      plan.push({ enter: i }, { wait: 1 }, { spot: 'exit' }, { until: '!live', limit: 15, soft: true, input: { throttle: 1 }, name: `${String(i).padStart(2, '0')}-${leads[i]}-${name.replace(/[^\p{L}\d]+/gu, '_')}` });
    });
  }
  for (const p of plan) {
    if (p.view) await call({ op: 'view', view: p.view });
    if (p.orbit) await call({ op: 'orbit', yaw: p.orbit[0], pitch: p.orbit[1] });
    for (const c of p.ops ?? []) await call(c);
    if (p.key) await call({ op: 'metro', key: p.key });
    if (p.enter !== undefined || p.stand || p.look !== undefined || p.pitch !== undefined || p.act || p.spot) {
      const { enter, stand, look, pitch, act, spot } = p;
      await call({ op: 'metro_walk', enter, stand, look, pitch, act, spot });
    }
    if (p.walk) await step(Math.round(p.walk * 60), { throttle: p.ahead ?? 1, steer: p.left ?? 0, run: !!p.run });
    if (p.wait) await step(Math.round(p.wait * 60));
    if (p.until) {
      const [no, field] = p.until.startsWith('!') ? [true, p.until.slice(1)] : [false, p.until];
      const from = Date.now();
      await step(1);
      const met = () => field === 'live' ? !!live() : field === 'open' ? !!live()?.trains?.some((t) => /Standing\(1\d.*doors 1/.test(t)) : live()?.[field] != null && live()[field] !== false;
      while (met() === no) {
        if (p.soft && Date.now() - from > p.limit * 1000) { console.log(`${at()} FAILED ${p.name}: ${JSON.stringify(live())}`); break; }
        if (Date.now() - from > (p.limit ?? 90) * 1000) throw Error(`waited for ${p.until}: ${JSON.stringify(live())}`);
        await step(6, p.input ?? {});
      }
    }
    await step(2);
    if (p.tell) console.log(`${at()} ${JSON.stringify(live())}`);
    if (p.measure) {
      const from = Date.now();
      await step(p.measure * 60, p.input ?? {});
      parts.push([p.name, from, Date.now()]);
      console.log(`${at()} measured ${p.name}`);
    } else if (p.name && !o.measure) {
      if (!live()) { await step(30); }
      await call({ op: 'capture', path: join(out, `${p.name}.png`) });
      if (p.dump) writeFileSync(join(out, `${p.name}-status.json`), JSON.stringify(s));
      console.log(`${at()} ${p.name} ${s.metro_trip?.readiness ?? "ready"} ${s.metro_trip?.interior?.city_waits ?? ""} ${s.game.elapsed.toFixed(1)} ${JSON.stringify(live() ?? { street: [s.game.walker.x, s.game.walker.y] })}`);
    }
  }
  const closed = Date.now();
  await call({ op: 'shutdown' });
  if (o.measure) {
    await Promise.race([new Promise((r) => child.once('exit', r)), delay(20_000)]);
    // Longer than a string may be, so its rows are read one by one.
    const file = readFileSync(join(out, 'metrics.json')), frames = rows(file, 'frames'), gpu_samples = rows(file, 'gpu_samples').concat(rows(file, 'source_gpu_samples'));
    if (!frames.length) throw Error('no frame was shown, so nothing was measured; is the screen on?');
    const last = frames.at(-1).at_ms;
    const q = (v, k) => v.length ? v[Math.min(v.length - 1, Math.floor(v.length * k))].toFixed(1) : '-';
    rmSync(join(out, 'metrics.json')); // hundreds of megabytes
    let most = 0;
    for (let i = -1; (i = file.indexOf('"allocated_bytes":', i + 1)) >= 0;) most = Math.max(most, parseInt(file.toString('latin1', i + 18, i + 34)));
    console.log(`graphics memory at most ${(most / 2 ** 30).toFixed(2)} GiB`);
    for (const [name, a, b] of parts) {
      const own = frames.filter((f) => f.at_ms > last - (closed - a) + 400 && f.at_ms < last - (closed - b) - 200);
      const t = own.map((f) => f.interval_ms).sort((x, y) => x - y), ids = new Set(own.map((f) => f.frame));
      const g = (gpu_samples ?? []).filter((x) => ids.has(x.frame)).map((x) => x.total_ms).filter(Number.isFinite).sort((x, y) => x - y);
      console.log(`${name.padEnd(22)} frames ${String(t.length).padStart(5)}  median ${q(t, 0.5)}  p95 ${q(t, 0.95)}  p99 ${q(t, 0.99)}  max ${q(t, 1)} ms   GPU median ${q(g, 0.5)}  p95 ${q(g, 0.95)}`);
    }
  }
} catch (e) {
  console.error(`${at()} ${e.message}\n${log.slice(-1800)}`);
  if (s) writeFileSync(join(out, 'last.json'), JSON.stringify(s, null, 1));
  child.kill();
  process.exitCode = 1;
} finally {
  writeFileSync(join(out, 'game.log'), log);
  if (child.exitCode === null) await Promise.race([new Promise((r) => child.once('exit', r)), delay(5000)]);
  if (!o.save) try { rmSync(save, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {}
}
process.exit(process.exitCode ?? 0);

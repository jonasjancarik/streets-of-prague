// Pictures of the native game at real places, for judging visual work.
//
//   node scripts/rust-look.mjs --out docs/evidence/night/cars --spots andel,siroka
//   node scripts/rust-look.mjs --out DIR --at 50.0715,14.4045,243 --name corner --hours 13,21
//
// A place is latitude, longitude and compass heading, as Google Street View and
// mapy.cz Panorama give them, so a reference picture and a game picture can share a
// viewpoint. Named places are in scripts/rust-look-spots.json. The game loads once
// per place and hour (about a minute each).
//
//   --views eye,third,overhead   which cameras (default all three)
//   --hours 13        hour of day, may be 13.5; a comma list loads each. --spots a,b@22 gives b
//                     its own hour, so that day and night fit into one run; b@17+trams adds
//                     --life and --trams there
//   --season 175      day of the year; 340 has the Christmas lights
//   --weather clear   clear, cloudy, rain, snow, fog …
//   --pitch -0.08     camera pitch in radians; --yaw 30 turns right of the heading (degrees)
//   --tour FILE       more places in the same load, in place of the one asked for: a line each of
//                     `name latitude,longitude,heading [pitch] [eye,third,overhead]`. The player's
//                     car stands about 5 m north of every one
//                     A comma list of files is a load for each
//   --life            with traffic, buses, people and the services; --trams adds trams
//                     (scripted runs stop at some places on a tram shade limit)
//   --river           with boats, ferries, the funicular and helicopters
//   --ao 1            ambient shading for this run: off, 1, 2 or 3 (default as set)
//   --quality ultra   the graphics setting: auto, lowest, low, medium, high or ultra. Usually auto, as in
//                     the game; but a scripted run counts as a slow one and is turned down after
//                     some minutes, so a tour has ultra
//   --sets before=PATH,after,shade=@1   the same views from several games in one run: a name,
//                     the game's path (default --bin) and @ its ambient shading; each is a load.
//                     A folder `public` beside a game is used for that game alone, so an older
//                     build can keep the models it was built for; so is a map folder `praha_now`
//   --map PATH        a prepared map edition: the folder that holds its praha_now and its banks.
//                     In --sets a name may end in %PATH: old,new=%../native-dec23 compares two maps
//   --bin PATH        the game to run (default .night/ from rust-worktree.mjs, else the main checkout's)
//   --assets PATH     the public folder (default this checkout's)
//   --size 1600x1000
//
// Only one game runs at a time (scripts/game-lock.mjs); a wait there is the queue, and
// benchmarks go first. A checkout may have one run queued, of at most four pictures' loads,
// and waits ten minutes between runs, so that the machine stays usable for others.
// (Imports run before any statement, so the limit is itself the first import.)
import 'data:text/javascript,process.env.SOP_MAX_GAMES="1"';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { createServer } from 'node:net';
import { basename, dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { command } from './rust-control.mjs';
import { confirmsPort } from './rust-portable-smoke.mjs';

const { checkIn, entries } = await import('./game-lock.mjs');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
// Worktrees share the main checkout's prepared map and model banks.
const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim();
const main = dirname(common);
const { values: o } = parseArgs({ options: {
  out: { type: 'string' }, spots: { type: 'string' }, at: { type: 'string' }, name: { type: 'string', default: 'spot' },
  views: { type: 'string', default: 'eye,third,overhead' }, hours: { type: 'string', default: '13' },
  season: { type: 'string', default: '175' }, weather: { type: 'string', default: 'clear' },
  pitch: { type: 'string' }, yaw: { type: 'string', default: '0' }, life: { type: 'boolean', default: false }, trams: { type: 'boolean', default: false },
  bin: { type: 'string' }, assets: { type: 'string' }, size: { type: 'string', default: '1600x1000' },
  settle: { type: 'string', default: '330' }, ao: { type: 'string' }, sets: { type: 'string' }, tour: { type: 'string' }, quality: { type: 'string' },
  map: { type: 'string' }, river: { type: 'boolean', default: false },
} });
if (!o.out || !(o.spots || o.at)) { console.error('needs --out DIR and --spots a,b or --at lat,lon,heading'); process.exit(2); }

const named = JSON.parse(readFileSync(join(root, 'scripts/rust-look-spots.json'), 'utf8'));
const places = o.at
  ? [{ name: o.name, at: o.at.split(',').map(Number) }]
  : (o.spots === 'all' ? Object.keys(named) : o.spots.split(',')).map((asked) => {
      const [name, own = ''] = asked.split('@'), [hour, trams] = own.split('+');
      if (!named[name]) throw Error(`no place "${name}"; there are ${Object.keys(named).join(', ')}`);
      return { name, ...named[name], hour: hour || undefined, trams: trams === 'trams' };
    });
const usualBank = resolve(o.map ?? join(main, '.codex-attachments/native-beta-1fc762a18d6a'));
const game = `sop-native${process.platform === 'win32' ? '.exe' : ''}`;
const bin = resolve(o.bin ?? process.env.SOP_BINARY ?? (existsSync(join(root, '.night', game)) ? join(root, '.night', game) : join(main, 'rust/target/release', game)));
const assets = resolve(o.assets ?? join(root, 'public'));
const [width, height] = o.size.split('x');
if (!existsSync(bin)) throw Error(`no game at ${bin}`);

const tours = o.tour ? o.tour.split(',').map((file) => readFileSync(file, 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map((l) => {
  const [name, at, ...more] = l.split(/\s+/);
  return { name, at: at.split(',').map(Number), pitch: more.find((w) => /^-?[\d.]+$/.test(w)), views: more.find((w) => /[a-z]/.test(w)) ?? o.views };
})) : [undefined];
for (const tour of tours) if (tour?.length > 12) throw Error(`${tour.length} stops in one load; at most 12`);

const hoursAt = (place) => (place.hour ?? o.hours).split(',').map(Number);
const freePort = () => new Promise((done) => {
  const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => done(port)); });
});

// Each set is one game to load: its name in the file names, its program and its shading.
const sets = (o.sets ?? '').split(',').map((set) => {
  const [spec, map] = set.split('%');
  const [name, how = ''] = spec.split('=');
  const bank = map ? resolve(map) : usualBank;
  if (!existsSync(join(bank, 'praha_now', 'index.json'))) throw Error(`no map at ${bank}`);
  const [path, ao = o.ao] = how.split('@');
  const game = path ? resolve(path) : bin;
  if (!existsSync(game)) throw Error(`no game at ${game}`);
  const beside = (folder, usual) => path && existsSync(join(dirname(game), folder)) ? join(dirname(game), folder) : usual;
  return { name, game, ao, bank, assets: beside('public', assets), data: beside('praha_now', join(bank, 'praha_now')) };
});

async function look(place, hour, slot, set, tour, again = false) {
  let retry = false;
  const label = (place.hour || o.hours.includes(',') ? `${place.name}-${String(hour).replace('.', '_')}h` : place.name)
    + (tours.length > 1 ? `-${tours.indexOf(tour) + 1}` : '') + (set.name && `-${set.name}`);
  const out = resolve(o.out), save = join(out, `.save-${process.pid}-${label}`);
  mkdirSync(save, { recursive: true });
  const [lat, lon, heading = 0] = place.at;
  // The game's clock counts seconds from Monday midnight; day 1 is a Tuesday.
  writeFileSync(join(save, 'kv-736176653a6175746f.json'), JSON.stringify({
    v: 2, area: 'praha', at: 1781604000000, lon, lat, heading, money: 10000, health: 100, heat: 0,
    clock: 86400 + hour * 3600, season: Number(o.season), street: null, car: null, ticket: null,
    weather: { fixed: true, kind: o.weather }, jobs: { done: {}, failed: 0, earned: 0 }, rep: {},
  }));
  const quality = o.quality ?? (tour ? 'ultra' : 'auto');
  if (quality !== 'auto') writeFileSync(join(save, `kv-${Buffer.from('graphics').toString('hex')}.json`), quality);
  const port = await freePort();
  // An edition with timetables of its own also has its own stop signs beside it.
  const { bank } = set, timetable = join(bank, 'praha_now'), stops = join(bank, 'stop-bank-v2');
  const life = ['--traffic', '--crowd', '--cycles', '--police', '--buses', '--refuse', '--ambulances', '--fire-brigade', '--stop-waiting',
    '--bus-model-cache', join(bank, 'bus-service-v1.bin'), ...(o.trams || place.trams ? ['--trams', '--tram-model-cache', join(bank, 'tram-services-v2.bin')] : []),
    '--near-traffic-cache', join(bank, 'near-traffic-v1.bin'), '--departures', existsSync(join(timetable, 'bus-timetable-0.json')) ? timetable : join(main, 'public/data/praha_now'),
    ...(existsSync(stops) ? ['--stop-bank-cache', stops] : [])];
  const river = ['--boats', '--boat-model-cache', join(bank, 'river-boats-v1.bin'), '--ferries', '--ferry-model-cache', join(bank, 'ferry-service-v1.bin'),
    '--funiculars', '--funicular-model-cache', join(bank, 'funicular-v1.bin'), '--player-helicopters'];
  const args = ['--stream', '--source-atmosphere', '--rapier-r1', '--rapier-r2', ...(o.life || place.trams ? life : []), ...(o.river ? river : []), ...(set.ao ? ['--ao', set.ao] : []),
    '--scripted', '--mute', '--test-initial-time-ms', '1781604000000', '--test-render-hz', '20', '--test-step-budget-ms', '250',
    '--diagnostics', 'basic', '--resume', 'auto', '--start-screen', 'off', '--data', set.data, '--assets', set.assets,
    '--save-dir', save, '--test-port', String(port), '--width', width, '--height', height, '--gpu-backend', process.platform === 'darwin' ? 'auto' : 'dx12', '--present', 'immediate'];
  await slot.take();
  const child = spawn(set.game, args, { windowsHide: true, env: { ...process.env, NO_COLOR: '1',
    RUST_LOG: process.env.RUST_LOG ?? 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn' } });
  let log = '', s, seen = '', quiet = Date.now();
  for (const io of [child.stdout, child.stderr]) io.on('data', (d) => { log += d; });
  const until = Date.now() + 420_000 + (tour?.length ?? 0) * 100_000;
  const running = () => {
    if (Date.now() > until) throw Error('timed out');
    if (child.exitCode !== null) throw Error(`the game ended with ${child.exitCode}`);
  };
  const call = async (v) => {
    for (;;) {
      running();
      try { return await command(v, port); } catch (e) {
        if (v.op !== 'status' || !/command timeout/.test(e.message)) throw e;
        await delay(350);
      }
    }
  };
  const step = async (n) => {
    while (n > 0) {
      const reply = await call({ op: 'step', dt: 1 / 60, input: {}, count: Math.min(n, 120) });
      if (reply.batch?.completed) n -= reply.batch.completed; else await delay(150);
    }
    return call({ op: 'status' });
  };
  // Detailed house fronts are prepared after the ground, a few at a time, and until then
  // the flat far wall is drawn. They also wait for their contact shade, which only gets a
  // turn once no map tile is loading. Wait for all of them, until neither the fronts nor
  // the map have moved for 20 s, or two minutes in all.
  const fronts = async (label) => {
    let last = '', since = Date.now();
    const start = since, steps = [];
    const wanted = (c) => Math.min(c.high_walls ?? 0, c.considered_interest);
    for (;;) {
      const c = s.close_facades, t = s.streaming, now = Date.now();
      if (!c || (!c.pending_jobs && c.visible_walls >= wanted(c))) break;
      const seen = JSON.stringify([c.visible_walls, c.rows?.filter((r) => r.cpu || r.visible).length, t?.fine_ready, t?.coarse_ready, t?.collision_ready]);
      if (seen !== last) {
        last = seen; since = now;
        steps.push(`${Math.round((now - start) / 1000)} s: ${c.visible_walls} fronts, ${t?.fine_ready} of ${t?.wanted} tiles`);
      }
      if (now - since > 20_000 || now - start > 120_000) break;
      s = await step(6);
      await delay(100);
    }
    const c = s.close_facades;
    if (!c) return 'none';
    if (c.visible_walls < wanted(c)) {
      incomplete = true;
      console.error(`${label}: INCOMPLETE, flat walls where detailed fronts belong; do not judge or compare this picture.`
        + ` Waiting for: ${c.backpressure ?? 'nothing named'}. ${steps.slice(-12).join('; ')}`);
    }
    return `${c.visible_walls} of ${wanted(c)} after ${Math.round((Date.now() - start) / 1000)} s`;
  };
  // The steps above run faster than the clock, and the map loads by the clock. Go on once
  // the ground and the street rails are there, or nothing has moved for 30 s, or after three minutes.
  const arrived = async () => {
    let last = '', since = Date.now(), calm = 0, idle = since;
    const start = since;
    for (;;) {
      const t = s.streaming, rails = s.static_tram?.projection?.rails?.tiles ?? [], now = Date.now();
      const left = rails.filter((r) => !r.ready && !r.error).length;
      // Tiles kept for collisions alone never become fine, so wait for the work and not the count.
      calm = t?.pending_jobs || left ? 0 : calm + 1;
      if (!t || calm > 3) return;
      // After a move the last rails may never come; the ground alone is worth the long wait.
      if (t.pending_jobs) idle = now;
      if (tour && now - idle > 25_000) return;
      const seen = JSON.stringify([t.fine_ready, t.coarse_ready, left, s.passages?.neighbor_upgrade?.pending?.next]);
      if (seen !== last) { last = seen; since = now; }
      if (now - since > 30_000 || now - start > 180_000) {
        console.error(`${label}: went on with ${t.fine_ready} of ${t.wanted} tiles and ${left} without rails after ${Math.round((now - start) / 1000)} s`);
        return;
      }
      s = await step(6);
      await delay(250);
    }
  };
  const shown = [];
  try {
    while (!confirmsPort(log, port)) { running(); await delay(60); }
    for (;;) {
      s = await call({ op: 'status' });
      const usable = s.ready && s.graphics.ready && s.ground_ready && s.physics.ready && s.physics.r2_ready;
      if (usable && !s.streaming?.required_missing && s.streaming?.fine_ready >= 9) break;
      // A tile that failed never arrives: go on once nothing more has loaded for 12 s.
      const now = JSON.stringify([s.streaming?.fine_ready, s.streaming?.coarse_ready, s.streaming?.collision_ready]);
      if (now !== seen) { seen = now; quiet = Date.now(); }
      if (usable && s.tile_errors?.length && Date.now() - quiet > 12_000) break;
      if (s.failure) throw Error(JSON.stringify(s.failure));
      await delay(150);
    }
    s = await step(Number(o.settle));
    await arrived();
    for (const stop of tour ?? [undefined]) {
    try {
    let [name, facing, pitch] = [label, heading, o.pitch ?? place.pitch];
    if (stop) {
      const [la, lo, he = 0] = stop.at;
      // The map's own metres, from its middle.
      const [x, y] = [(lo - 14.4656) * 111320 * Math.cos(50.05965 * Math.PI / 180) * 1.0008, (la - 50.05965) * 111232];
      [name, facing, pitch] = [`${stop.name}${set.name && `-${set.name}`}`, he, stop.pitch ?? o.pitch];
      await call({ op: 'view', view: 'eye' });
      // While the last view's tiles are still being set up the game puts a move off.
      let sent;
      for (const begun = Date.now(); ; s = await step(6)) {
        try { sent = await call({ op: 'travel', x, y, h: (90 - he) * Math.PI / 180 }); break; } catch (e) {
          if (!/deferred/.test(e.message) || Date.now() - begun > 60_000) throw e;
        }
        await delay(250);
      }
      if (sent.error) throw Error(`${name}: ${sent.error}`);
      const start = Date.now();
      for (let steady = 0; steady < 4;) {
        s = await step(6);
        const near = Math.hypot(s.game.walker.x - x, s.game.walker.y - y) < 6;
        steady = near && s.ready && s.ground_ready && !s.streaming?.required_missing && s.streaming?.fine_ready >= 9 ? steady + 1 : 0;
        if (s.failure) throw Error(JSON.stringify(s.failure));
        if (Date.now() - start > 90_000) { console.error(`${name}: went on before the ground was ready`); break; }
        await delay(150);
      }
      s = await step(60);
      await arrived();
    }
    // From above last: the river arrives after the ground, and until then its bed is drawn.
    for (const view of (stop?.views ?? o.views).split(',').sort((a, b) => (a === 'overhead') - (b === 'overhead'))) {
      await call({ op: 'view', view });
      s = await step(view === 'overhead' ? 90 : 12);
      if (view !== 'overhead') {
        const turn = (90 - facing - Number(o.yaw)) * Math.PI / 180 - s.game.walker.h;
        const yaw = Math.atan2(Math.sin(turn), Math.cos(turn));
        await call({ op: 'orbit', yaw, pitch: Number(pitch ?? -0.06) });
        s = await step(24);
        shown.push(`${stop ? `${name} ` : ''}${view} ${await fronts(`${name}-${view}`)}`);
      }
      for (const begun = Date.now(); ; s = await step(6)) {
        try { await call({ op: 'capture', path: join(out, `${name}-${view}.png`) }); break; } catch (e) {
          if (!/preparing/.test(e.message) || Date.now() - begun > 40_000) throw e;
        }
        await delay(250);
      }
    }
    } catch (e) {
      // One place of a tour that can't be photographed doesn't cost the others.
      if (!stop || child.exitCode !== null || s?.failure || Date.now() > until) throw e;
      console.error(`${stop.name}: left out, ${e.message}`);
      writeFileSync(join(out, `${stop.name}-left-out.json`), JSON.stringify(s, null, 1));
      process.exitCode = 1;
      s = await step(6);
    }
    }
    const w = s.game.walker;
    if (s.tile_errors?.length) console.log(`${label}: tile errors ${JSON.stringify(s.tile_errors).slice(0, 400)}`);
    console.log(`${label}: x ${w.x.toFixed(1)} y ${w.y.toFixed(1)}, ${o.views} in ${out}; detailed fronts drawn: ${shown.join(', ') || 'not asked for'}`);
    await call({ op: 'shutdown' });
  } catch (e) {
    // The game sizes its memory from what is free as it starts, and gives up at once when
    // that is short for a moment. Say how much there was, and try once more.
    if (!again && /GPU envelope|HDR target/.test(log)) {
      const free = spawnSync('nvidia-smi', ['--query-gpu=memory.used,memory.free', '--format=csv,noheader'], { encoding: 'utf8' }).stdout?.trim();
      console.error(`${label}: too little graphics memory at the start (used, free: ${free}); trying once more in 20 s`);
      retry = true;
      return;
    }
    console.error(`${label}: ${e.message}\n${log.slice(-1500)}`);
    if (s) writeFileSync(join(out, `${label}-last.json`), JSON.stringify(s));
    child.kill();
    process.exitCode = 1;
  } finally {
    writeFileSync(join(out, `${label}.log`), log);
    if (child.exitCode === null) await Promise.race([new Promise((r) => child.once('exit', r)), delay(5000)]);
    if (!process.exitCode) try { rmSync(save, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {}
    slot.rest?.();
    if (retry) { await delay(20_000); await look(place, hour, slot, set, tour, true); }
  }
}

let incomplete = false;
// Quiet times agreed with others on this machine: [{ from, until }] in milliseconds.
async function quietOver() {
  const file = join(homedir(), '.cache/streets-of-prague/quiet.json');
  for (let said = false; ; await delay(3000)) {
    let times = [];
    try { times = JSON.parse(readFileSync(file, 'utf8')); } catch {}
    const now = times.find((q) => Date.now() > q.from - 90_000 && Date.now() < q.until);
    if (!now) return;
    if (!said) { said = true; console.error(`quiet time until ${new Date(now.until).toTimeString().slice(0, 5)}`); }
  }
}
// The game keeps an eighth of the machine's memory free and gives up as it starts when what
// is left can't hold the map, which happens while several builds run. Wait for enough before
// a load, with no turn taken, so that nobody queues behind it.
const NEEDED = Number(process.env.SOP_LOOK_MEMORY_GB || (process.platform === 'darwin' ? 5.5 : 9));
async function enoughMemory() {
  if (process.platform !== 'win32' && process.platform !== 'darwin') return;
  const start = Date.now();
  for (let good = 0, said = false; good < 3;) {
    // As the game reads it: on Windows the smaller of free memory and what can still be
    // promised, on a Mac the free pages and the files' cache that can be dropped.
    let free;
    if (process.platform === 'darwin') {
      const text = spawnSync('vm_stat', { encoding: 'utf8' }).stdout ?? '';
      const [size, idle, inactive, files] = ['page size of', 'Pages free:', 'Pages inactive:', 'File-backed pages:'].map((k) => Number(text.match(new RegExp(`${k}\\s+(\\d+)`))?.[1]));
      free = (idle + Math.min(inactive, files)) * size / 1024 ** 3;
    } else {
      const text = spawnSync('powershell', ['-NoProfile', '-Command',
        '$o=Get-CimInstance Win32_OperatingSystem; [math]::Min($o.FreePhysicalMemory,$o.FreeVirtualMemory)'], { encoding: 'utf8' }).stdout;
      free = Number(text) / 1024 ** 2;
    }
    if (!(free > 0)) return;
    good = free >= NEEDED ? good + 1 : 0;
    if (!good && !said) { said = true; console.error(`${free.toFixed(1)} GB of memory free, waiting for ${NEEDED}…`); }
    if (Date.now() - start > 45 * 60_000) { console.error(`still only ${free.toFixed(1)} GB free after 45 minutes; trying anyway`); return; }
    if (good < 3) await delay(good ? 3000 : 10_000);
  }
}

const loads = places.reduce((n, place) => n + hoursAt(place).length, 0) * sets.length * tours.length;
if (loads > 4) throw Error(`${loads} loads in one run; at most 4`);
const where = /[\\/]worktrees[\\/]/.test(root) ? basename(root) : 'the main checkout';
if (entries().some((e) => e.where === where && e.what?.startsWith('rust-look'))) throw Error(`${where} already has a run queued; add the places to that one or wait`);
const last = join(homedir(), '.cache/streets-of-prague', `look-${where.replaceAll(' ', '-')}`);
const pause = existsSync(last) ? statSync(last).mtimeMs + 600_000 - Date.now() : 0;
if (pause > 0) { console.error(`last run was recent; waiting ${Math.ceil(pause / 1000)} s`); await delay(pause); }
process.on('exit', () => writeFileSync(last, ''));
const slot = await checkIn('game', `rust-look.mjs ${o.spots ?? o.name}`);
for (const place of places) for (const hour of hoursAt(place)) for (const tour of tours) for (const set of sets) { await enoughMemory(); await quietOver(); await look(place, hour, slot, set, tour); }
// 3: every picture was taken, but at least one lacks its detailed house fronts.
process.exit(process.exitCode ?? (incomplete ? 3 : 0));

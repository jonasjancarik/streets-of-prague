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
//   --weather clear   clear, cloudy, rain, storm, snow or mist
//   --gpu-backend auto   match native play, or pin dx12 or vulkan
//   --dlss-nr            verify the experimental Vulkan worker in an exclusive slot
//   --nr-pair            also save the identical pre-HUD frame before and after NR
//   --dpr 0.75           fixed world pixel ratio, preserving HUD resolution
//   --reflections mirror   none, lights or mirror
//   --pitch -0.08     camera pitch in radians; --yaw 30 turns right of the heading (degrees)
//   --fov 20          vertical degrees for the walking camera (8 to 80), overrides a named lens
//   --no-hud          omit interface overlays from the PNG without changing live settings
//   --compare-gi      capture off and on at eye height, plus original probes on a trial build
//   --tour FILE       more places in the same load, in place of the one asked for: a line each of
//                     `name latitude,longitude,heading [pitch] [eye,third,overhead]`. The player's
//                     car stands about 5 m north of every one
//                     A comma list of files is a load for each
//   --life            with traffic, buses, people and the services; --trams adds trams
//                     (scripted runs stop at some places on a tram shade limit)
//   --river           with boats, ferries, the funicular and helicopters
//   --ao 1            ambient shading for this run: off, 1, 2, 3 or street (default as set)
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
// The shared queue gives benchmarks priority and serializes picture loads.
// A checkout can queue one batch of up to four loads. Each load yields its
// place to waiting jobs before the next one starts.
// (Imports run before any statement, so the limit is itself the first import.)
import 'data:text/javascript,process.env.SOP_MAX_GAMES="1"';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { compareStreetGi, defaultBank, sceneBackend, pendingRailPictures, pictureLog, sceneLaunch, verifyScene, waitForMachine, walkingLens } from './rust-scene.mjs';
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
  pitch: { type: 'string' }, yaw: { type: 'string', default: '0' }, fov: { type: 'string' },
  life: { type: 'boolean', default: false }, trams: { type: 'boolean', default: false },
  bin: { type: 'string' }, assets: { type: 'string' }, size: { type: 'string', default: '1600x1000' },
  settle: { type: 'string', default: '330' }, ao: { type: 'string' }, sets: { type: 'string' }, tour: { type: 'string' }, quality: { type: 'string' },
  map: { type: 'string' }, river: { type: 'boolean', default: false }, reflections: { type: 'string' }, 'no-hud': { type: 'boolean' },
  'compare-gi': { type: 'boolean' }, 'gpu-backend': { type: 'string' }, 'dlss-nr': { type: 'boolean' }, 'nr-pair': { type: 'boolean' }, dpr: { type: 'string' },
  'dlss-nr-preset': { type: 'string' },
} });
if (!o.out || !(o.spots || o.at)) { console.error('needs --out DIR and --spots a,b or --at lat,lon,heading'); process.exit(2); }

o['gpu-backend'] = sceneBackend(o['gpu-backend']);
if (o['nr-pair'] && !o['dlss-nr']) throw Error('--nr-pair requires --dlss-nr');
if (o['dlss-nr-preset'] !== undefined && (!o['dlss-nr'] || !['full','lite'].includes(o['dlss-nr-preset']))) throw Error('Use --dlss-nr --dlss-nr-preset full or lite');
if (o['compare-gi']) {
  if (!o.tour && !o.views.split(',').includes('eye')) throw Error('--compare-gi needs the eye view');
  o['no-hud'] = true;
}

const named = JSON.parse(readFileSync(join(root, 'scripts/rust-look-spots.json'), 'utf8'));
const places = o.at
  ? [{ name: o.name, at: o.at.split(',').map(Number) }]
  : (o.spots === 'all' ? Object.keys(named) : o.spots.split(',')).map((asked) => {
      const [name, own = ''] = asked.split('@'), [hour, trams] = own.split('+');
      if (!named[name]) throw Error(`no place "${name}"; there are ${Object.keys(named).join(', ')}`);
      return { name, ...named[name], hour: hour || undefined, trams: trams === 'trams' };
    });
for (const place of places) place.fov = walkingLens(o.fov ?? place.fov);
const usualBank = resolve(o.map ?? defaultBank(main));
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
  const quality = o.quality ?? (tour ? 'ultra' : 'auto');
  const { port, args } = await sceneLaunch({ save, place, hour, quality, set, options: o, width, height });
  if (o['dlss-nr']) args.push('--dlss-nr');
  if (o['dlss-nr-preset']) args.push('--dlss-nr-preset', o['dlss-nr-preset']);
  if (o.dpr !== undefined) args.push('--dpr', o.dpr);
  await slot.take();
  const child = spawn(set.game, args, { windowsHide: true, env: { ...process.env, NO_COLOR: '1',
    ...(o['compare-gi'] ? { SOP_PROBE_GI: '1' } : {}),
    ...(o['nr-pair'] ? { SOP_NR_CAPTURE: '1' } : {}),
    RUST_LOG: pictureLog() + (o['dlss-nr'] ? ',sop_render::dlss_nr=info' : '') } });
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
    let lastProgress = Date.now();
    while (n > 0) {
      const reply = await call({ op: 'step', dt: 1 / 60, input: {}, count: Math.min(n, 120) });
      if (reply.batch?.completed) {
        n -= reply.batch.completed;
        lastProgress = Date.now();
      } else {
        if (Date.now() - lastProgress > 120_000) {
          const state = await call({ op: 'status' });
          throw Error('No simulation progress for 120 s. ' + JSON.stringify({
            batch: reply.batch, failure: state.failure, missing: state.streaming?.required_missing,
            parking: state.parking?.wait, trams: state.trams?.wait, fronts: state.close_facades?.visible_walls,
          }));
        }
        await delay(150);
      }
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
      const t = s.streaming, left = pendingRailPictures(s), now = Date.now();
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
    if (o['dlss-nr']) {
      const deadline = Date.now() + 60_000;
      while (!log.includes('DLSS NR Vulkan pre-HUD frame')) {
        if (log.includes('DLSS NR disabled') || Date.now() > deadline) throw Error('NR did not initialize before capture');
        await step(2);
        await delay(50);
      }
    }
    for (const stop of tour ?? [undefined]) {
    try {
    let [name, facing, pitch] = [label, place.at[2] ?? 0, o.pitch ?? place.pitch];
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
        await call({ op: 'orbit', yaw, pitch: Number(pitch ?? -0.06), fov: place.fov });
        s = await step(24);
        shown.push(`${stop ? `${name} ` : ''}${view} ${await fronts(`${name}-${view}`)}`);
        if (view === 'eye' && place.fov !== undefined && !(Math.abs(s.camera?.fov - place.fov) < .01)) {
          throw Error('This build did not apply the requested walking lens');
        }
      }
      const capture = async (label) => {
        await call({ op: 'capture', path: join(out, `${label}.png`), hide_hud: o['no-hud'] });
        if (!o['no-hud'] && !o['nr-pair']) return;
        const frame = JSON.parse(readFileSync(join(out, `${label}.json`), 'utf8'));
        if (o['no-hud'] && !frame.hud_omitted) throw Error('This build did not omit the HUD');
        if (o['nr-pair']) {
          const nr = frame.dlss_nr;
          if (!nr?.geometry_pixels || !(nr.rgb_mae > 0) || !(nr.depth_range[1] > nr.depth_range[0])) {
            throw Error('NR pair is unchanged or lacks varying world depth in ' + label);
          }
          for (const plane of ['input', 'output']) {
            const bytes = readFileSync(join(out, `${label}.nr-${plane}.png`));
            if (bytes.readUInt32BE(16) !== nr.size[0] || bytes.readUInt32BE(20) !== nr.size[1]) {
              throw Error('Wrong NR image size in ' + label);
            }
          }
        }
        return frame;
      };
      for (const begun = Date.now(); ; s = await step(6)) {
        try {
          await capture(`${name}-${view}`);
          break;
        } catch (e) {
          if (!/preparing/.test(e.message) || Date.now() - begun > 40_000) throw e;
        }
        await delay(250);
      }
      if (view === 'eye' && o['compare-gi']) {
        const trial = process.env.SOP_SOLARI === '1' ? 'solari' : process.env.SOP_DDGI === '1' ? 'ddgi' : undefined;
        await compareStreetGi(call, mode => capture(`${name}-eye-gi-${mode}`), trial);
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
    if (o['dlss-nr'] && (!log.includes('DLSS NR Vulkan pre-HUD frame') || /DLSS NR disabled|uncaptured GPU error|DeviceLost/.test(log))) {
      throw Error('DLSS NR did not stay active. Check the game log for the worker result.');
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
    if (child.exitCode === null) await Promise.race([new Promise((r) => child.once('exit', r)), delay(5000)]);
    writeFileSync(join(out, `${label}.log`), log);
    if (o['dlss-nr'] && !retry && !process.exitCode && child.exitCode !== 0) {
      child.kill();
      console.error(label + ' failed to shut down normally after NR');
      process.exitCode = 1;
    }
    if (!process.exitCode) try { rmSync(save, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {}
    slot.rest?.();
    if (retry) { await delay(20_000); await look(place, hour, slot, set, tour, true); }
  }
}

let incomplete = false;

const loads = places.reduce((n, place) => n + hoursAt(place).length, 0) * sets.length * tours.length;
if (loads > 4) throw Error(`${loads} loads in one run; at most 4`);
const where = /[\\/]worktrees[\\/]/.test(root) ? basename(root) : 'the main checkout';
if (entries().some((e) => e.where === where && e.what?.startsWith('rust-look'))) throw Error(`${where} already has a run queued; add the places to that one or wait`);
for (const set of sets) {
  const trams = o.trams || places.some(p => p.trams);
  verifyScene(set, main, { life: o.life || trams, trams, river: o.river });
}
const slot = await checkIn(o['dlss-nr'] ? 'bench' : 'game', `rust-look.mjs ${o.spots ?? o.name}`);
for (const place of places) for (const hour of hoursAt(place)) for (const tour of tours) for (const set of sets) {
  await waitForMachine();
  await look(place, hour, slot, set, tour);
}
// 3: every picture was taken, but at least one lacks its detailed house fronts.
process.exit(process.exitCode ?? (incomplete ? 3 : 0));

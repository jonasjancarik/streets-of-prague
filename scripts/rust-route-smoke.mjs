// Playable native integration, not a performance or audible-loudness qualification.
// Build the current release first, then: node scripts/rust-route-smoke.mjs
// Optional --binary=PATH. The only launched game is this script's owned child.
import {spawn} from 'node:child_process';
import {mkdirSync, writeFileSync, readFileSync, existsSync} from 'node:fs';
import {createServer} from 'node:net';
import {createHash} from 'node:crypto';
import {join, resolve} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {checkRadio} from './rust-smoke-radio.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';

const root = resolve(import.meta.dirname, '..');
const option = name => process.argv.slice(2).find(a => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const binary = resolve(root, option('binary') ?? `rust/target/release/sop-native${process.platform === 'win32' ? '.exe' : ''}`);
const binaryHash = createHash('sha256').update(readFileSync(binary)).digest('hex');
const facadeCache = option('facade-cache');
const deviceLoss = process.argv.includes('--device-loss');
const fast = process.argv.includes('--fast');
const radioCheck = process.argv.includes('--radio-check');
const occupiedRestoreCheck = process.argv.includes('--occupied-restore-check');
const wireCheck = process.argv.includes('--wire-check');
const cockpitCheck = process.argv.includes('--cockpit-check');
const audioRangeCheck = process.argv.includes('--audio-range-check');
const menuLang = option('menu-lang');
const seedProfile = option('seed-profile');
assert(!menuLang || menuLang === 'cs', 'this observer supports a canonical Czech menu preference');
assert(!(fast && radioCheck), 'live radio requires real output and wall time');
assert(!(radioCheck && occupiedRestoreCheck), 'select one occupied restore scenario');
const expectedSamples = Number(option('samples') ?? 4);
const out = join(root, 'docs/evidence/rust-playable-route', `${Date.now()}-${process.pid}`);
assert(!existsSync(out), 'fresh evidence only');
mkdirSync(out, {recursive: true});
const profile = join(out, 'profile');
let seedHash;
if(seedProfile) {
  const raw=readFileSync(join(resolve(root,seedProfile),'kv-736176653a68616e643a31.json'));
  assert(raw.length<=1024*1024,'source seed byte bound');
  const seed=(await sourceValidator()).upgrade(JSON.parse(raw));
  assert(seed&&seed.v===2&&seed.area==='ujezd'&&seed.car===null&&seed.clock===43200,
    'supply a genuine noon on-foot Újezd hand:1 seed');
  mkdirSync(profile,{recursive:true});
  writeFileSync(join(profile,'kv-736176653a68616e643a31.json'),raw);
  seedHash=createHash('sha256').update(raw).digest('hex');
}
const index = JSON.parse(readFileSync(join(root, 'public/data/ujezd_now/index.json')));
const tileAt = (x, y) => `${Math.floor((x + index.origin[0]) / index.tile)}_${Math.floor((y + index.origin[1]) / index.tile)}`;
const sleep = ms => new Promise(r => setTimeout(r, ms));
const trace = [], tiles = new Set(), children = [];
let active, last;
const slot = await checkIn('bench', 'Exclusive native playable Prague route correctness (no timing)');
await slot.take();

function record(label, s = last) {
  assert(trace.length < 120, 'bounded milestone trace exhausted');
  trace.push({label, run: active?.number, frame: s.frames, tile: tileAt(...actor(s)),
    game: {driving: s.game.driving, paused: s.game.paused, elapsed: s.game.elapsed,
      walker: [s.game.walker.x, s.game.walker.y, s.game.walker.h],
      car: [s.game.car.x, s.game.car.y, s.game.car.h], speed: speed(s),
      collisions: s.game.collisions, walked: s.game.distance_walked, driven: s.game.distance_driven},
    ground: {ready: s.ground_ready, blocked: s.blocked, height: s.ground},
    follow: s.follow_camera, settings: s.audio_settings, audio: {device: s.audio.device,
      on: s.audio_on, context: s.audio_context, foreground: s.audio.foreground_submission},
    preferences: s.audio_preferences, facades: s.facades, stone_material: s.stone_material, wires: s.wires, cockpit:s.cockpit,
    save: s.save, progress: s.progress});
}
const actor = s => s.game.driving ? [s.game.car.x, s.game.car.y] : [s.game.walker.x, s.game.walker.y];
const speed = s => Math.hypot(s.game.car.vx, s.game.car.vy);
function valid(s) {
  assert.equal(s.handling, 'physical');
  assert.equal(s.shared_lighting.hdr_samples, expectedSamples, 'unexpected live HDR sample count');
  assert(s.ground_ready, 'active actor ground became unavailable');
  assert(!s.blocked && Number.isFinite(s.ground), 'active actor entered blocked/invalid ground');
  assert(s.follow_camera, 'current native follow-camera diagnostics are required');
  assert.equal(s.follow_camera.error, null, 'native chase camera failed');
  assert(!s.camera_blocked, 'native camera entered blocked ground');
  assert.equal(s.game.collisions, 0, 'unintended route collision');
  assert(s.detailed_avatar.gpu_ready, 'detailed avatar disappeared');
  if (s.tile_errors?.length) assert.fail(`streamed tile errors: ${JSON.stringify(s.tile_errors)}`);
  const tile = tileAt(...actor(s));
  if (!tiles.has(tile)) { tiles.add(tile); record(`entered-${tile}`, s); }
  return s;
}
async function call(value) {
  assert(active?.confirmed && !active.exited, 'only a confirmed owned child may receive commands');
  last = await send(value, active.port);
  return last;
}
async function ready(label) {
  const until = Date.now() + 90000;
  while (Date.now() < until) {
    assert(!active.exited, active.log);
    const s = await call({op: 'status'});
    if (s.ready && s.graphics?.ready && !s.graphics.initializing && !s.restoring && s.ground_ready
      && !s.streaming.pending_jobs && s.streaming.coarse_ready === s.streaming.wanted && !s.save.busy
      && (!wireCheck || wireReady(s))) {
      valid(s); record(label, s); return s;
    }
    await sleep(50);
  }
  throw Error(`native readiness timeout: ${label}`);
}
function wireReady(s) {
  const wire=s.wires, cpu=wire?.cpu;
  const row=cpu?.rows?.find(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===2);
  return wire?.gpu?.ready&&cpu?.profile==='NativeKnown'&&!cpu.pending_jobs
    &&cpu.rows.every(r=>r.permanent||(r.cpu_ready&&r.uploaded))
    &&row?.cpu_ready&&row.uploaded&&row.geometry?.wire_vertices>0&&row.geometry?.standing>0;
}
async function start(extra = []) {
  assert(!active, 'old owned child must retire before reload');
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'), binaryHash, 'executable changed');
  const reservation = createServer();
  await new Promise((r, j) => { reservation.once('error', j); reservation.listen(0, '127.0.0.1', r); });
  const port = reservation.address().port;
  await new Promise((r, j) => reservation.close(e => e ? j(e) : r()));
  const args = ['--stream', '--source-atmosphere', '--scripted', ...(fast?['--mute','--test-render-hz','5']:[]), '--diagnostics', 'basic',
    '--data', join(root, 'public/data/ujezd_now'), '--assets', join(root, 'public'),
    '--save-dir', profile, '--test-port', String(port), '--width', '960', '--height', '640',
    ...(facadeCache ? ['--facade-cache', resolve(root, facadeCache)] : []),
    ...(seedProfile&&children.length===0?['--resume','hand:1']:[]), ...extra];
  const child = spawn(binary, args, {cwd: root, windowsHide: true,
    env: {...process.env, NO_COLOR: '1', RUST_LOG: 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
  const a = active = {child, port, args, number: children.length, confirmed: false, exited: false, log: ''};
  children.push(a);
  a.done = new Promise(r => {
    child.on('error', error => { a.exited = true; r({error: String(error)}); });
    child.on('exit', (code, signal) => { a.exited = true; r({code, signal}); });
  });
  child.stdout.on('data', b => a.log += b);
  child.stderr.on('data', b => a.log += b);
  a.timer = setTimeout(() => child.kill(), 600000);
  const until = Date.now() + 20000;
  while (Date.now() < until) {
    assert(!a.exited, a.log);
    const plain = a.log.replace(/\x1b\[[0-9;]*m/g, '');
    if (plain.split('\n').some(l => l.includes('native test API listening') && l.includes(String(port)))) {
      a.confirmed = true; break;
    }
    await sleep(30);
  }
  assert(a.confirmed, 'owned child did not confirm its dynamic API port');
  let s = await ready(extra.length ? 'reload-ready' : 'cold-ready');
  if(menuLang&&s.pause_menu.state.language!==menuLang) {
    const before={clock:s.progress.clock,elapsed:s.game.elapsed};
    await call({op:'pause_menu',action:'toggle'});
    s=await call({op:'pause_menu',action:'language'}); // Same action as ordinary paused L.
    assert(s.game.paused&&s.pause_menu.state.language===menuLang);
    assert.equal(String(s.pause_menu.state.language_receipt).toLowerCase(),'stored');
    assert.deepEqual({clock:s.progress.clock,elapsed:s.game.elapsed},before,'language choice advanced gameplay');
    assert.equal(readFileSync(join(profile,'kv-6c616e67.json'),'utf8'),menuLang,'canonical language preference not stored');
    await capture('language-choice-cs');
    await call({op:'pause_menu',action:'close'});
    s=await ready('language-selected-through-pause');
    record('ordinary-language-choice-stored',s);
  }
  if(!fast){
    s = await call({op: 'audio_start'}); // Same installed constructor gesture; no --mute.
    assert(s.audio.device && s.audio_context.present && s.audio_context.running,
      `actual audio output unavailable: ${s.audio_context.error}`);
    assert(s.audio.samples.every(Boolean), 'required foreground samples unavailable');
  }
  return valid(s);
}
async function stop() {
  const a = active;
  await call({op: 'shutdown'});
  let exitTimer;
  let result;
  try {
    result = await Promise.race([a.done, new Promise((_, reject) => {
      exitTimer = setTimeout(() => reject(Error('final save/exit timed out')), 20000);
    })]);
  } finally { clearTimeout(exitTimer); }
  assert.equal(result.code, 0, a.log);
  assert(!/panicked|uncaptured GPU error/i.test(a.log), a.log);
  clearTimeout(a.timer);
  writeFileSync(join(out, `native-${a.number}.log`), a.log);
  active = null;
}
const fixed=fixedStepper({call,validate:valid,fast});
const steps=fixed.step;
async function menuReload(label) {
  await call({op:'pause_menu',action:'toggle'});
  let s;
  for(let i=0;i<5;i++) {
    s=await call({op:'status'});
    if(s.pause_menu.state.selected===2)break;
    await call({op:'pause_menu',action:'down'});
  }
  await call({op:'pause_menu',action:'activate'});
  const until=Date.now()+15000;
  do { s=await call({op:'status'}); if(s.saved_games.operation==='Idle'&&s.saved_games.state.selected_slot==='hand:1')break; await sleep(30); } while(Date.now()<until);
  assert.equal(s.saved_games.state.selected_slot,'hand:1');
  await call({op:'saved_games',action:'activate'});
  await call({op:'saved_games',action:'activate'});
  s=await ready(label);
  assert.equal(s.pause_menu.state.notice,'Loaded');
  return s;
}
async function capture(name, view) {
  if (view) {
    await call({op: 'view', view});
    await steps({handbrake: true}, 30); // Settle source camera transitions, not just a zero-dt screenshot.
  }
  if(wireCheck) {
    // Changing view can demand new optional rows while the actor is stationary.
    // Drain those real jobs before asserting a stable qualification capture.
    const until=Date.now()+30000;
    let ready=false;
    while(Date.now()<until) {
      const current=await call({op:'status'});
      if(wireReady(current)&&!current.streaming.pending_jobs
        &&current.streaming.coarse_ready===current.streaming.wanted){ready=true;break;}
      await sleep(30);
    }
    assert(ready,'standing wire capture readiness did not converge');
  }
  await call({op: 'capture', path: join(out, `${name}.png`)});
  const captured=JSON.parse(readFileSync(join(out,`${name}.json`)));
  assert.equal(captured.capture_samples,expectedSamples,'capture used a different HDR sample count');
  if (facadeCache && name==='cold-third') {
    assert(captured.capture_draw.world_stone_draws>0,'prepared stone geometry was not actually drawn');
    assert.equal(captured.capture_draw.world_stone_fallback_draws,0,'stone material unexpectedly used FlatLit');
  }
  if(view==='overhead')assert.equal(captured.capture_draw.world_stone_draws,0,'fine stone leaked into overhead');
  if(wireCheck) {
    assert(wireReady(captured),'standing source wires lost their real prepared tile/GPU owner');
    if(name==='wire-third')assert(captured.capture_draw.tram_wire_draws>0
      &&captured.capture_draw.tram_wire_triangles>0,'route capture has no actual wire draws');
  }
  if(cockpitCheck) {
    const active=view==='eye'&&captured.game.driving,c=captured.cockpit;
    assert.equal(c?.profile,active?'NativeCockpit':null);
    assert.equal(c.render.original_hatch,active);assert.equal(c.render.self_hidden,active);
    assert.equal(c.render.city,null,'original Hatch view selected a city body');
    if(active){assert.equal(captured.camera.fov,55);assert.equal(captured.camera.near,.055);assert(c.hide_self&&c.hide_own_glazing&&!c.refusal);assert(Math.abs(c.local_eye[0]+.04)<1e-6&&Math.abs(c.local_eye[1]-1.28)<1e-6&&Math.abs(c.local_eye[2]+.42)<1e-6,'source Hatch VR-seat anchor changed');}
  }
}
async function saved(name) {
  await call({op: 'save', slot: name});
  const until = Date.now() + 15000;
  while (Date.now() < until) {
    const s = await call({op: 'status'});
    if (!s.save.busy) {
      assert.equal(s.save.last_slot, name, JSON.stringify(s.save));
      return valid(s);
    }
    await sleep(30);
  }
  throw Error('manual save did not complete');
}
async function menuPreview() {
  let s=await call({op:'pause_menu',action:'toggle'});
  assert(s.game.paused&&s.pause_menu.state.language===menuLang);
  await capture('pause-menu-cs');
  for(let i=0;i<5&&s.pause_menu.state.selected!==2;i++)s=await call({op:'pause_menu',action:'down'});
  assert.equal(s.pause_menu.state.selected,2);
  await call({op:'pause_menu',action:'activate'});
  const until=Date.now()+15000;
  do {s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);
  assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
  assert.equal(s.saved_games.state.language,menuLang);
  assert(s.saved_games.state.entries>0,'actual saved-game summary absent');
  await capture('saved-games-cs');
  await call({op:'saved_games',action:'back'});
  s=await call({op:'pause_menu',action:'close'});
  assert(!s.game.paused&&!s.pause_menu.state.open&&!s.saved_games.state.open);
  record('czech-menus-ordinary-actions',s);
}
// Actual connected directed drive edges: Zborovska S -> Petrinska E ->
// Janackovo N -> Vitezna W -> Zborovska S. The old benchmark rectangle
// crossed the pedestrian steps at Vsehrdova and is retained only as old evidence.
const route = [[0.06,-209.74],[0.34,-217.46],[10.62,-216.71],[70.15,-212.37],
  [75.16,-212.19],[71.71,-115.05],[68.18,-47.98],[67.31,-35.66],
  [66.81,-28.14],[66.7,-26.44],[-3.25,-29.31],[-3.51,-31.21],
  [-5.49,-39.22],[-5.63,-50.81],[-4.02,-95.91],[-2.4,-147.98],
  [-1.91,-155.23],[-1.05,-179]];
const wrap = n => Math.atan2(Math.sin(n),Math.cos(n));
async function parkingTurn(s) {
  // The ordinary parked hatch faces north on this southbound street. A slow
  // three-point turn changes heading through real Physical controls, not Place.
  const initial=s.game.car.h;
  let turned=0,lastHeading=initial;
  for (const [target,direction,steer] of [[1.2,1,1],[2.5,-1,-1],[Math.PI,1,1]]) {
    for(let frame=0;frame<2400 && turned<target;frame++) {
      const c=s.game.car,forward=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);
      s=await steps({throttle:Math.max(-.5,Math.min(.5,(direction*.75-forward)*1.2)),steer});
      turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;
      assert(turned>-.2,'parking steering turned against the planned manoeuvre');
    }
    assert(turned>=target,'bounded Physical parking turn did not reach heading');
    s=await steps({handbrake:true},180);
    // Braking can finish a small part of the turn; keep measuring actual pose.
    turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;
    record(`parking-turn-${direction}-${target.toFixed(2)}`,s);
  }
  assert(Math.abs(wrap(s.game.car.h-(initial+Math.PI)))<.15,'parking manoeuvre did not face south');
  return s;
}
function pursuit(s, segment, start) {
  const c = s.game.car, a = segment ? route[segment - 1] : start, b = route[segment];
  const dx = b[0] - a[0], dy = b[1] - a[1], len2 = dx * dx + dy * dy;
  const t = Math.max(0, Math.min(1, ((c.x - a[0]) * dx + (c.y - a[1]) * dy) / len2));
  if (t > .98 && Math.hypot(c.x - b[0], c.y - b[1]) < (segment === route.length - 1 ? 3 : 7))
    return {reached: true};
  let left = 6, at = [a[0] + dx * t, a[1] + dy * t];
  for (let k = segment; k < route.length; k++) {
    const end = route[k], d = Math.hypot(end[0] - at[0], end[1] - at[1]);
    if (d >= left) { at = [at[0] + (end[0] - at[0]) * left / d, at[1] + (end[1] - at[1]) * left / d]; break; }
    left -= d; at = end;
  }
  const v = speed(s), distance = Math.hypot(at[0] - c.x, at[1] - c.y);
  const error = Math.atan2(Math.sin(Math.atan2(at[1] - c.y, at[0] - c.x) - c.h),
    Math.cos(Math.atan2(at[1] - c.y, at[0] - c.x) - c.h));
  const curve = 2 * Math.sin(error) / Math.max(distance, 3);
  const range = Math.min(Math.atan(2.42 / 5.28), .065 + Math.atan(2.42 * 12 / (v * v + 1)));
  const clamp = n => Math.max(-1, Math.min(1, n));
  return {input: {throttle: clamp(((Math.abs(error) > .3 ? 2 : 3.5) - v) * .8),
    steer: clamp((Math.atan(2.42 * curve) + .0027 * v * v * curve) / range)}};
}

try {
  let s = await start();
  if (facadeCache) {
    assert.equal(s.facades?.errors.length, 0, 'derived facade cache was rejected');
    assert(s.facades.tiles.length >= 2, 'route facade tiles are not resident');
    assert(s.stone_material?.ready && s.stone_material.chunks > 0, 'live stone material is unavailable');
    record('prepared-facades-ready', s);
  }
  assert(!s.game.driving && !s.game.paused);
  assert.equal(tileAt(...actor(s)), '2_1', 'this route requires actual default Zborovska spawn');
  assert(Math.hypot(s.game.walker.x - 2.7, s.game.walker.y + 184) < .01, 'default walker spawn changed');
  const hatchStart=seedProfile?[s.game.walker.x-2,s.game.walker.y+5]:[1,-179];
  assert(Math.hypot(s.game.car.x-hatchStart[0],s.game.car.y-hatchStart[1])<.01,
    seedProfile?'on-foot restore starter Hatch placement changed':'default hatch spawn changed');
  await capture('cold-third');
  if(deviceLoss) {
    const before={game:s.game,progress:s.progress,facades:s.facades};
    const generation=s.graphics.generation;
    await call({op:'gpu_destroy'});
    s=await ready('recreated-pages-and-material');
    assert.equal(s.graphics.generation,generation+1);
    assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');
    assert.deepEqual({game:s.game,progress:s.progress,facades:s.facades},before,'GPU recreation changed retained gameplay/world');
    assert(s.stone_material.ready && (fast || (s.audio.device && s.audio_context.running)));
    await capture('recreated-third');
  }
  await capture('cold-eye', 'eye');
  await capture('cold-top', 'overhead');
  await call({op: 'view', view: 'third'});
  s = await steps({}, 30);
  s = await steps({throttle: 1}, 45);
  assert(s.game.distance_walked > 1, 'ordinary walking did not move');
  record('walked-to-hatch', s);
  await capture('walking-third');
  s = await call({op: 'interact'});
  assert(s.game.boarding.play, 'ordinary interaction skipped timed boarding');
  for (let i = 0; i < 360; i++) {
    s = await steps();
    if (s.game.driving && !s.game.boarding.play) break;
  }
  assert(s.game.driving && !s.game.boarding.play, 'timed hatch entry did not complete');
  record('occupied-physical-hatch', s);
  if (occupiedRestoreCheck) {
    s=await saved('hand:1');
    const file=slot=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
    const raw=readFileSync(file('hand:1'),'utf8'),savedData=JSON.parse(raw);
    const generation=s.graphics.generation;
    function restored(s) {
      assert(s.game.driving&&!s.game.boarding.play,'source restore did not quick-seat before stepping');
      assert.equal(s.progress.clock,savedData.clock,'restore advanced saved time');
      assert.equal(s.game.elapsed,0,'restore required hidden simulation steps');
      assert.equal(s.game.car.class,'hatch');
    }
    s=await menuReload('occupied-menu-load');restored(s);
    assert.equal(s.graphics.generation,generation,'menu restore recreated GPU');
    assert.equal(readFileSync(file('auto'),'utf8'),raw,'menu restore rewrote source save');
    await capture('quick-menu-third','third');record('quick-menu-seated',s);
    await stop();
    s=await start(['--resume','hand:1']);restored(s);
    await capture('quick-process-top','overhead');record('quick-process-seated',s);
    s=await call({op:'interact'});
    assert(s.game.driving&&s.game.boarding.play?.kind==='out','ordinary E exit skipped source timing');
    for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
    assert(!s.game.driving&&!s.game.boarding.play,'ordinary timed exit failed after quick restore');
    await capture('quick-restored-pedestrian-eye','eye');
    await stop();
    writeFileSync(join(out,'result.json'),JSON.stringify({passed:true,correctness_only:true,
      performance_qualified:false,audio_output_checked:!fast,fast_correctness:fast,
      scope:'ordinary timed Hatch entry, exact-clock immediate menu/fresh restore, ordinary timed exit and pedestrian Eye',
      binary,binary_sha256:binaryHash,fixed_steps:fixed.stats,trace},null,2));
    console.log(`Passed native immediate occupied restore and ordinary timed exit: ${out}`);
  } else if (radioCheck) {
    const result = await checkRadio({call,step:steps,shot:capture,mark:record,profile});
    s = result.state;
    const station = result.receipt.remembered_station;
    const file = slot => join(profile, `kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
    async function radioPlaying(label) {
      const until=Date.now()+30000;
      do {
        s=await steps({handbrake:true});
        const radio=s.audio_preferences.radio;
        assert.equal(radio.native_gate,null,JSON.stringify(radio));
        assert.equal(radio.failed_station,null,JSON.stringify(radio));
        if(radio.consumed_frames>4410&&radio.playing_events>0&&!radio.loading_static)return;
        await sleep(16);
      } while(Date.now()<until);
      assert.fail(`${label}: saved station did not reach actual output`);
    }
    s = await saved('hand:1');
    const raw = readFileSync(file('hand:1'), 'utf8');
    assert.equal(JSON.parse(raw).car.radio, station, 'actual station write missing from occupied save');
    const context = s.audio_preferences.radio.context;
    const generation = s.graphics.generation;
    s=await menuReload('radio-menu-load');
    assert.equal(readFileSync(file('auto'),'utf8'),raw,'menu load changed the exact source document');
    assert.equal(s.graphics.generation,generation,'page-equivalent audio reload recreated the GPU');
    assert.notEqual(s.audio_preferences.radio.context,context,'menu load retained the old radio context');
    assert(s.game.driving&&!s.game.boarding.play,'menu restore must source quick-seat before any simulation step');
    assert.equal(s.progress.clock,JSON.parse(raw).clock,'menu restore advanced the saved clock');
    assert(s.ambience.attached,'loaded Sound lost its immutable ambience bank');
    // The scripted host has not submitted a producer frame yet. Observe quick
    // seating/clock first, then let the actual audio frame bind its saved owner.
    await radioPlaying('menu reload');
    assert.equal(s.audio_preferences.radio_car_station,station);
    assert.equal(s.audio_preferences.radio_station_index,station);
    record('radio-menu-reloaded',s);
    await capture('radio-menu-reloaded','third');
    await stop();
    s=await start(['--resume','hand:1']);
    assert(s.game.driving&&!s.game.boarding.play,'fresh restore must source quick-seat before any simulation step');
    assert.equal(s.progress.clock,JSON.parse(raw).clock,'fresh restore advanced the saved clock');
    await radioPlaying('fresh process resume');
    assert.equal(s.audio_preferences.radio_car_station,station);
    assert.equal(s.audio_preferences.radio_station_index,station);
    await capture('radio-process-resumed','eye');record('radio-process-resumed-real-pcm',s);
    await stop();
    writeFileSync(join(out,'result.json'),JSON.stringify({correctness_only:true,performance_qualified:false,
      scope:'native real source radio PCM, R/F10, hold/mute, exit/reentry, exact save, menu audio-context recreation and fresh occupied resume',
      binary,binary_sha256:binaryHash,radio:result.receipt,station,trace},null,2));
    console.log(`Passed native real radio controls and saved-station reload: ${out}`);
  } else {
  s=await parkingTurn(s);
  const routeStart = [s.game.car.x, s.game.car.y];
  let segment = 0, peakSpeed = 0;
  for (let frame = 0; frame < 24000 && segment < route.length; frame++) {
    const control = pursuit(s, segment, routeStart);
    if (control.reached) { record(`waypoint-${segment}`, s); segment++; continue; }
    s = await steps(control.input);
    assert(s.game.driving && !s.game.boarding.play, 'route lost occupied vehicle');
    peakSpeed = Math.max(peakSpeed, speed(s));
    if (frame % 600 === 0) { record(`drive-step-${frame}`, s); console.log(`route ${frame / 60}s: segment ${segment}, ${s.game.car.x.toFixed(1)},${s.game.car.y.toFixed(1)}`); }
    if (s.game.car.y > -48 && s.game.car.x > 55 && !existsSync(join(out, 'drive-eye.png'))) {
      if(wireCheck)await capture('wire-third','third');
      await capture('drive-eye', 'eye'); await capture('drive-top', 'overhead');
      if(wireCheck) {
        // The current driving Eye policy still uses the chase camera. Check
        // the new standing geometry from a genuine pedestrian eye as well.
        s=await call({op:'interact'});
        assert(s.game.boarding.play?.kind==='out','ordinary wire-view exit did not start');
        for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
        assert(!s.game.driving&&!s.game.boarding.play);
        await capture('wire-pedestrian-eye','eye');
        s=await call({op:'status'});
        assert(s.camera.eye[1]-s.ground>=1.45&&s.camera.eye[1]-s.ground<=1.95,'wire view is not actual pedestrian eye height');
        s=await call({op:'interact'});
        assert(s.game.boarding.play?.kind==='in','ordinary wire-view remount did not start');
        for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
        assert(s.game.driving&&!s.game.boarding.play,'wire-view remount did not complete');
      }
      await call({op: 'view', view: 'third'}); s = await steps({}, 30);
    }
  }
  assert.equal(segment, route.length, 'bounded Physical route did not finish');
  assert(peakSpeed > 2 && s.game.distance_driven > 450, 'Physical acceleration/traversal did not occur');
  assert(tiles.has('2_1') && tiles.has('2_2'), 'actual actor did not cross tile2_1 -> tile2_2');
  if(!fast){
    assert(s.audio.foreground_submission?.startsWith('Queued'), 'actual car audio input was not admitted');
    assert.equal(s.audio.stats.foreground.invalid, 0);
    assert.equal(s.audio.stats.foreground.unsupported, 0);
  }
  s = await steps({handbrake: true}, 240);
  assert(speed(s) < .3, 'car did not stop for ordinary exit');
  s = await call({op: 'interact'});
  for (let i = 0; i < 360; i++) { s = await steps(); if (!s.game.driving && !s.game.boarding.play) break; }
  assert(!s.game.driving && !s.game.boarding.play, 'ordinary timed exit did not finish');
  s = await steps({}, 60); record('returned-and-exited', s);
  await capture('return-third', 'third');

  const engineBefore = s.audio_preferences.volumes[0];
  assert(engineBefore >= .05, 'fresh default engine setting cannot decrease by five percent');
  s = await call({op: 'audio_settings', action: 'toggle'}); // Same action as F10, not an independent settings path.
  assert(s.audio_settings.open && s.game.paused && !s.audio_context.running);
  const paused = {pose: actor(s), car: s.game.car, elapsed: s.game.elapsed, clock: s.progress.clock};
  s = await steps({throttle: 1}, 30);
  assert.deepEqual({pose: actor(s), car: s.game.car, elapsed: s.game.elapsed, clock: s.progress.clock}, paused, 'settings pause advanced gameplay');
  await call({op: 'audio_settings', action: 'down'});
  s = await call({op: 'audio_settings', action: 'left'});
  let engineAfter = Math.max(0, engineBefore - .05);
  assert(Math.abs(s.audio_preferences.volumes[0] - engineAfter) < 1e-12);
  assert.equal(s.audio_preferences.last.persistence, 'Stored');
  if(audioRangeCheck) {
    for(let i=0;i<32;i++)s=await call({op:'audio_settings',action:'right'});
    assert.equal(s.audio_preferences.volumes[0],2,'source 200% upper bound unavailable');
    s=await call({op:'audio_settings',action:'left'});
    assert.equal(s.audio_preferences.volumes[0],1.95,'source five-percent step unavailable');
    for(let i=0;i<9;i++)s=await call({op:'audio_settings',action:'left'});
    engineAfter=1.5;
    assert.equal(s.audio_preferences.volumes[0],engineAfter);
    assert.equal(JSON.parse(readFileSync(join(profile,'kv-6d6978.json'),'utf8')).engine,engineAfter);
    assert.deepEqual({pose:actor(s),car:s.game.car,elapsed:s.game.elapsed,clock:s.progress.clock},paused);
  }
  await capture('audio-settings'); record('f10-settings-edited', s);
  s = await call({op: 'audio_settings', action: 'close'});
  assert(!s.audio_settings.open && !s.game.paused && (fast || s.audio_context.running), 'closing settings failed to restore prior pause/clock');
  s = await steps();
  const foot = [...actor(s)];
  s = await saved('hand:1'); record('manual-hand1', s);
  if(menuLang)await menuPreview();
  const progress = s.progress;
  const savePath = join(profile, `kv-${Buffer.from('save:hand:1').toString('hex')}.json`);
  const savedData = JSON.parse(readFileSync(savePath, 'utf8'));
  assert.equal(savedData.v, 2); assert.equal(savedData.car, null);
  await stop();

  s = await start(['--resume', 'hand:1']);
  assert(!s.game.driving && !s.game.paused);
  assert(Math.hypot(s.game.walker.x - foot[0], s.game.walker.y - foot[1]) < .001, 'resume changed saved geographic position');
  // Source on-foot resume intentionally ignores saved heading.
  assert.equal(s.game.walker.h, Math.PI / 2);
  for (const field of ['clock', 'money', 'health', 'season']) assert.equal(s.progress[field], progress[field], `resume ${field}`);
  assert(Math.abs(s.audio_preferences.volumes[0] - engineAfter) < 1e-12, 'live Engine edit did not survive process reload');
  if(audioRangeCheck) {
    s=await call({op:'audio_settings',action:'toggle'});
    await call({op:'audio_settings',action:'down'});
    s=await call({op:'audio_settings',action:'right'});
    assert.equal(s.audio_preferences.volumes[0],1.55,'loaded gain above 100% collapsed on Right');
    assert.equal(s.audio_preferences.last.persistence,'Stored');
    await capture('reloaded-audio-range');
    s=await call({op:'audio_settings',action:'close'});
  }
  await capture('resumed-third', 'third'); record('resumed-foot-and-settings', s);
  await stop();
  writeFileSync(join(out, 'result.json'), JSON.stringify({correctness_only: true, performance_qualified: false,
    fast_correctness:fast,audio_output_checked:!fast,fixed_steps:fixed.stats,audio_range_check:audioRangeCheck,
    scope: 'default cold TPV walk, timed hatch entry/exit, streamed Physical route, shared F10 action, persisted Engine edit and save/resume; no audible or OS-key injection claim',
    binary, binary_sha256: binaryHash, route, source_seed_sha256:seedHash, device_loss:deviceLoss, wire_check:wireCheck, cockpit_check:cockpitCheck, menu_lang:menuLang, hdr_samples:expectedSamples,
    tiles: [...tiles], peak_speed: peakSpeed,
    engine_before: engineBefore, engine_after: engineAfter, trace}, null, 2));
  console.log(`Passed native playable Prague route, streamed Physical drive, settings and reload: ${out}`);
  }
} finally {
  if (active) {
    const a = active;
    if (!a.exited) {
      if (a.confirmed) try { await send({op: 'shutdown'}, a.port); } catch {}
      await Promise.race([a.done, sleep(3000)]);
      if (!a.exited) { a.child.kill(); await Promise.race([a.done, sleep(3000)]); }
    }
  }
  for (const a of children) { clearTimeout(a.timer); writeFileSync(join(out, `native-${a.number}.log`), a.log); }
  writeFileSync(join(out, 'last.json'), JSON.stringify({trace, last}, null, 2));
  slot.out();
}

// Opens every menu page of the native game with the mouse, the keyboard and the
// controller, takes a picture of each and changes the graphics level.
//   node scripts/rust-menu-tour.mjs --out DIR [--bin PATH] [--size 1600x1000] [--czech] [--quick | --levels] [--life]
// --quick takes the pictures only, --levels leaves them out. --life adds people and traffic.
// --mode-cycle --life checks Classic, Enhanced, all levels, then Classic in a fresh --out directory.
import 'data:text/javascript,process.env.SOP_MAX_GAMES="1"';
import assert from 'node:assert/strict';
import {execFileSync, spawn} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';
import {parseArgs} from 'node:util';
import {command} from './rust-control.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {defaultBank, pictureLog, sceneLaunch, verifyScene, waitForMachine} from './rust-scene.mjs';
import {pointer, rowIndex} from './rust-ui-pointer-check.mjs';

const {checkIn} = await import('./game-lock.mjs');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const main = dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {cwd: root, encoding: 'utf8'}).trim());
const {values: o} = parseArgs({options: {
  'preset-check': {type: 'boolean'},
  'shop-levels': {type: 'boolean'},
  'mode-cycle': {type: 'boolean'}, 'mode-phase': {type: 'string'},
  out: {type: 'string'}, bin: {type: 'string'}, size: {type: 'string', default: '1600x1000'}, map: {type: 'string'},
  czech: {type: 'boolean', default: false}, quick: {type: 'boolean', default: false}, life: {type: 'boolean', default: false}, levels: {type: 'boolean', default: false},
}});
if (!o.out) throw Error('needs --out DIR');
// Three real process starts. Keep the profile under the evidence directory
// and exercise only the pointer controls to change the renderer preference.
if (o['mode-cycle']) {
  const args = process.argv.slice(1).filter(a => a !== '--mode-cycle');
  for (const phase of ['initial', 'enhanced', 'restored']) {
    execFileSync(process.execPath, [...args, '--mode-phase', phase], {stdio:'inherit'});
  }
  process.exit(0);
}
const phase = o['mode-phase'];
if (phase) assert(['initial','enhanced','restored'].includes(phase));
const out = resolve(o.out, phase || '.'), save = phase ? resolve(o.out, 'mode-profile') : join(out, `.save-${process.pid}`);
if (phase === 'initial') assert(!existsSync(save), 'Use a fresh output directory for --mode-cycle');
mkdirSync(out, {recursive:true});
mkdirSync(save, {recursive: true});
const bank = resolve(o.map ?? defaultBank(main));
const set = {name: '', game: resolve(o.bin ?? join(root, '.night/sop-native.exe')), bank, assets: join(root, 'public'), data: join(bank, 'praha_now')};
const options = {season: '175', weather: 'clear', life: o.life};
verifyScene(set, main, options);
const slot = await checkIn('game', 'rust-menu-tour.mjs');
await waitForMachine();
const [width, height] = o.size.split('x');
const shop = Boolean(phase || o['shop-levels']);
const place = shop ? {at: [50.076325, 14.450636, 342]} : {at: [50.0715, 14.4045, 243]};
// Only seed a new profile. Relaunches must read the player's stored level.
const quality = phase && phase !== 'initial' ? 'auto' : 'ultra';
const {port, args} = await sceneLaunch({save, place, hour: shop ? 22 : 13, quality, set, options, width, height});
await slot.take();
const child = spawn(set.game, args, {windowsHide: true, env: {...process.env, NO_COLOR: '1', RUST_LOG: pictureLog(),
  ...(shop && !phase ? {SOP_LOCAL_LIGHT:'on', SOP_PROBE_GI:'1', SOP_EMISSIVE_VOXELS:'1', SOP_WINDOW_SPILL:'1', SOP_WINDOW_SHADOWS:'1'} : {})}});
let log = '', s;
for (const io of [child.stdout, child.stderr]) io.on('data', d => { log += d; });
const until = Date.now() + 420_000, took = [];
const call = async v => {
  for (;;) {
    if (child.exitCode !== null) throw Error(`the game ended with ${child.exitCode}`);
    if (Date.now() > until) throw Error('timed out');
    try { return await command(v, port); } catch (e) {
      if (!(v.op === 'status' && /timeout/.test(e.message)) && !/saved game is restoring/.test(e.message)) throw e;
      await delay(150);
    }
  }
};
const wait = async (what, test, limit = 60_000) => {
  for (const begun = Date.now(); ; await delay(40)) {
    s = await call({op: 'status'});
    if (s.game && test(s)) return Date.now() - begun;
    if (Date.now() - begun > limit) throw Error(`${what}: ${JSON.stringify([s.settings.graphics.manual_preset, s.settings.graphics.stored, s.pointer_ui?.panel])}`);
  }
};
// Just after a level change the street edges are still being joined, and a
// picture is refused. That must be over quickly.
const shot = async name => {
  await delay(150);
  for (const begun = Date.now(); ;) try {
    await call({op: 'capture', path: join(out, `${name}.png`)});
    if (Date.now() - begun > 1000) console.log(`  ${name}: picture after ${Date.now() - begun} ms`);
    return;
  } catch (e) {
    if (!/preparation pending/.test(e.message) || Date.now() - begun > 5000) throw e;
    await delay(50);
  }
};
const button = {up: 12, down: 13, left: 14, right: 15, lb: 4, rb: 5, a: 0, b: 1};
const pad = async name => {
  for (const buttons of [name in button ? 1 << button[name] : 0, 0]) s = await call({op: 'pad_step', connected: true, focused: true, buttons, count: 1});
  s = await call({op: 'status'});
};
const step = async (name, run) => {
  try { await run(); took.push(`ok ${name}`); } catch (e) {
    took.push(`FAILED ${name}: ${e.message.slice(0, 1500)}`); process.exitCode = 1;
    // A held picture can't be captured, so the state is kept as well.
    try { writeFileSync(join(out, `failed-${took.length}-status.json`), JSON.stringify(await call({op: 'status'}))); await shot(`failed-${took.length}`); } catch {}
    // Start the next step from play.
    for (let i = 0; i < 6 && (s = await call({op: 'status'})).pointer_ui.panel !== 'none'; i++) try { await ui.close(s.pointer_ui.panel); } catch {}
  }
  console.log(took.at(-1));
};
const ui = pointer(call);
const tabs = ['Game', 'Display', 'Controls', 'Sound', 'More'];
const open = async () => { await call({op: 'pause_menu', action: 'toggle'}); await ui.ready('pause'); };
// A controller hides the mouse targets, so only the page's name is checked.
const on = panel => wait(panel, s => s.pointer_ui.panel === panel, 5000);
const level = () => s.settings.graphics.stored.choice;
try {
  while (!confirmsPort(log, port)) { if (child.exitCode !== null) throw Error('the game ended'); await delay(60); }
  await wait('the street', s => s.ready && s.graphics.ready && s.ground_ready && s.physics?.ready && s.physics.r2_ready && !s.streaming?.required_missing && s.streaming?.fine_ready >= 9, 240_000);
  for (let left = 240; left > 0;) { left -= (await call({op: 'step', dt: 1 / 60, input: {}, count: Math.min(left, 60)})).batch?.completed ?? 0; await delay(20); }
  if (o.czech) { await open(); await ui.item('pause', 6); await ui.close('pause'); }
  if (o['preset-check']) await step('quality preset and resolution', async () => {
    await open(); await ui.settings('Overview');
    const graphics = () => s.settings.graphics.view;
    await shot('graphics-overview');
    assert.equal(level(), 'ultra');
    assert.equal(graphics().has_preset, false);
    for (let i=1;i<=3;i++) {
      await ui.row('Sharpness','increase');
      await wait('render scale '+i, () => graphics().sharpness === i, 8000);
    }
    const size = [width,height].map(n => Math.floor(Number(n) * .75));
    assert.deepEqual(graphics().render_size, size);
    assert.equal(level(), 'ultra');
    await ui.row('Graphics'); await ui.row('Effects');
    const before = graphics().glow;
    await ui.row('Glow');
    await wait('manual glow', () => level() === 'custom' && graphics().glow !== before);
    const saved = s.settings.graphics.stored.custom;
    await ui.back('settings'); await ui.ready('settings', (_, s) => s.settings.page === 'Graphics');
    await ui.back('settings'); await ui.ready('settings', (_, s) => s.settings.page === 'Overview');
    await ui.row('SavePreset'); await wait('preset saved', () => graphics().has_preset);
    await shot('graphics-saved');
    await ui.row('Levels'); await ui.row('Level:high'); await ui.row('Apply');
    await wait('high', () => level() === 'high' && !s.settings.graphics.manual_preset.pending);
    assert.deepEqual(graphics().render_size, size);
    await ui.back('settings'); await ui.ready('settings', (_, s) => s.settings.page === 'Overview');
    await ui.row('LoadPreset');
    await wait('loaded preset', () => level() === 'custom' && !s.settings.graphics.manual_preset.pending);
    assert.deepEqual(JSON.parse(s.settings.graphics.stored.custom), JSON.parse(saved));
    assert.deepEqual(graphics().render_size, size);
    await shot('graphics-loaded');
    await ui.close('settings');
  });
  if (phase) await step('graphics mode ' + phase, async () => {
    const enhanced = phase === 'enhanced';
    const initial = enhanced ? 'enhanced' : 'classic';
    const target = enhanced ? 'Classic' : 'Enhanced';
    const key = join(save, 'kv-' + Buffer.from('graphicsMode').toString('hex') + '.json');
    s = await call({op:'status'});
    assert.equal(s.graphics_mode, initial);
    assert.equal(s.indirect_light.requested, enhanced);
    assert.equal(s.indirect_light.local_reflections, enhanced);
    assert.equal(s.indirect_light.window_resources.atlas, enhanced);
    const quality = level();
    assert.equal(quality, phase === 'restored' ? 'high' : 'ultra');
    await open();
    await ui.settings('Overview', 'GraphicsMode');
    await shot('mode');
    if (phase !== 'restored') {
      await ui.row(target);
      await shot('selected');
      await ui.back('settings');
      await ui.row('GraphicsMode');
      assert.equal(existsSync(key) ? readFileSync(key,'utf8') : 'classic', initial);
      await ui.row(target);
      await ui.row('Apply');
      await shot('applied');
      assert.equal(readFileSync(key,'utf8'), target.toLowerCase());
      s = await call({op:'status'});
      assert.equal(s.graphics_mode, initial);
      assert.equal(level(), quality);
    }
    await ui.close('settings');
    await wait('play after mode selection', s => !s.game.paused && s.pointer_ui.panel === 'none');
  });
  const classic = phase === 'initial' || phase === 'restored';
  if (shop) await step(classic ? 'classic shop' : 'night shop quality ladder', async () => {
    const advance = async count => {
      while (count > 0) {
        const reply = await call({op:'step', dt:1/60, input:{}, count:Math.min(count,30)});
        count -= reply.batch?.completed ?? 0;
        await delay(50);
      }
    };
    const levels = classic ? [level()] : ['ultra','high','medium','low','lowest','high'];
    for (const [i,tier] of levels.entries()) {
      console.log('Checking', tier);
      if (i) {
        await open(); await ui.settings('Overview', 'Levels'); await ui.row('Level:'+tier); await ui.row('Apply');
        await wait(tier, () => level() === tier && !s.settings.graphics.manual_preset.pending);
        if (s.pointer_ui.panel !== 'none') await ui.close(s.pointer_ui.panel);
        await wait('play', s => !s.game.paused && s.pointer_ui.panel === 'none');
      }
      for (const view of ['eye','overhead']) {
        await call({op:'view', view});
        await advance(30);
        if (view === 'eye') {
          const turn = (90-place.at[2])*Math.PI/180 - (await call({op:'status'})).game.walker.h;
          await call({op:'orbit',yaw:Math.atan2(Math.sin(turn),Math.cos(turn)),pitch:-.46});
        }
        await advance(120);
        const name = i+'-'+tier+'-'+view;
        const deadline = Date.now()+90000;
        for (;;) {
          s = await call({op:'status'});
          const c = s.close_facades;
          if (!s.streaming.required_missing && (view === 'overhead' || !c ||
              (!c.pending_jobs && c.visible_walls >= Math.min(c.high_walls,c.considered_interest)))) break;
          assert(Date.now()<deadline, name+' did not finish loading');
          await advance(12);
          await delay(100);
        }
        await advance(12);
        await shot(name);
        s = await call({op:'status'});
        const light=s.indirect_light;
        console.log(name, JSON.stringify(light), 'walls', s.close_facades?.visible_walls);
        writeFileSync(join(out,name+'-status.json'),JSON.stringify(s));
        assert.equal(s.streaming.required_missing,0);
        assert.equal(s.game.view,view);
        assert.equal(light.requested,!classic);
        const full = !classic && ['ultra','high'].includes(tier);
        assert.equal(light.active,!classic && view==='eye' && (full || tier==='medium'));
        assert.equal(light.window_resources.atlas,full);
        if (view==='eye' || !full) assert.equal(light.window_resources.shadows,full);
        assert(!log.includes('uncaptured GPU error'));
      }
    }
  });
  if (!shop && !o.levels && !o['preset-check']) await step('pictures of every page', async () => {
    await open(); await shot('game');
    await ui.item('pause', 3); await ui.ready('weather'); await shot('weather'); await ui.back('weather');
    await ui.ready('pause'); await ui.item('pause', 2); await ui.ready('saves'); await shot('saves'); await ui.back('saves');
    await ui.ready('pause'); await ui.item('pause', 7); await shot('new-game-asks');
    await ui.settings(); await shot('display');
    for (const doors of [[], ['Levels'], ['Graphics'], ['Graphics', 'ShadowControls'], ['Graphics', 'ImageQuality'], ['Graphics', 'PopulationControls'], ['Graphics', 'Effects']]) {
      await ui.tab(s.pointer_ui.panel === 'pause' ? 'pause' : 'settings', 'Game'); await ui.settings('Overview', ...doors); await shot(`display-${doors.at(-1) ?? 'overview'}`);
    }
    await ui.tab('settings', 'Display'); await ui.row('FirstPerson'); await ui.ready('camera'); await shot('camera');
    await ui.tab('camera', 'Controls'); await ui.ready('help'); await shot('controls');
    await ui.tab('help', 'Sound'); await ui.ready('audio'); await shot('sound');
    await ui.tab('audio', 'More'); await ui.ready('help'); await shot('more');
    for (const [i, page] of ['credits', 'services', 'privacy', 'updates'].entries()) {
      await ui.item('help', i); await ui.ready('help', (_, s) => s.controls_help[page]); await shot(`more-${page}`);
      if (page === 'credits') { await ui.item('help', 0); await ui.ready('help', (_, s) => s.controls_help.authors); await shot('more-authors'); await ui.shortcut('help', 'Escape'); }
      await ui.back('help'); await ui.ready('help', (_, s) => s.controls_help.more);
      s = await call({op: 'status'}); assert.equal(s.controls_help.selected, i, 'back on the row it came from');
    }
    await ui.close('help'); await wait('play', s => s.pointer_ui.panel === 'none' && !s.game.paused);
  });
  if (!shop && !o.quick && !o['preset-check']) {
    await step('Ultra to Low with one Apply', async () => {
      await open(); await ui.settings('Overview', 'Levels'); assert.equal(level(), 'ultra');
      await ui.row('Level:low'); await shot('level-picked'); s = await call({op: 'status'}); assert.equal(level(), 'ultra', 'picked only');
      await ui.row('Apply'); s = await call({op: 'status'}); console.log(`  applying ${JSON.stringify(s.settings.graphics.manual_preset ?? null)}`);
      const ms = await wait('low', s => level() === 'low' && !s.settings.graphics.manual_preset.pending); console.log(`  took ${ms} ms`);
      await shot('level-low');
    });
    await step('cancel a change', async () => {
      if (s.pointer_ui.panel !== 'settings') { await open(); await ui.settings('Overview', 'Levels'); }
      await ui.row('Level:high'); await ui.row('Apply'); await ui.row('Apply');
      await wait('still low', s => level() === 'low' && !s.settings.graphics.manual_preset.pending); await shot('level-cancelled');
    });
    await step('closing the menu keeps the change going', async () => {
      if (s.pointer_ui.panel !== 'settings') { await open(); await ui.settings('Overview', 'Levels'); }
      await ui.row('Level:medium'); await ui.row('Apply'); await ui.close('settings');
      const ms = await wait('medium', s => level() === 'medium' && s.pointer_ui.panel === 'none' && !s.game.paused); console.log(`  took ${ms} ms`);
      await shot('play-medium');
    });
    await step('the same by keyboard', async () => {
      const act = async action => { await call({op: 'settings', action}); s = await call({op: 'status'}); };
      await open(); await act('open'); for (const row of ['Overview','Levels']) {
        for (let n = 0; n < 9 && s.settings.selected !== row; n++) await act('down');
        assert.equal(s.settings.selected, row); await act('activate');
      }
      for (let n = 0; n < 9 && s.settings.selected?.Level?.toLowerCase() !== 'high'; n++) await act('up');
      await act('activate'); await act('activate');
      await wait('high', s => level() === 'high' && !s.settings.graphics.manual_preset.pending);
      await act('back'); assert.equal(s.settings.page, 'Overview'); await act('back'); assert.equal(s.settings.page, 'Main'); await act('back'); await ui.close('pause');
    });
    await step('controller: tabs, rows and a level', async () => {
      await open(); await pad('none'); await shot('pad-game');
      for (const panel of ['settings', 'help', 'audio', 'help', 'pause']) { await pad('rb'); await on(panel); }
      await pad('lb'); await on('help'); await pad('rb'); await on('pause'); await pad('rb'); await on('settings');
      for (const row of ['Overview','Levels']) {
        for (let n = 0; n < 9 && s.settings.selected !== row; n++) await pad('up');
        assert.equal(s.settings.selected, row); await pad('a');
      } assert.equal(s.settings.page, 'Quality'); await shot('pad-levels');
      for (let n = 0; n < 9 && s.settings.selected?.Level?.toLowerCase() !== 'medium'; n++) await pad('down');
      await pad('a'); assert.equal(s.settings.selected, 'Apply'); await pad('a');
      await wait('medium', s => level() === 'medium' && !s.settings.graphics.manual_preset.pending);
      await pad('b'); assert.equal(s.settings.page, 'Overview'); await pad('b'); assert.equal(s.settings.page, 'Main'); await pad('b'); await pad('b'); await wait('play', s => !s.game.paused);
      await call({op: 'pad_step', connected: false, focused: true, count: 1});
    });
    await step('drag the sliders', async () => {
      const drag = async (panel, item) => {
        const row = (await ui.ready(panel)).pointer_ui.rows.find(r => r.item === item), [l, t, r, b] = row.track, y = (t + b) / 2;
        await ui.raw({kind: 'move', x: l + (r - l) * .3, y}); await ui.raw({kind: 'press'});
        await ui.raw({kind: 'move', x: l + (r - l) * .5, y}); await ui.raw({kind: 'move', x: l + (r - l) * .7, y});
        s = await ui.raw({kind: 'release'});
      };
      await open(); await ui.tab('pause', 'Sound'); await drag('audio', 1);
      assert(Math.abs(s.audio_preferences.volumes[0] - 1.4) < .06, `engine at ${s.audio_preferences.volumes[0]}`); await shot('sound-dragged');
      await ui.tab('audio', 'Display'); await ui.row('FirstPerson'); await drag('camera', 0);
      assert(Math.abs(s.first_person_settings.fov - 69.5) < 2, `field of view ${s.first_person_settings.fov}`); await ui.close('camera');
    });
    await step('street rows wait for Enter', async () => {
      await open(); await ui.settings('Overview', 'Graphics', 'PopulationControls'); await shot('street');
      s = await call({op: 'status'}); console.log('  ' + JSON.stringify(s.settings.rows), rowIndex(s, 'CrowdDensity')); await ui.close('settings');
    });
  }
  await call({op: 'shutdown'});
} catch (e) {
  console.error(e.message, log.slice(-1500)); process.exitCode = 1; child.kill();
} finally {
  writeFileSync(join(out, 'menu-tour.log'), log); writeFileSync(join(out, 'menu-tour.txt'), took.join('\n'));
  if (child.exitCode === null) await Promise.race([new Promise(r => child.once('exit', r)), delay(5000)]);
  if (child.exitCode === null) child.kill();
  if (!phase) try { rmSync(save, {recursive: true, force: true, maxRetries: 5, retryDelay: 200}); } catch {}
}
process.exit(process.exitCode ?? 0);

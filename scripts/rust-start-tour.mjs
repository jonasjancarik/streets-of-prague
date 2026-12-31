// Opens every page of the native start screen with the mouse and the keyboard,
// takes a picture of each, and ends with Quit.
//   node scripts/rust-start-tour.mjs --out DIR [--bin PATH] [--size 1600x1000] [--czech] [--no-save]
import 'data:text/javascript,process.env.SOP_MAX_GAMES="1"';
import assert from 'node:assert/strict';
import {execFileSync, spawn} from 'node:child_process';
import {mkdirSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';
import {parseArgs} from 'node:util';
import {command} from './rust-control.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {defaultBank, pictureLog, sceneLaunch, verifyScene, waitForMachine} from './rust-scene.mjs';
import {heldStartPictureReady} from './rust-start-screen-check.mjs';
import {pointer} from './rust-ui-pointer-check.mjs';

const {checkIn} = await import('./game-lock.mjs');
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const main = dirname(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {cwd: root, encoding: 'utf8'}).trim());
const {values: o} = parseArgs({options: {
  out: {type: 'string'}, bin: {type: 'string'}, size: {type: 'string', default: '1600x1000'}, map: {type: 'string'},
  czech: {type: 'boolean', default: false}, 'no-save': {type: 'boolean', default: false},
}});
if (!o.out) throw Error('needs --out DIR');
const out = resolve(o.out), save = join(out, `.save-${process.pid}`);
mkdirSync(save, {recursive: true});
const bank = resolve(o.map ?? defaultBank(main));
const set = {name: '', game: resolve(o.bin ?? join(root, '.night/sop-native.exe')), bank, assets: join(root, 'public'), data: join(bank, 'praha_now')};
const options = {season: '175', weather: 'clear', life: true, trams: true};
verifyScene(set, main, options);
const slot = await checkIn('game', 'rust-start-tour.mjs');
await waitForMachine();
const [width, height] = o.size.split('x');
const {port, args} = await sceneLaunch({save, place: {at: [50.0715, 14.4045, 243]}, hour: 13, quality: 'high', set, options, width, height});
args.splice(args.indexOf('--resume'), 4, '--start-screen', 'on');
const key = name => join(save, `kv-${Buffer.from(name).toString('hex')}.json`);
writeFileSync(key('beta-note'), 'seen');
if (o.czech) writeFileSync(key('lang'), 'cs');
if (o['no-save']) rmSync(key('save:auto'));
await slot.take();
const child = spawn(set.game, args, {windowsHide: true, env: {...process.env, NO_COLOR: '1', RUST_LOG: pictureLog()}});
let log = '', s;
for (const io of [child.stdout, child.stderr]) io.on('data', d => { log += d; });
const until = Date.now() + 300_000;
const call = async v => {
  for (;;) {
    if (child.exitCode !== null) throw Error(`the game ended with ${child.exitCode}`);
    if (Date.now() > until) throw Error('timed out');
    try { return await command(v, port); } catch (e) {
      if (!(v.op === 'status' && /timeout/.test(e.message))) throw e;
      await delay(150);
    }
  }
};
const ui = pointer(call);
const act = async action => { s = await call({op: 'start_screen', action}); assert(!s.error, s.error); return s; };
const screen = () => s.start_screen.screen;
const at = (page, item) => { assert.equal(screen().page, page); assert.equal(s.start_screen.selected, item); };
const index = item => { const i = screen().items.findIndex(v => v.item === item); assert(i >= 0, `no ${item}`); return i; };
const click = async item => { s = await ui.item('start', index(item)); };
const key_to = async item => { for (let n = 0; n < 10 && s.start_screen.selected !== item; n++) await act('down'); assert.equal(s.start_screen.selected, item); };
const shot = async name => { await delay(700); await call({op: 'capture', path: join(out, `${name}.png`)}); };
const took = [];
const step = async (name, run) => {
  try { await run(); took.push(`ok ${name}`); } catch (e) {
    took.push(`FAILED ${name}: ${e.message.slice(0, 1500)}`); process.exitCode = 1;
    try { writeFileSync(join(out, `failed-${took.length}-status.json`), JSON.stringify(await call({op: 'status'}))); await shot(`failed-${took.length}`); } catch {}
    try { for (let n = 0; n < 3 && s.start_screen.screen.page !== 'home'; n++) await act('back'); } catch {}
  }
  console.log(took.at(-1));
};
try {
  while (!confirmsPort(log, port)) { if (child.exitCode !== null) throw Error('the game ended'); await delay(60); }
  for (;; await delay(60)) {
    s = await call({op: 'status'});
    if (s.start_screen && heldStartPictureReady(s) && s.start_screen.poster?.quads > 0 && s.pointer_ui?.layout) break;
  }
  await delay(1200);
  await step('home', async () => {
    at('home', o['no-save'] ? 'fresh' : 'go');
    await shot('home');
    await key_to('tram');
    await shot('home-missions-focus');
  });
  await step('free roam with the mouse', async () => {
    await click('fresh');
    at('free_roam', 'go');
    await shot('free-roam');
    // The cards stand at the right. Their pointer targets are the published row, in thirds.
    for (const [n, view] of ['overhead', 'third', 'first'].entries()) {
      s = await ui.click('start', p => {
        const all = p.rows.find(r => /^.?(From above|Shora)/.test(r.text))?.rect, w = (all?.[2] - all?.[0]) / 3;
        return all && [all[0] + n * w, all[1], all[0] + (n + 1) * w, all[3]];
      });
      assert.equal(s.start_screen.view, view);
      await shot(`camera-${view}`);
    }
  });
  await step('free roam with the keyboard', async () => {
    await key_to('go');
    await act('left');
    assert.equal(s.start_screen.view, 'third');
    await key_to('weather');
    await shot('free-roam-weather');
    await click('time');
    await shot('free-roam-time-open');
    await act('back');
    at('free_roam', 'time');
    await click('back');
    at('home', 'fresh');
  });
  await step('missions with the mouse', async () => {
    await click('tram');
    at('missions', 'direction');
    await shot('missions');
    await click('departure');
    await shot('missions-departure-open');
    await act('back');
    await act('back');
    at('home', 'tram');
  });
  await step('quit', async () => {
    await key_to('quit');
    await act('activate').catch(() => {});
    for (let n = 0; n < 200 && child.exitCode === null; n++) await delay(50);
    assert.equal(child.exitCode, 0, 'Quit did not end the game');
  });
} finally {
  if (child.exitCode === null) child.kill();
  writeFileSync(join(out, 'game.log'), log);
  rmSync(save, {recursive: true, force: true});
  console.log(took.join('\n'));
}

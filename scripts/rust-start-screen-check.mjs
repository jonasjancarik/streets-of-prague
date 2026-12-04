// Source start screen (src/startscreen.ts) on the native host, opted in with
// --start-screen on and driven through the same start_screen actions as the
// ordinary keyboard/controller routing. Two fresh processes on the route's
// real profile: Continue the Source `auto` slot the previous run's exit save
// wrote, then a new game with Source Time/Weather/View choices. Character
// (src/characters.ts): the picker's Esc/pick/take, the stored exact AVATARS
// name, the actual body prepared and installed on the player before play,
// kept for the next launch, then Random (key removed). Picker pictures: the
// fourteen authored heads and the focused one's large portrait on the native
// HUD within the exact 6,362,496 B GPU invoice, latest preview wins, released
// with the screen, never allocated when the picker stays closed.
import assert from 'node:assert/strict';
import {existsSync, readFileSync} from 'node:fs';
import {join} from 'node:path';

const autoPath = profile => join(profile, `kv-${Buffer.from('save:auto').toString('hex')}.json`);
const viewPath = profile => join(profile, `kv-${Buffer.from('playerView').toString('hex')}.json`);
const characterPath = profile => join(profile, `kv-${Buffer.from('character').toString('hex')}.json`);
const stored = path => existsSync(path) ? readFileSync(path, 'utf8') : null;
// Source characters.ts LOOKS / cs.ts for the two bodies used here.
const LOOKS = {
  'male-adult-04': {en: 'Black jacket over a hoodie', cs: 'Černá bunda přes mikinu'},
  'female-adult-08': {en: 'Olive T-shirt and jeans', cs: 'Olivové tričko a džíny'},
};
const PICKER = {en: {title: 'Who do you want to be?', random: 'Random'}, cs: {title: 'Za koho chcete hrát?', random: 'Náhodná'}};
const LABELS = {
  en: {go: 'Continue', fresh: 'New game', start: 'Start new game', saved: 'Saved game', night: 'Night', cloudy: 'Cloudy'},
  cs: {go: 'Pokračovat', fresh: 'Nová hra', start: 'Začít novou hru', saved: 'Uložená hra', night: 'Noc', cloudy: 'Oblačno'},
};
const sleep = ms => new Promise(r => setTimeout(r, ms));

export async function checkStartScreen({call, start, stop, out, profile, exited}) {
  assert(existsSync(autoPath(profile)), 'the exit save wrote no Source auto slot');
  const autoBefore = readFileSync(autoPath(profile), 'utf8');
  const receipt = {};
  async function act(action) {
    const s = await call({op: 'start_screen', action});
    assert(!s.error, `start_screen ${action}: ${s.error}`);
    return s;
  }
  async function select(s, item) {
    for (let i = 0; i < 12 && s.start_screen.selected !== item; i++) s = await act('down');
    assert.equal(s.start_screen.selected, item);
    return s;
  }
  // Up to the world being ready under the screen, which keeps the pause throughout.
  async function held(label) {
    const until = Date.now() + 90000;
    while (Date.now() < until) {
      const s = await call({op: 'status'});
      const t = s.start_screen;
      assert(t?.open && t.phase === 'choosing', `${label}: start screen closed before a choice`);
      assert(t.holds && s.game.paused, `${label}: start screen lost the pause`);
      if (t.saved !== 'reading' && s.ready && s.graphics?.ready && !s.graphics.initializing) return s;
      await sleep(50);
    }
    throw Error(`start screen readiness timeout: ${label}`);
  }
  // After the button: the established owner publishes, then the screen closes.
  async function live(label) {
    const until = Date.now() + 120000;
    while (Date.now() < until) {
      const s = await call({op: 'status'});
      const t = s.start_screen;
      assert.notEqual(t.notice, 'unsupported', `${label}: ${JSON.stringify(t)}`);
      assert.notEqual(t.notice, 'read_failed', `${label}: ${JSON.stringify(t)}`);
      if (!t.open && !s.restoring && s.ground_ready && !s.save.busy) return s;
      await sleep(50);
    }
    throw Error(`start screen play timeout: ${label}`);
  }
  async function shot(name) {
    await call({op: 'capture', path: join(out, `${name}.png`)});
    return JSON.parse(readFileSync(join(out, `${name}.json`)));
  }
  // The open picker's authored pictures (Source headOf / bigOf): all fourteen
  // heads and the one in view on the renderer, within the agreed invoice,
  // while the screen keeps the pause. `?` (someone new) needs no large one.
  async function pictures(label) {
    const until = Date.now() + 30000;
    for (;;) {
      const s = await call({op: 'status'});
      const v = s.start_screen.screen.picker, p = s.start_screen.portraits;
      assert(v, `${label}: picker closed`);
      assert(s.start_screen.holds && s.game.paused, `${label}: the start screen lost the pause`);
      assert.equal(p.unavailable, null, `${label}: ${p.unavailable}`);
      assert.equal(p.error, null, `${label}: ${p.error}`);
      assert.deepEqual(p.heads_failed, [], label);
      const shown = v.tiles.find(t => t.character === v.shown)?.id ?? null;
      if (p.ready && p.heads_resident === 14 && p.renderer?.heads === 0x3fff
        && (shown === null || (p.large === shown && p.renderer.large === v.shown))) {
        assert.equal(p.renderer.texture_bytes + p.renderer.buffer_bytes, 6362496, `${label}: GPU invoice`);
        assert.equal(p.invoice.gpu_bytes, 6362496);
        assert(p.tile >= 40, `${label}: heads ${p.tile}px are not readable`);
        assert(p.quads > 14 && p.quads <= 128 && p.renderer.quads === p.quads, `${label}: quads ${p.quads}`);
        return {s, shown};
      }
      assert(Date.now() < until, `${label}: portraits timeout ${JSON.stringify(p)}`);
      await sleep(50);
    }
  }

  // 1. Continue.
  await start(['--start-screen', 'on']);
  let s = await held('continue-held');
  const lang = s.pause_menu.state.language, L = LABELS[lang];
  let t = s.start_screen;
  assert.equal(t.saved, 'found');
  assert(t.resuming && t.selected === 'go');
  assert.equal(t.screen.card[0], L.saved);
  assert.deepEqual(t.screen.items.slice(0, 2).map(i => i.value), [L.go, L.fresh]);
  assert(!t.screen.items.some(i => i.item === 'season'), 'game rows show while resuming');
  assert(s.restoring, 'the fresh startup scene published under the start screen');
  // The clock and Game stay held: fixed steps and the test pause change nothing.
  const frozen = {clock: s.progress.clock, elapsed: s.game.elapsed};
  for (let i = 0; i < 10; i++) await call({op: 'step', dt: 1 / 60});
  const refused = await call({op: 'pause', value: false});
  assert.match(String(refused.error), /start screen/);
  s = await call({op: 'status'});
  assert.deepEqual({clock: s.progress.clock, elapsed: s.game.elapsed}, frozen, 'start screen advanced the clock');
  assert(s.game.paused);
  // Language: the same Source toggle as the pause menu; every label follows.
  const other = lang === 'en' ? 'cs' : 'en';
  s = await act('language');
  assert.equal(s.pause_menu.state.language, other);
  assert.equal(s.start_screen.screen.items[0].value, LABELS[other].go);
  assert.equal(s.start_screen.screen.card[0], LABELS[other].saved);
  s = await act('language');
  assert.equal(s.pause_menu.state.language, lang);
  // New game brings the choices back; Back returns to the saved game it left.
  s = await act('down');
  assert.equal(s.start_screen.selected, 'fresh');
  s = await act('activate');
  assert(!s.start_screen.resuming);
  assert.equal(s.start_screen.screen.items[0].value, L.start);
  for (const item of ['season', 'time', 'weather', 'view', 'character'])
    assert(s.start_screen.screen.items.some(i => i.item === item && i.editable), `${item} is not live`);
  for (const item of ['place', 'graphics'])
    assert(s.start_screen.screen.items.some(i => i.item === item && !i.editable), `${item} gate missing`);
  s = await act('back');
  assert(s.start_screen.resuming && s.start_screen.selected === 'go');
  // Character: the Source picker over the start screen.
  const target = s.start_screen.character.dressed === 'male-adult-04' ? 'female-adult-08' : 'male-adult-04';
  const storedBefore = stored(characterPath(profile));
  s = await select(s, 'character');
  // Nothing is allocated for pictures until the picker opens (Source builds
  // the dialog on first use).
  assert.equal(s.start_screen.portraits.prepared, false, 'portraits prepared before the picker opened');
  assert.equal(s.start_screen.portraits.renderer, null);
  s = await act('activate');
  let picker = s.start_screen.screen.picker;
  assert(picker, 'Character did not open the picker');
  assert.equal(picker.title, PICKER[lang].title);
  assert.equal(picker.tiles.length, 15);
  assert.equal(picker.tiles[9].id, 'male-adult-04');
  ({s} = await pictures('picker-open'));
  const generation = s.start_screen.portraits.generation;
  // Esc/B closes it without a change, and without leaving the saved game.
  s = await act('down');
  s = await act('back');
  assert(!s.start_screen.screen.picker && s.start_screen.resuming);
  assert.equal(stored(characterPath(profile)), storedBefore, 'closing the picker wrote a character');
  s = await act('activate');
  // Reopened: the heads stayed with the screen (no reload, same generation).
  assert.equal(s.start_screen.portraits.generation, generation, 'reopening reloaded the pictures');
  const uploadsBefore = s.start_screen.portraits.renderer.uploads;
  for (let i = 0; i < 16 && s.start_screen.screen.picker.tiles.find(t => t.focused)?.id !== target; i++)
    s = await act('down');
  // Focus previews: after passing several tiles the latest one's large
  // portrait is the one resident (stale decodes are dropped unseen).
  let view;
  ({s, shown: view} = await pictures('picker-preview'));
  assert.equal(view, target, 'the large portrait is not the focused tile');
  const p = s.start_screen.portraits;
  assert(p.renderer.uploads - uploadsBefore <= 16, `re-uploaded heads: ${p.renderer.uploads - uploadsBefore}`);
  receipt.portraits = {tile: p.tile, quads: p.quads, gpu_bytes: p.invoice.gpu_bytes,
    uploads: p.renderer.uploads, upload_bytes: p.renderer.upload_bytes,
    max_frame_upload_bytes: p.invoice.max_frame_upload_bytes,
    capture_samples: (await shot('start-screen-picker')).capture_samples ?? null};
  s = await act('activate');
  assert.equal(s.start_screen.screen.picker.tiles.find(t => t.checked)?.id, target, 'first Enter picks');
  s = await act('activate');
  assert(!s.start_screen.screen.picker, 'second Enter takes it');
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'character').value, LOOKS[target][lang]);
  assert.equal(stored(characterPath(profile)), target, 'Source saveCharacter stores the exact AVATARS name');
  // The actual body is prepared and installed while the screen keeps the pause.
  const dressedUntil = Date.now() + 60000;
  for (;;) {
    s = await call({op: 'status'});
    const c = s.start_screen.character;
    assert(s.start_screen.holds && s.game.paused, 'the start screen lost the pause while dressing');
    assert.equal(c.error, null, `character preparation: ${c.error}`);
    if (c.settled && c.dressed === target) break;
    assert(Date.now() < dressedUntil, `character install timeout: ${JSON.stringify(c)}`);
    await sleep(50);
  }
  assert.deepEqual({clock: s.progress.clock, elapsed: s.game.elapsed}, frozen, 'dressing advanced the clock');
  assert.equal(s.detailed_avatar.body, target);
  assert(s.detailed_avatar.gpu_ready, 'the new body is not on the renderer');
  receipt.character = {target, cpu_bytes: s.detailed_avatar.cpu_bytes, texture_gpu_bytes: s.detailed_avatar.texture_gpu_bytes, swaps: s.start_screen.character.swaps};
  s = await select(s, 'go');
  receipt.continue_capture = (await shot('start-screen-continue')).capture_samples ?? null;
  assert.equal(readFileSync(autoPath(profile), 'utf8'), autoBefore, 'the held start screen wrote the auto slot');
  s = await act('activate');
  assert.equal(s.start_screen.phase, 'starting');
  assert(s.start_screen.pending?.resume);
  s = await live('continued');
  assert(!s.game.paused, 'continued game stayed paused');
  assert(Math.hypot(s.game.walker.x - exited.game.walker.x, s.game.walker.y - exited.game.walker.y) < .001,
    'Continue changed the saved geographic position');
  for (const field of ['clock', 'money', 'health', 'season'])
    assert.equal(s.progress[field], exited.progress[field], `Continue ${field}`);
  assert.equal(s.detailed_avatar.body, target, 'the continued game is not in the chosen body');
  // The screen closed: its pictures were released (GPU set dropped, nothing
  // held for upload); any late worker's credit returns when its result drops.
  {
    const p = s.start_screen.portraits;
    assert.equal(p.prepared, false, 'portraits kept after the start screen closed');
    assert.equal(p.renderer, null, 'the renderer kept the portrait textures');
    assert.equal(p.invoice.gpu_bytes, 0);
    assert.equal(p.invoice.held_credit_bytes, 0);
    assert.equal(p.quads, 0);
    const until = Date.now() + 10000;
    while ((await call({op: 'status'})).start_screen.portraits.invoice.worker_credit_bytes !== 0) {
      assert(Date.now() < until, 'a portrait worker kept its CPU credit');
      await sleep(50);
    }
  }
  receipt.continued = {clock: s.progress.clock, walker: [s.game.walker.x, s.game.walker.y]};
  await stop();

  // 2. A new game with Source choices: Night, Cloudy, From above.
  await start(['--start-screen', 'on']);
  s = await held('new-held');
  assert(s.start_screen.resuming, 'the continued game was not saved for the next start');
  // The picker stays closed on this screen: no picture is read or allocated.
  const pictureless = () => {
    const p = s.start_screen.portraits;
    assert.equal(p.prepared, false, 'portraits prepared without the picker');
    assert.equal(p.renderer, null);
    assert.equal(p.invoice.workers, 0);
    return true;
  };
  pictureless();
  // The pick was kept for this launch: shown on its row, then dressed at launch.
  assert.equal(s.start_screen.character.chosen, target);
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'character').value, LOOKS[target][lang]);
  // Random: someone new each game, the key removed (Source removeItem).
  s = await select(s, 'character');
  s = await act('left');
  assert.equal(s.start_screen.character.chosen, null);
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'character').value, PICKER[lang].random);
  assert.equal(stored(characterPath(profile)), null, 'Random kept a stored character');
  s = await select(s, 'go');
  s = await act('down');
  s = await act('activate');
  assert(!s.start_screen.resuming);
  s = await select(s, 'time');
  for (let i = 0; i < 4; i++) s = await act('right');
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'time').value, L.night);
  s = await select(s, 'weather');
  s = await act('right');
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'weather').value, L.cloudy);
  s = await select(s, 'view');
  s = await act('left');
  s = await act('left');
  assert.equal(s.start_screen.view, 'overhead');
  s = await select(s, 'go');
  receipt.new_game_picker_unopened = pictureless();
  const autoHeld = readFileSync(autoPath(profile), 'utf8');
  s = await act('activate');
  assert.equal(s.start_screen.phase, 'starting');
  assert.equal(s.start_screen.screen.card[0], L.fresh);
  assert.equal(readFileSync(autoPath(profile), 'utf8'), autoHeld, 'pressing Start rewrote the auto slot');
  s = await live('new-game');
  assert(!s.game.paused, 'new game stayed paused');
  const seconds = ((s.progress.clock % 86400) + 86400) % 86400;
  assert(Math.abs(seconds - 5400) < 5, `Night begins at 01:30, got ${seconds}s`);
  assert.equal(s.progress.weather.kind, 'cloudy');
  assert.equal(s.game.view, 'overhead');
  assert.equal(readFileSync(viewPath(profile), 'utf8'), 'overhead', 'the start View was not kept for next time');
  assert.equal(s.detailed_avatar.body, s.start_screen.character.wanted, 'someone new: this launch\'s body');
  assert(s.start_screen.character.settled);
  receipt.new_game = {seconds, weather: s.progress.weather.kind, view: s.game.view,
    capture_samples: (await shot('start-screen-new-game-overhead')).capture_samples ?? null};
  await stop();
  return receipt;
}

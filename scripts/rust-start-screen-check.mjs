// Source start screen (src/startscreen.ts) on the native host, opted in with
// --start-screen on and driven through the same start_screen actions as the
// ordinary keyboard/controller routing. Two fresh processes on the route's
// real profile: Continue the Source `auto` slot the previous run's exit save
// wrote, then a new game with Source Time/Weather/View choices.
import assert from 'node:assert/strict';
import {existsSync, readFileSync} from 'node:fs';
import {join} from 'node:path';

const autoPath = profile => join(profile, `kv-${Buffer.from('save:auto').toString('hex')}.json`);
const viewPath = profile => join(profile, `kv-${Buffer.from('playerView').toString('hex')}.json`);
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
  for (const item of ['season', 'time', 'weather', 'view'])
    assert(s.start_screen.screen.items.some(i => i.item === item && i.editable), `${item} is not live`);
  for (const item of ['place', 'character', 'graphics'])
    assert(s.start_screen.screen.items.some(i => i.item === item && !i.editable), `${item} gate missing`);
  s = await act('back');
  assert(s.start_screen.resuming && s.start_screen.selected === 'go');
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
  receipt.continued = {clock: s.progress.clock, walker: [s.game.walker.x, s.game.walker.y]};
  await stop();

  // 2. A new game with Source choices: Night, Cloudy, From above.
  await start(['--start-screen', 'on']);
  s = await held('new-held');
  assert(s.start_screen.resuming, 'the continued game was not saved for the next start');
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
  receipt.new_game = {seconds, weather: s.progress.weather.kind, view: s.game.view,
    capture_samples: (await shot('start-screen-new-game-overhead')).capture_samples ?? null};
  await stop();
  return receipt;
}

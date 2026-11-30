// Installed radio controls on the route harness's confirmed owned native child.
// Invoke after ordinary timed car entry, with real output and an isolated profile.
// The caller owns process/port/lock/evidence cleanup and save/load wrapping.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const RADIO_BUS = 7;
export async function checkRadio({call, step, shot, mark, profile}) {
  const receipts = [];
  const file = key => join(profile, `kv-${Buffer.from(key).toString('hex')}.json`);
  let state = await call({op: 'status'});
  function radio(s = state) {
    assert(s.audio_preferences?.radio_available && s.audio_preferences.radio,
      `real radio owner unavailable: ${s.audio_preferences?.radio_error}`);
    assert.equal(s.audio_preferences.radio_error, null, 'radio host command failed');
    return s.audio_preferences.radio;
  }
  function healthy(s = state) {
    const r = radio(s);
    assert.equal(r.native_gate, null, `native radio availability failure: ${JSON.stringify(r)}`);
    assert.equal(r.failed_station, null, `source station failed: ${JSON.stringify(r)}`);
    return r;
  }
  function record(label) {
    assert(receipts.length < 20, 'bounded radio milestone trace exhausted');
    const receipt = {label, radio: radio(), context: state.audio_context,
      station_index: state.audio_preferences.radio_station_index,
      remembered_station: state.audio_preferences.radio_car_station,
      volumes: state.audio_preferences.volumes, driving: state.game.driving};
    receipts.push(receipt);
    mark(label, state);
  }
  // One ordinary step per real ~16ms; fast simulated steps do not prove that a
  // network decoder or the actual output callback has made wall-time progress.
  async function frame() {
    const before = Date.now();
    state = await step({handbrake: true}, 1);
    await sleep(Math.max(0, 16 - (Date.now() - before)));
    return state;
  }
  async function pump(ms) {
    const until = Date.now() + ms;
    do { await frame(); } while (Date.now() < until);
    state = await call({op: 'status'});
    return state;
  }
  async function playing(label) {
    const before = radio().consumed_frames;
    const until = Date.now() + 30000;
    do {
      await frame();
      const r = healthy();
      if (r.on && r.want && r.streaming && !r.loading_static && r.playing_events > 0
        && r.consumed_frames > before + 4410) {
        record(label);
        return;
      }
    } while (Date.now() < until);
    assert.fail(`${label}: no real decoded output/Playing/static-stop within 30s: ${JSON.stringify(radio())}`);
  }
  async function panel(index) {
    state = await call({op: 'audio_settings', action: 'toggle'});
    assert(state.audio_settings.open && state.game.paused, 'F10 did not own pause');
    for (let i = 0; i < 10 && state.audio_settings.selection !== index; i++) {
      state = await call({op: 'audio_settings', action: 'down'});
    }
    assert.equal(state.audio_settings.selection, index, 'working radio F10 row missing');
  }
  async function closePanel() {
    state = await call({op: 'audio_settings', action: 'close'});
    assert(!state.audio_settings.open && !state.game.paused && state.audio_context.running,
      'F10 close failed to restore the prior running context');
  }
  assert(state.game.driving && !state.game.boarding.play && !state.game.paused,
    'radio smoke requires completed ordinary car entry');
  assert(state.audio.device && state.audio_on && state.audio_context.running,
    'radio smoke requires the actual running unmuted output');
  healthy();
  const context = radio().context;
  const initialStation = state.audio_preferences.radio_station_index;
  assert(Number.isInteger(initialStation) && initialStation >= 0,
    'fresh isolated radio profile must begin with a real selected source station');
  await playing('radio-first-real-pcm');
  await shot('radio-playing', 'third');

  // These are the installed R / Shift+R actions. Source next includes an off
  // position after the last station; previous then restores the original.
  state = await call({op: 'audio_station', previous: false});
  await frame();
  assert.notEqual(state.audio_preferences.radio_station_index, initialStation, 'R did not tune');
  record('radio-next');
  state = await call({op: 'audio_station', previous: true});
  await frame();
  assert.equal(state.audio_preferences.radio_station_index, initialStation, 'Shift+R did not restore station');
  await playing('radio-previous-real-pcm');

  await panel(8);
  state = await call({op: 'audio_settings', action: 'activate'});
  assert(!radio().on && !radio().loading_static, 'Car radio off did not stop its source static');
  assert.equal(readFileSync(file('radio'), 'utf8'), 'off', 'radio off intent was not stored');
  await shot('radio-settings-off', 'third');
  record('radio-f10-off');
  state = await call({op: 'audio_settings', action: 'activate'});
  assert(radio().on, 'Car radio on did not select a source station');
  assert.equal(readFileSync(file('radio'), 'utf8'), 'on', 'radio on intent was not stored');
  await closePanel();
  // Off/on intentionally selects a source random station. Do not retry failed
  // stations or substitute one just to obtain a successful smoke result.
  await playing('radio-f10-on-real-pcm');

  const volume = state.audio_preferences.volumes[RADIO_BUS];
  assert(volume > 0, 'isolated profile radio volume is already zero');
  await panel(9);
  for (let i = 0; i < 21 && state.audio_preferences.volumes[RADIO_BUS] > 0; i++) {
    state = await call({op: 'audio_settings', action: 'left'});
  }
  assert.equal(state.audio_preferences.volumes[RADIO_BUS], 0);
  assert.equal(JSON.parse(readFileSync(file('mix'), 'utf8')).radio, 0, 'zero radio volume was not stored');
  await shot('radio-settings-zero', 'third');
  await closePanel();
  await pump(250);
  assert(!radio().streaming && !radio().loading_static, 'zero volume retained radio download/static');
  assert(state.audio_context.running, 'zero radio volume held the whole sound context');
  record('radio-f10-zero');
  await panel(9);
  for (let i = 0; i < 21 && state.audio_preferences.volumes[RADIO_BUS] < volume - 1e-12; i++) {
    state = await call({op: 'audio_settings', action: 'right'});
  }
  assert(Math.abs(state.audio_preferences.volumes[RADIO_BUS] - volume) < 1e-12,
    'F10 did not restore the real radio gain');
  await closePanel();
  await playing('radio-f10-volume-restored');

  state = await call({op: 'pause', value: true});
  await pump(100); // Let the already-started callback reach its polling boundary.
  const heldClock = state.audio_context.clock_frames;
  const frozen = {game: state.game, progress: state.progress};
  await pump(250);
  assert(!state.audio_context.running && !radio().streaming);
  assert.equal(state.audio_context.clock_frames, heldClock, 'pause advanced actual output clock');
  assert.deepEqual({game: state.game, progress: state.progress}, frozen, 'paused radio steps advanced gameplay');
  record('radio-pause-frozen');
  state = await call({op: 'pause', value: false});
  await playing('radio-resumed-real-pcm');

  state = await call({op: 'audio', on: false});
  const mutedClock = state.audio_context.clock_frames;
  await pump(250);
  assert(!state.audio_on && state.audio_context.running && !radio().streaming && !radio().loading_static,
    'mute did not close radio download while retaining context time');
  assert(state.audio_context.clock_frames > mutedClock, 'master mute froze the actual output clock');
  record('radio-master-muted');
  state = await call({op: 'audio', on: true});
  await playing('radio-unmuted-real-pcm');

  const remembered = state.audio_preferences.radio_car_station;
  state = await call({op: 'interact'});
  for (let i = 0; i < 360 && (state.game.driving || state.game.boarding.play); i++) await frame();
  assert(!state.game.driving && !state.game.boarding.play, 'ordinary radio car exit did not finish');
  await frame();
  assert(!radio().want, 'on-foot listener still requests in-car radio');
  record('radio-car-exit');
  state = await call({op: 'interact'});
  for (let i = 0; i < 360 && (!state.game.driving || state.game.boarding.play); i++) await frame();
  assert(state.game.driving && !state.game.boarding.play, 'ordinary radio car reentry did not finish');
  await playing('radio-reentered-real-pcm');
  assert.equal(state.audio_preferences.radio_car_station, remembered, 'same car lost its actual station');
  assert.equal(radio().context, context, 'ordinary controls recreated the shared radio context');
  assert.equal(state.audio_preferences.radio_station_index, remembered);
  await shot('radio-reentered', 'eye');
  return {state, receipt: {context, initial_station: initialStation,
    remembered_station: remembered, station_id: radio().station_id,
    radio_volume: volume, milestones: receipts}};
}

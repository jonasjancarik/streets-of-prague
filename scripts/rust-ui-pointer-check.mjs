// Input-only extension to the existing native route/start/transfer observers.
// Every point comes from the actual published HUD/poster rectangles. No UI,
// focus, preference, body, outcome or frame state is injected.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const TABS = ['Game', 'Display', 'Controls', 'Sound', 'More'];
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
// Row names as settings.rows gives them; a level is 'Level:low'.
const named = row => typeof row === 'string' ? row : 'Level:' + row.Level.toLowerCase();
export const rowIndex = (s, name) => s.settings.rows.findIndex(r => named(r) === name);
/// The same way by ordinary keys: from the open pause menu to a page or row.
/// `act` sends one settings action and returns the status after it.
export async function keysTo(act, ...rows) {
  let s = await act('open');
  for (const [i, name] of rows.entries()) {
    for (let n = 0; n < 12 && named(s.settings.selected) !== name; n++) s = await act('down');
    assert.equal(named(s.settings.selected), name, `no ${name} on ${s.settings.page}`);
    if (i < rows.length - 1) s = await act('activate');
  }
  return s;
}
export function pointer(call) {
  const raw = async input => {
    const s = await call({op: 'pointer', ...input});
    assert(!s.error, `ordinary pointer: ${s.error}`);
    return s;
  };
  async function ready(panel, select = () => true) {
    const until = Date.now() + 10000;
    for (;;) {
      const s = await call({op: 'status'}), p = s.pointer_ui;
      if (p?.panel === panel && p.layout && select(p, s)) return s;
      assert(Date.now() < until, `published pointer ${panel}: ${JSON.stringify(p)}`);
      await sleep(30);
    }
  }
  async function click(panel, select) {
    let s = await ready(panel, (p, s) => !!select(p, s));
    // Hover may focus/scroll a row or move a Source poster tile. Re-resolve its
    // current accepted bounds before pressing, then use the same release path.
    for (let i = 0; i < 3; i++) {
      let rect = select(s.pointer_ui, s);
      assert(rect?.length === 4 && rect[2] > rect[0] && rect[3] > rect[1]);
      const at = [(rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2];
      await raw({kind: 'move', x: at[0], y: at[1]});
      s = await ready(panel, (p, s) => !!select(p, s));
      rect = select(s.pointer_ui, s);
      if (at[0] >= rect[0] && at[0] < rect[2] && at[1] >= rect[1] && at[1] < rect[3]) break;
      assert(i < 2, 'pointer control did not settle under its actual layout');
    }
    s = await raw({kind: 'press'});
    assert(s.pointer_ui.pressed, `published ${panel} did not capture its control`);
    s = await raw({kind: 'release'});
    assert(s.pointer_consumed && !s.pointer_ui.pressed, `${panel} release leaked`);
    return s;
  }
  return {
    raw, ready, click,
    // Menu pages by name, through the drawn tabs and rows. Rows are found in
    // settings.rows, so a page can gain a row without breaking its callers.
    tab: (panel, name) => click(panel, p => p.menu?.tabs[TABS.indexOf(name)]),
    row: async (name, part = 'rect') => {
      const s = await ready('settings', (_, s) => rowIndex(s, name) >= 0);
      return click('settings', p => p.rows.find(r => r.item === rowIndex(s, name))?.[part]);
    },
    // From the pause menu to the Display tab, then through each named row.
    settings: async (...rows) => {
      await click('pause', p => p.menu?.tabs[TABS.indexOf('Display')]);
      await ready('settings', (_, s) => s.settings.page === 'Main');
      for (const name of rows) {
        const page = (await ready('settings', (_, s) => rowIndex(s, name) >= 0)).settings.page;
        const i = rowIndex(await call({op: 'status'}), name);
        await click('settings', p => p.rows.find(r => r.item === i)?.rect);
        await ready('settings', (_, s) => s.settings.page !== page);
      }
      return ready('settings');
    },
    // The game tab, from any other tab.
    game: async panel => { await click(panel, p => p.menu?.tabs[TABS.indexOf('Game')]); return ready('pause'); },
    // The x in the corner closes the whole menu and resumes play.
    close: panel => click(panel, p => p.menu?.close),
    back: panel => click(panel, p => p.menu?.back),
    item: (panel, item, part = 'rect') => click(panel, p => p.rows.find(r => r.item === item)?.[part]),
    shortcut: (panel, key) => click(panel, p => p.rows.flatMap(r => r.shortcuts).find(s => s.key === key)?.rect),
    portrait: item => click('start', p => p.portraits[item]),
  };
}
export async function checkPointerSettings({call, shot, feedbackPath}) {
  const ui = pointer(call), receipt = {};
  let s = await call({op: 'pause_menu', action: 'toggle'});
  const frozen = {elapsed: s.game.elapsed, clock: s.progress.clock, car: s.game.car, walker: s.game.walker};
  s = await ui.ready('pause');
  // A cancelled press never resumes the game or becomes gameplay input.
  const resume = s.pointer_ui.rows.find(r => r.item === 0).rect;
  await ui.raw({kind: 'move', x: (resume[0] + resume[2]) / 2, y: (resume[1] + resume[3]) / 2});
  await ui.ready('pause');
  await ui.raw({kind: 'press'}); await ui.raw({kind: 'leave'});
  s = await ui.raw({kind: 'release'});
  assert(s.pause_menu.state.open && s.game.paused, 'cancelled pointer resumed gameplay');
  const language = s.pause_menu.state.language;
  await ui.item('pause', 6);
  s = await ui.ready('pause'); assert.notEqual(s.pause_menu.state.language, language);
  await ui.item('pause', 6);
  s = await ui.tab('pause', 'Sound');
  s = await ui.ready('audio'); const engine = s.audio_preferences.volumes[0];
  s = await ui.item('audio', 1, 'decrease');
  assert(Math.abs(s.audio_preferences.volumes[0] - Math.max(0, engine - .05)) < 1e-12);
  if (engine >= .05) {
    s = await ui.item('audio', 1, 'increase');
    assert(Math.abs(s.audio_preferences.volumes[0] - engine) < 1e-12);
  }
  const before = s.audio_settings.selection;
  s = await ui.raw({kind: 'wheel', delta_y: 120});
  assert.notEqual(s.audio_settings.selection, before, 'modal wheel did not navigate audio controls');
  await ui.shortcut('audio', 'Escape');
  await ui.settings('Overview', 'Levels');
  // Picking a level changes nothing until Apply.
  const level = s.settings.graphics.stored.choice;
  await ui.row(level === 'low' ? 'Level:medium' : 'Level:low'); s = await ui.ready('settings');
  assert.equal(s.settings.selected, 'Apply'); assert.equal(s.settings.graphics.stored.choice, level);
  if (shot) await shot('pointer-levels');
  await ui.back('settings'); s = await ui.ready('settings', (_, s) => s.settings.page === 'Overview');
  await ui.row('Graphics'); s = await ui.ready('settings', (_, s) => s.settings.page === 'Graphics');
  if (shot) await shot('pointer-graphics');
  await ui.shortcut('settings', 'Escape');
  await ui.back('settings'); await ui.ready('settings', (_, s) => s.settings.page === 'Main');
  await ui.row('FirstPerson'); s = await ui.ready('camera');
  const fov = s.first_person_settings.fov;
  s = await ui.item('camera', 0, fov > 45 ? 'decrease' : 'increase');
  assert.notEqual(s.first_person_settings.fov, fov);
  await ui.item('camera', 0, fov > 45 ? 'increase' : 'decrease');
  await ui.shortcut('camera', 'Escape');
  await ui.tab('settings', 'More'); await ui.ready('help', (_, s) => s.controls_help.more);
  await ui.item('help', 0); s = await ui.ready('help', (_, s) => s.controls_help.credits);
  if (shot) await shot('pointer-credits');
  await ui.back('help'); s = await ui.ready('help', (_, s) => s.controls_help.more);
  await ui.item('help', 1); s = await ui.ready('help', (_, s) => s.controls_help.services);
  if (shot) await shot('pointer-web-services');
  if(feedbackPath){
    const frozenFeedback={elapsed:s.game.elapsed,clock:s.progress.clock,car:s.game.car,walker:s.game.walker};
    s=await call({op:'feedback_export',path:feedbackPath});assert(!s.error,s.error);assert(s.native_feedback.exported&&s.native_feedback.submitted_by_native===false);
    const native=JSON.parse(readFileSync(feedbackPath,'utf8'));assert.equal(native.format,'sop-native-feedback/1');assert(native.context.startsWith('Streets of Prague Native'));assert(native.scenario.startsWith('Native scene diagnostic'));
    const png=Buffer.from(native.screenshot.slice('data:image/png;base64,'.length),'base64');assert(png.readUInt32BE(16)<=1280&&png.readUInt32BE(20)<=1280);
    assert.deepEqual({elapsed:s.game.elapsed,clock:s.progress.clock,car:s.game.car,walker:s.game.walker},frozenFeedback);
    receipt.nativeFeedback={bytes:readFileSync(feedbackPath).length,attachment:[png.readUInt32BE(16),png.readUInt32BE(20)],nativeHttp:false,hostedSend:'not exercised'};
  }
  await ui.game('help');
  // The actual catalogue/confirmation owner remains in charge. A first click
  // arms a real load; Back discards it without replacing the current scene.
  await ui.item('pause', 2); s = await ui.ready('saves');
  const first = s.pointer_ui.rows.find(r => r.item !== null);
  assert(first, 'the existing route manual save is absent from the catalogue');
  await ui.item('saves', first.item);
  s = await ui.shortcut('saves', 'Escape');
  assert(!s.saved_games.state.open && s.pause_menu.state.open);
  assert.deepEqual({elapsed: s.game.elapsed, clock: s.progress.clock, car: s.game.car, walker: s.game.walker}, frozen, 'modal pointer changed gameplay');
  await ui.close('pause');
  receipt.scope = 'published ordinary pointer; pause, CS/EN, audio, graphics, numeric camera, help/credits/web services and real saved-list confirmation/back';
  receipt.cpu_bytes = s.pointer_ui.cpu_bytes;
  receipt.os_pointer_delivery_qualified = false;
  return receipt;
}

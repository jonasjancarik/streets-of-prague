// Source start screen (src/startscreen.ts) on the native host, opted in with
// --start-screen on and driven through the same start_screen actions as the
// ordinary keyboard/controller routing. Two fresh processes on the route's
// real profile: Continue the Source `auto` slot the previous run's exit save
// wrote, then a new game with Source Time/Weather/View choices. Character
// (src/characters.ts): the picker's Esc/pick/take, the stored exact AVATARS
// name, the actual body prepared and installed on the player before play,
// kept for the next launch, then Random (key removed). Picker pictures: the
// fourteen authored heads and the focused one's large portrait within the
// exact 6,362,496 B GPU invoice, actually submitted by the pass presenting the
// window (Source HDR display or legacy HUD), latest preview wins, released
// with the screen, never allocated when the picker stays closed. Place
// (startscreen.ts/startmap.ts/main.ts STARTS): the launch loads at its random
// street; the new game picks a spot on the map with the panel keys, the held
// unpublished start moves there, and the game begins at that spot's kerb.
import assert from 'node:assert/strict';
import {pointer} from './rust-ui-pointer-check.mjs';
import {existsSync, readFileSync, readdirSync, writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';

const autoPath = profile => join(profile, `kv-${Buffer.from('save:auto').toString('hex')}.json`);
const viewPath = profile => join(profile, `kv-${Buffer.from('playerView').toString('hex')}.json`);
const characterPath = profile => join(profile, `kv-${Buffer.from('character').toString('hex')}.json`);
const stored = path => existsSync(path) ? readFileSync(path, 'utf8') : null;
const manualSnapshot=profile=>{
  const prefix='kv-'+Buffer.from('save:hand:').toString('hex');
  return Object.fromEntries(readdirSync(profile).filter(n=>n.startsWith(prefix)).sort().map(n=>{
    const bytes=readFileSync(join(profile,n));assert(bytes.length<=16*1024*1024);return[n,createHash('sha256').update(bytes).digest('hex')];}));
};
// Source characters.ts LOOKS / cs.ts for the two bodies used here.
const LOOKS = {
  'male-adult-04': {en: 'Black jacket over a hoodie', cs: 'Černá bunda přes mikinu'},
  'female-adult-08': {en: 'Olive T-shirt and jeans', cs: 'Olivové tričko a džíny'},
};
// Source rocketbox.ts dresses the player with avatarDyes.outfit(body, Walker
// look people.ts): actual src/avatarDyes.ts under node, in AVATARS order.
const SELF_OUTFIT = Object.fromEntries([
  'female-adult-01', 'female-adult-03', 'female-adult-05', 'female-adult-08', 'female-adult-11',
  'female-adult-14', 'business-female-02', 'male-adult-01', 'male-adult-04', 'male-adult-07',
  'male-adult-10', 'male-adult-13', 'male-adult-17', 'business-male-03',
].map((id, i) => [id, [0, 1, 1, 4, 0, 1, 0, 2, 1, 0, 0, 0, 1, 0][i]]));
// The player's prepared body wears Source's colourway for it (no look editor
// or appearance key exists in Source; every view draws this one dye).
const dressed = (s, label) => {
  const body = s.detailed_avatar.body;
  assert(body in SELF_OUTFIT, `${label}: unknown body ${body}`);
  assert.equal(s.detailed_avatar.outfit, SELF_OUTFIT[body], `${label}: ${body} is not in its Source colourway`);
  return {body, outfit: s.detailed_avatar.outfit};
};
const PICKER = {en: {title: 'Who do you want to be?', random: 'Random'}, cs: {title: 'Za koho chcete hrát?', random: 'Náhodná'}};
const LABELS = {
  en: {go: 'Continue', fresh: 'New game', roam: 'Free roam', start: 'Start new game', saved: 'Saved game', night: 'Night', cloudy: 'Cloudy'},
  cs: {go: 'Pokračovat', fresh: 'Nová hra', roam: 'Volná hra', start: 'Začít novou hru', saved: 'Uložená hra', night: 'Noc', cloudy: 'Oblačno'},
};
const sleep = ms => new Promise(r => setTimeout(r, ms));
// Source main.ts STARTS names and the Place / startmap.ts strings (cs.ts).
const STARTS = ['Újezd', 'Malostranské náměstí', 'Pařížská', 'Masarykovo nábřeží', 'Václavské náměstí',
  'Karlovo náměstí', 'Náměstí Míru', 'Anděl', 'Letenské náměstí', 'Náměstí Jiřího z Poděbrad'];
const PLACE = {
  en: {random: 'Random street', link: 'Location from link', title: 'Where do you want to start?'},
  cs: {random: 'Náhodná ulice', link: 'Místo z odkazu', title: 'Kde chcete začít?'},
};
const near = (a, b, m) => !!a && !!b && Math.hypot(a[0] - b[0], a[1] - b[1]) <= m;

export async function startScreenFocus(s,{call,focusWindow,sleep:wait=sleep}){
  const usable=s=>s.photo?.window_input&&!s.photo.window_input.occluded&&!s.photo.window_input.suspended&&!s.photo.window_input.exit_requested;
  const refuse=reason=>{const e=new Error('ordinary Source start-map setup unavailable: '+reason);e.classification='observer-window-input';return e;};
  if(!usable(s))throw refuse('owned native window is unavailable');
  if(s.photo.window_input.focused===true)return s;
  if(s.photo.window_input.focused!==false)throw refuse('actual focus state is unavailable');
  if(typeof focusWindow!=='function')throw refuse('no owned-window focus callback');
  try{await focusWindow();}catch(e){throw refuse(e.message);}const until=Date.now()+45000;
  do{await wait(100);s=await call({op:'status'});if(!usable(s))throw refuse('owned window became unavailable');if(s.photo.window_input.focused===true)return s;}while(Date.now()<until);
  throw refuse('real OS focus did not arrive within bounded setup');
}
// Cold graphics availability is not a completed current-camera publication.
export function heldStartPictureReady(s){
  return s.start_screen?.saved!=='reading' && s.ready && s.graphics?.ready
    && !s.graphics.initializing && s.presentation_frame_ready && !s.bins?.view_error;
}
// Authenticate the actual launch input, not a random draw unused by --at.
export function initialStartPlace(s,linkedPoint=null){
 const p=s.start_screen.place,lang=s.pause_menu.state.language;
 assert(p.offered&&p.random&&STARTS.includes(p.random.name),'actual Source random draw absent');
 assert(p.random.at?.length===2&&p.random.at.every(Number.isFinite));
 assert(linkedPoint===null||linkedPoint.length===2&&linkedPoint.every(Number.isFinite));
 assert.deepEqual(p.link,linkedPoint,'actual linked startup input differs');
 const kind=linkedPoint?'link':'random',point=linkedPoint??p.random.at;
 assert.equal(p.place,kind,'default Source place selection differs from launch input');
 assert.equal(s.start_screen.screen.items.find(i=>i.item==='place').value,PLACE[lang][kind]);
 assert(near(p.held,point,1e-6),'held Source start differs from its selected launch input');
 return{kind,point:[...point],random:{name:p.random.name,at:[...p.random.at]}};
}
export function selfTestStartPlaces(){
 const s={pause_menu:{state:{language:'en'}},start_screen:{place:{offered:true,random:{name:'Újezd',at:[10,20]},link:null,place:'random',held:[10,20]},screen:{items:[{item:'place',value:'Random street'}]}}};
 assert.equal(initialStartPlace(s).kind,'random');
 const linked=structuredClone(s);Object.assign(linked.start_screen.place,{link:[1,2],place:'link',held:[1,2]});linked.start_screen.screen.items[0].value='Location from link';assert.equal(initialStartPlace(linked,[1,2]).kind,'link');
 for(const edit of [q=>q.start_screen.place.held=[10,20],q=>q.start_screen.place.link=[3,4],q=>q.start_screen.screen.items[0].value='Random street',q=>q.start_screen.place.place='random']){const bad=structuredClone(linked);edit(bad);assert.throws(()=>initialStartPlace(bad,[1,2]));}
 assert.throws(()=>initialStartPlace(linked));linked.pause_menu.state.language='cs';linked.start_screen.screen.items[0].value='Místo z odkazu';assert.equal(initialStartPlace(linked,[1,2]).kind,'link');
}
export async function checkStartScreen({call, start, stop, out, profile, exited, pointerInput = false, focusWindow, validateLive, afterLive, freshFirst = false, linkedPoint = null, firstStartOnly = false, continueCharacter = null, liveNew = false, returnMenu = false, returnMenuAt = 'continued', coreNew = false}) {
  assert(!firstStartOnly||freshFirst&&typeof afterLive==='function','short throughput requires the real first Start');
  assert(continueCharacter===null||freshFirst&&!firstStartOnly&&continueCharacter==='female-adult-08','Continue character must use the ordinary existing picker');
  assert(!liveNew||freshFirst&&!firstStartOnly&&linkedPoint&&typeof afterLive==='function','live New requires the complete linked product lifecycle');
  assert(!returnMenu||freshFirst&&!firstStartOnly&&typeof afterLive==='function','Return Menu requires the complete product lifecycle');
  assert(['continued','first-started'].includes(returnMenuAt),'unsupported Return timing');
  assert(!coreNew||freshFirst&&!firstStartOnly&&linkedPoint,'core New requires the ordinary complete linked launch');
  const receipt = {pointer_input:pointerInput,core_new_scope:coreNew?'ordinary linked New and live New; wider map qualification deferred':null};const ui=pointer(call);
  async function act(action) {
    const s = await call({op: 'start_screen', action});
    assert(!s.error, `start_screen ${action}: ${s.error}`);
    return s;
  }
  async function pressGo(before) {
    const path = join(profile, `kv-${Buffer.from('beta-note').toString('hex')}.json`);
    const first = stored(path) !== 'seen';
    const heldAuto = stored(autoPath(profile));
    const s = await act('activate');
    const t = s.start_screen;
    assert.equal(!!t.screen.beta, first, 'first press must show the beta note exactly once per profile');
    if (!first) return s;
    assert(t.open && t.holds && s.game.paused && !t.released && !t.pending && !t.reading);
    assert.equal(t.screen.beta.newsletter_selected, false);
    assert.equal(t.screen.beta.browser_opened, null);
    assert.equal(t.screen.items.length, 0);
    assert.equal(s.progress.clock, before.progress.clock);
    assert.equal(s.game.elapsed, before.game.elapsed);
    assert.equal(stored(path), 'seen');
    assert.equal(stored(autoPath(profile)), heldAuto);
    receipt.beta_note = {held:true, seen:true, resume:t.resuming};
    return act('activate'); // Default dismissal, no link activation.
  }
  async function select(s, item) {
    for (let i = 0; i < 12 && s.start_screen.selected !== item; i++) s = await act('down');
    assert.equal(s.start_screen.selected, item);
    return s;
  }
  // The choices of a new game are on the free roam page.
  async function roam(s) {
    s = await select(s, 'fresh');
    s = await act('activate');
    assert.equal(s.start_screen.screen.page, 'free_roam');
    assert(!s.start_screen.resuming && s.start_screen.selected === 'go');
    return s;
  }
  // Up to the world being ready under the screen, which keeps the pause throughout.
  async function held(label) {
    const until = Date.now() + 90000;
    while (Date.now() < until) {
      const s = await call({op: 'status'});
      const t = s.start_screen;
      // The API listens before Mvp publication; its initial {ready:false}
      // is preparation, not a closed start screen or a player choice.
      if (!t && s.ready === false) { await sleep(50); continue; }
      assert(t?.open && t.phase === 'choosing', `${label}: start screen closed before a choice`);
      assert(t.holds && s.game.paused, `${label}: start screen lost the pause`);
      if (heldStartPictureReady(s)) return s;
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
      if (!t.open && !s.restoring && s.ground_ready && !s.save.busy) return validateLive?await validateLive(label):s;
      await sleep(50);
    }
    throw Error(`start screen play timeout: ${label}`);
  }
  async function shot(name) {
    await call({op: 'capture', path: join(out, `${name}.png`)});
    return JSON.parse(readFileSync(join(out, `${name}.json`)));
  }
  async function verifyReturnMenu(timing){
    assert.equal(receipt.return_menu,undefined,'one Return qualification per product run');
    // Independent positive gate BEFORE ordinary New: Source saves.exit writes
    // the actual current auto, returns to the real held menu, then Continue.
    const r=receipt.return_menu={complete:false,timing,scope:'ordinary Foot Return Menu/auto/Continue and one genuine restored tick ONLY; later New/Tours remain independent'};
    const path=join(out,'product-return-menu.json');
    try{
      let s=await call({op:'status'});const returnLang=s.pause_menu.state.language;assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play);
      const before={epoch:s.pause_menu.scene_epoch,progress:s.progress,walker:[s.game.walker.x,s.game.walker.y],dressed:dressed(s,'before Return Menu'),character_chosen:s.start_screen.character.chosen,character_raw:stored(characterPath(profile)),completed:s.save.completed,manual_sha256:manualSnapshot(profile)};
      assert(Object.keys(before.manual_sha256).length>0,'Return Menu requires the existing genuine manual save');r.before=before;
      const auto=stored(autoPath(profile));r.auto_existed_before=auto!==null;
      s=await call({op:'pause_menu',action:'toggle'});assert(s.pause_menu.state.open&&s.game.paused);
      for(let i=0;i<9&&s.pause_menu.state.selected!==8;i++)s=await call({op:'pause_menu',action:'down'});
      assert.equal(s.pause_menu.state.selected,8);const heldGame=structuredClone(s.game);
      s=await call({op:'pause_menu',action:'activate'});
      assert.equal(s.pause_menu.state.notice,'ConfirmReturn');assert(!s.pause_menu.loading&&!s.start_screen.open);
      assert.deepEqual(s.game,heldGame);assert.deepEqual(s.progress,before.progress);assert.equal(s.pause_menu.scene_epoch,before.epoch);
      assert.equal(stored(autoPath(profile)),auto,'first Return press wrote auto');assert.deepEqual(manualSnapshot(profile),before.manual_sha256);
      r.confirmation={notice:s.pause_menu.state.notice,selected:s.pause_menu.state.selected};
      s=await call({op:'pause_menu',action:'activate'});const until=Date.now()+90000;
      while(!s.start_screen.open){
        assert(s.pause_menu.loading,'confirmed Return failed: '+JSON.stringify(s.pause_menu));
        assert.deepEqual(s.game,heldGame);assert.deepEqual(s.progress,before.progress);assert.equal(s.pause_menu.scene_epoch,before.epoch);
        assert(Date.now()<until,'Return Menu worker timeout');await sleep(50);s=await call({op:'status'});
      }
      s=await held('return-menu-held');const autoSaved=stored(autoPath(profile));assert(autoSaved!==null,'Return removed its auto');
      const saved=JSON.parse(autoSaved);assert.equal(saved.v,2);assert.equal(saved.car,null,'ordinary Foot auto became an owned-car save');
      for(const field of ['clock','money','health','season'])assert.equal(saved[field],before.progress[field],'Return captured stale '+field);
      assert.equal(s.start_screen.saved,'found');assert(s.start_screen.resuming&&s.start_screen.selected==='go');
      assert.equal(s.start_screen.screen.card[0],LABELS[returnLang].saved);assert(s.save.completed>before.completed,'Return did not finish its actual save worker');
      assert.equal(s.pause_menu.scene_epoch,before.epoch+1);assert.equal(s.physics.scene,null,'held menu retained the old Rapier Scene');assert.equal(s.player_vehicle.id,null);assert(!s.game.driving&&!s.game.boarding.play);
      assert.deepEqual(manualSnapshot(profile),before.manual_sha256);
      const wanted=s.start_screen.character.wanted;assert(wanted in SELF_OUTFIT);
      const expectedDressed={body:wanted,outfit:SELF_OUTFIT[wanted]};
      assert.equal(s.start_screen.character.chosen,before.character_chosen,'Return changed the Source Character preference');assert.equal(stored(characterPath(profile)),before.character_raw);
      if(before.character_chosen!==null)assert.deepEqual(expectedDressed,before.dressed,'stored Character changed on Return');
      r.character_policy={chosen:before.character_chosen,before:before.dressed,expected_from_held:expectedDressed,random_fresh_draw_allowed:before.character_chosen===null};
      r.held={epoch:s.pause_menu.scene_epoch,saved:s.start_screen.saved,resuming:s.start_screen.resuming,character:s.start_screen.character,completed:s.save.completed,auto_sha256:createHash('sha256').update(autoSaved).digest('hex'),source:{lat:saved.lat,lon:saved.lon,clock:saved.clock,money:saved.money,health:saved.health,season:saved.season},capture_samples:(await shot('start-screen-return-menu-held')).capture_samples??null};
      assert.equal(stored(autoPath(profile)),autoSaved,'held menu rewrote its successful auto');
      s=await act('activate');assert.equal(s.start_screen.phase,'starting');assert(s.start_screen.pending?.resume);
      s=await live('returned-continued');assert(!s.game.paused&&!s.game.driving&&!s.game.boarding.play);
      assert.equal(s.pause_menu.scene_epoch,before.epoch+2);assert.equal(s.physics.epoch,before.epoch+2);
      for(const field of ['clock','money','health','season'])assert.equal(s.progress[field],saved[field],'Return Continue changed saved '+field);
      assert(near([s.game.walker.x,s.game.walker.y],before.walker,.001),'Return Continue changed saved geography');
      assert(s.start_screen.character.settled&&!s.start_screen.character.error&&s.detailed_avatar.gpu_ready);
      assert.equal(s.start_screen.character.chosen,before.character_chosen);assert.equal(stored(characterPath(profile)),before.character_raw);assert.deepEqual(dressed(s,'Return Continue'),expectedDressed);assert.deepEqual(manualSnapshot(profile),before.manual_sha256);
      r.continued={epoch:s.physics.epoch,walker:[s.game.walker.x,s.game.walker.y],progress:s.progress,dressed:dressed(s,'Return Continue'),actual_step:await afterLive('returned-continued',s)};
      s=await call({op:'status'});assert.equal(s.physics.epoch,r.continued.epoch);assert.equal(s.physics.scene.steps,r.continued.actual_step.sequence);
      for(const field of ['money','health','season'])assert.equal(s.progress[field],saved[field]);
      const wrapped=((saved.clock+1/60)%604800+604800)%604800;assert(Math.abs(s.progress.clock-wrapped)<1e-5,'Return Continue did not complete exactly one Source clock tick');
      assert(near([s.game.walker.x,s.game.walker.y],before.walker,.001));assert.deepEqual(dressed(s,'Return first tick'),expectedDressed);assert.equal(stored(characterPath(profile)),before.character_raw);
      assert.deepEqual(manualSnapshot(profile),before.manual_sha256);r.complete=true;
    }catch(error){r.error=error.stack;throw error;}
    finally{try{writeFileSync(path,JSON.stringify(r,null,2)+'\n');}catch(error){if(!r.error)throw error;console.error('secondary Return receipt error: '+error.message);}}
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
        return {s: await onScreen(label), shown};
      }
      assert(Date.now() < until, `${label}: portraits timeout ${JSON.stringify(p)}`);
      await sleep(50);
    }
  }
  // Uploaded is not visible: the pass that presents this window (the Source
  // HDR display pass, or the legacy HUD pass) must keep SUBMITTING the poster,
  // through a pipeline for its own attachment format, never refused.
  async function onScreen(label) {
    let s = await call({op: 'status'});
    const first = s.start_screen.portraits;
    assert(first.output === 'source' || first.output === 'hud', `${label}: output ${first.output}`);
    const key = first.output === 'source' ? 'drawn_source' : 'drawn_hud';
    const until = Date.now() + 15000;
    for (;;) {
      const p = s.start_screen.portraits, r = p.renderer;
      assert(s.start_screen.screen.picker, `${label}: picker closed`);
      assert.equal(r.refused_format, 0, `${label}: portraits refused by an output format`);
      assert(r.pipelines >= 2 && r.pipelines <= 3, `${label}: portrait pipelines ${r.pipelines}`);
      if (r[key] >= first.renderer[key] + 3) {
        if (p.output === 'source') {
          assert(['Bgra8Unorm', 'Rgba8Unorm'].includes(r.last_format), `${label}: Source output ${r.last_format}`);
        }
        return s;
      }
      assert(Date.now() < until, `${label}: portraits uploaded but not drawn on the ${p.output} pass ${JSON.stringify(r)}`);
      await sleep(50);
      s = await call({op: 'status'});
    }
  }

  // Full-product first run: ordinary Source Start with no auto save. Reuse
  // the same screen/actions/readiness and real exit auto writer below.
  if(freshFirst){
    assert(!existsSync(autoPath(profile)),'first product launch requires an absent auto slot');
    await start(['--start-screen','on']);let s=await held('first-start-held');
    assert.equal(s.start_screen.saved,'none');assert(!s.start_screen.resuming);assert.equal(s.start_screen.screen.page,'home');assert.equal(s.start_screen.selected,'fresh');
    s=await roam(s);
    const firstPlace=initialStartPlace(s,linkedPoint);
    receipt.first_start={place:firstPlace,saved:s.start_screen.saved,clock:s.progress.clock,capture:(await shot('start-screen-first-run')).capture_samples??null};
    s=await pressGo(s);assert.equal(s.start_screen.phase,'starting');assert(!s.start_screen.pending?.resume);s=await live('first-started');
    receipt.first_start.dressed=dressed(s,'first product start');
    if(afterLive)receipt.first_start.actual_step=await afterLive('first-started',s);
    if(returnMenu&&returnMenuAt==='first-started')await verifyReturnMenu('first-started');
    exited=await call({op:'status'});await stop();
    if(firstStartOnly){receipt.first_start_only=true;receipt.scope='actual first Start only; Continue/New not exercised by this short run';return receipt;}
  }
  assert(existsSync(autoPath(profile)), 'the exit save wrote no Source auto slot');
  const autoBefore = readFileSync(autoPath(profile), 'utf8');
  // 1. Continue.
  await start(['--start-screen', 'on']);
  let s = await held('continue-held');
  const lang = s.pause_menu.state.language, L = LABELS[lang];
  let t = s.start_screen;
  assert.equal(t.saved, 'found');
  assert(t.resuming && t.selected === 'go');
  assert.equal(t.screen.card[0], L.saved);
  assert.equal(t.screen.page, 'home');
  assert.equal(t.screen.items[0].value, L.go);
  assert.equal(t.screen.items[1].label, L.roam);
  assert(!t.screen.items.some(i => i.item === 'season'), 'game rows show while resuming');
  assert(s.restoring, 'the fresh startup scene published under the start screen');
  // The clock and Game stay held: fixed steps and the test pause change nothing.
  const frozen = {clock: s.progress.clock, elapsed: s.game.elapsed};
  for (let i = 0; i < 10; i++) {
    try { await call({op: 'step', dt: 1 / 60}); }
    catch (error) { assert.match(error.message, /^saved game is restoring$/); }
  }
  // The transport rejects error responses; assert the actual held-scene
  // refusal instead of expecting that rejection as a successful status.
  await assert.rejects(call({op: 'pause', value: false}), /start screen|saved game is restoring/);
  s = await call({op: 'status'});
  assert.deepEqual({clock: s.progress.clock, elapsed: s.game.elapsed}, frozen, 'start screen advanced the clock');
  assert(s.game.paused);
  // Language: the same Source toggle as the pause menu; every label follows.
  const other = lang === 'en' ? 'cs' : 'en';
  s = pointerInput?await ui.shortcut('start','KeyL'):await act('language');
  assert.equal(s.pause_menu.state.language, other);
  assert.equal(s.start_screen.screen.items[0].value, LABELS[other].go);
  assert.equal(s.start_screen.screen.card[0], LABELS[other].saved);
  s = await act('language');
  assert.equal(s.pause_menu.state.language, lang);
  assert(s.start_screen.screen.items.some(i => i.item === 'graphics' && !i.editable), 'graphics gate missing');
  // Free roam has the choices of a new game. Back leads home, to Continue.
  s = await roam(s);
  assert.equal(s.start_screen.screen.items[0].value, L.start);
  for (const item of ['place', 'season', 'time', 'weather', 'view', 'character'])
    assert(s.start_screen.screen.items.some(i => i.item === item && i.editable), `${item} is not live`);
  // New game restores this launch's Source choice: link when supplied, random otherwise.
  receipt.launch_place=initialStartPlace(s,linkedPoint);
  receipt.random_street=receipt.launch_place.random;
  s = await act('back');
  assert(s.start_screen.resuming && s.start_screen.selected === 'fresh');
  assert.equal(s.start_screen.screen.page, 'home');
  // Character: the Source picker over the start screen. The pick is for the
  // player, so Continue wears it too.
  const previousDressed = s.start_screen.character.dressed;
  const target = continueCharacter ?? (s.start_screen.character.dressed === 'male-adult-04' ? 'female-adult-08' : 'male-adult-04');
  const storedBefore = stored(characterPath(profile));
  s = await roam(s);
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
  // Esc/B closes it without a change, and without leaving the page.
  s = await act('down');
  s = await act('back');
  assert(!s.start_screen.screen.picker && s.start_screen.screen.page === 'free_roam');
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
    output: p.output, pipelines: p.renderer.pipelines, drawn_hud: p.renderer.drawn_hud,
    drawn_source: p.renderer.drawn_source, last_format: p.renderer.last_format,
    max_frame_upload_bytes: p.invoice.max_frame_upload_bytes,
    capture_samples: (await shot('start-screen-picker')).capture_samples ?? null};
  const pointerTile=s.start_screen.screen.picker.tiles.findIndex(t=>t.id===target);
  s = pointerInput?await ui.portrait(pointerTile):await act('activate');
  assert.equal(s.start_screen.screen.picker.tiles.find(t => t.checked)?.id, target, 'first activation picks');
  s = pointerInput?await ui.portrait(pointerTile):await act('activate');
  assert(!s.start_screen.screen.picker, 'second activation takes it');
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
  // Dressed in the colourway Source gives the player for this body (non-zero
  // for both bodies used here, so the old outfit-0 preparation fails).
  dressed(s, 'picker install');
  receipt.character = {target, requested_target:continueCharacter, previous_dressed:previousDressed, actual_body_change:previousDressed!==target, cpu_bytes: s.detailed_avatar.cpu_bytes, texture_gpu_bytes: s.detailed_avatar.texture_gpu_bytes, swaps: s.start_screen.character.swaps,
    outfit: s.detailed_avatar.outfit, source_outfit: SELF_OUTFIT[target]};
  s = await act('back');
  assert(s.start_screen.resuming);
  s = await select(s, 'go');
  receipt.continue_capture = (await shot('start-screen-continue')).capture_samples ?? null;
  assert.equal(readFileSync(autoPath(profile), 'utf8'), autoBefore, 'the held start screen wrote the auto slot');
  s = await pressGo(s);
  assert.equal(s.start_screen.phase, 'starting');
  assert(s.start_screen.pending?.resume);
  s = await live('continued');
  assert(!s.game.paused, 'continued game stayed paused');
  assert(Math.hypot(s.game.walker.x - exited.game.walker.x, s.game.walker.y - exited.game.walker.y) < .001,
    'Continue changed the saved geographic position');
  for (const field of ['clock', 'money', 'health', 'season'])
    assert.equal(s.progress[field], exited.progress[field], `Continue ${field}`);
  assert.equal(s.detailed_avatar.body, target, 'the continued game is not in the chosen body');
  dressed(s, 'continue');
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
  if(afterLive)receipt.continued.actual_step=await afterLive('continued',s);
  if(returnMenu&&returnMenuAt==='continued')await verifyReturnMenu('continued');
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
  s = await roam(s);
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'character').value, LOOKS[target][lang]);
  // Random: someone new each game, the key removed (Source removeItem).
  s = await select(s, 'character');
  s = await act('left');
  assert.equal(s.start_screen.character.chosen, null);
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'character').value, PICKER[lang].random);
  assert.equal(stored(characterPath(profile)), null, 'Random kept a stored character');
  // Place (startscreen.ts / startmap.ts pickStart): the map over the held
  // screen; Esc changes nothing; then a spot picked with the same keys a
  // keyboard or controller sends, named from the real map, and the held,
  // unpublished startup re-aimed there before the press.
  const launchPlace=initialStartPlace(s,linkedPoint),random=launchPlace.random;
  async function map(state, label) {
    const until = Date.now() + 30000;
    for (;;) {
      const s = await call({op: 'status'});
      const p = s.start_screen.place;
      assert(s.start_screen.holds && s.game.paused, `${label}: the start screen lost the pause`);
      assert.equal(p.error, null, `${label}: ${p.error}`);
      if (p.map === state && (state !== 'open' || s.navigation_map.active)) return s;
      assert(Date.now() < until, `${label}: map ${JSON.stringify(p)}`);
      await sleep(50);
    }
  }
  let picked={point:[...launchPlace.point],name:launchPlace.kind};
  if(!coreNew){
  s = await select(s, 'place');
  if(focusWindow)s=await startScreenFocus(s,{call,focusWindow});
  s = await act('activate');
  s = await map('open', 'map-open');
  assert(s.navigation_map.render?.visible !== false, 'the start map picture is not drawn');
  assert.equal(s.satnav.goal ?? null, null, 'the start map set a satnav goal');
  s = await act('back');
  s = await map('closed', 'map-esc');
  assert(!s.navigation_map.active, 'Esc left the map open');
  assert.equal(s.start_screen.place.place, launchPlace.kind, 'Esc changed the place');
  assert(near(s.start_screen.place.held,launchPlace.point,1e-6),'Esc moved the actual held launch point');
  assert.equal(s.start_screen.place.retargets, 0, 'Esc moved the held start');
  if(focusWindow)s=await startScreenFocus(s,{call,focusWindow});
  s = await act('activate');
  s = await map('open', 'map-reopen');
  for (let i = 0; i < 3; i++) {
    s = await call({op: 'map', action: 'zoom_in'});
    assert(!s.error, s.error);
  }
  // Three steps north stay on the route's small map from either of its starts;
  // the pick follows the middle of the map (Enter would pick it too).
  for (let i = 0; i < 3; i++) s = await act('up');
  {
    const until = Date.now() + 45000;
    while (!s.start_screen.place.map_view?.selected || s.start_screen.place.map_view.pending) {
      assert(Date.now() < until, `pick name readiness ${JSON.stringify(s.start_screen.place)}`);
      assert.notEqual(s.start_screen.place.map_view?.note, 'outside', 'the pick fell outside Prague');
      await sleep(50);
      s = await call({op: 'status'});
    }
  }
  picked = s.start_screen.place.map_view.selected;
  if(linkedPoint)assert.notDeepEqual(picked.point,launchPlace.point,'the map pick retained the linked launch point');
  else assert(!near(picked.point, random.at, 450), 'the pick did not leave the random street');
  receipt.map_capture = (await shot('start-screen-map')).capture_samples ?? null;
  s = await act('activate'); // Source "Start here"
  s = await map('closed', 'map-start-here');
  assert(!s.navigation_map.active && (s.satnav.goal ?? null) === null, 'Start here used the satnav');
  assert.equal(s.start_screen.place.place, 'map');
  assert.equal(s.start_screen.place.spot.name, picked.name);
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'place').value, picked.name);
  {
    const until = Date.now() + 10000;
    while (!near(s.start_screen.place.held, picked.point, 1e-6)) {
      assert(Date.now() < until, `the held start did not move: ${JSON.stringify(s.start_screen.place)}`);
      await sleep(50);
      s = await call({op: 'status'});
    }
  }
  assert(s.start_screen.place.settled && s.start_screen.place.retargets === 1);
  assert(s.restoring && s.start_screen.holds, 'the re-aimed start published under the screen');
  }
  s = await select(s, 'time');
  for (let i = 0; i < 4; i++) s = await act('right');
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'time').value, L.night);
  s = await select(s, 'weather');
  s = await act('right');
  assert.equal(s.start_screen.screen.items.find(i => i.item === 'weather').value, L.cloudy);
  s = await select(s, 'view');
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
  receipt.new_game_dressed = dressed(s, 'new game (Random)');
  // The game began at the picked spot (Source standAtStart: the nearest
  // street's kerb, on actual loaded ground), not at the random street.
  {
    const at = [s.game.walker.x, s.game.walker.y];
    assert(near(at, picked.point, 200), `walker ${at} is not at the picked spot ${picked.point}`);
    assert.equal(s.start_screen.place.place,coreNew?launchPlace.kind:'map');assert.equal(s.start_screen.place.retargets,coreNew?0:1);
    assert.equal(s.start_screen.place.held,null,'published start retained its temporary cold owner');
    if(coreNew){assert.equal(s.start_screen.place.moved_to,null);assert.equal(s.start_screen.place.spot,null);}
    else assert(near(s.start_screen.place.moved_to,picked.point,1e-6)&&near(s.start_screen.place.spot.point,picked.point,1e-6),'published Source map choice differs from the actual retarget');
    if(!linkedPoint)assert(!near(at, random.at, 250), 'the new game began at the random street');
    assert(s.ground_ready, 'no actual ground under the start');
    receipt.place = {launch:launchPlace,random: random.name, spot: picked.name, spot_point: picked.point, walker: at,
      from_spot: Math.hypot(at[0] - picked.point[0], at[1] - picked.point[1])};
  }
  receipt.new_game = {seconds, weather: s.progress.weather.kind, view: s.game.view,
    capture_samples: (await shot('start-screen-new-game-overhead')).capture_samples ?? null};
  if(afterLive)receipt.new_game.actual_step=await afterLive('new-game',s);
  if(liveNew){
    // The original three scenes and Night receipt above remain untouched.
    // Source Settings New removes ONLYauto, then the actual live App opens
    // its fresh held start; repeat the same ordinary map gesture, not a pose.
    const manuals=()=>manualSnapshot(profile);
    const manualBefore=manuals();s=await call({op:'status'});
    const before={epoch:s.pause_menu.scene_epoch,game:s.game,progress:s.progress},auto=stored(autoPath(profile));
    assert(auto!==null,'the original Continue auto must exist before live New');
    s=await call({op:'pause_menu',action:'toggle'});assert(s.pause_menu.state.open&&s.game.paused);
    for(let i=0;i<8&&s.pause_menu.state.selected!==7;i++)s=await call({op:'pause_menu',action:'down'});
    assert.equal(s.pause_menu.state.selected,7);
    const heldGame=structuredClone(s.game);
    s=await call({op:'pause_menu',action:'activate'});
    assert.equal(s.pause_menu.state.notice,'ConfirmNew');assert(!s.pause_menu.loading&&!s.start_screen.open);
    assert.deepEqual(s.game,heldGame);assert.deepEqual(s.progress,before.progress);assert.equal(s.pause_menu.scene_epoch,before.epoch);
    assert.equal(stored(autoPath(profile)),auto,'first press removed auto');assert.deepEqual(manuals(),manualBefore);
    const confirmation={notice:s.pause_menu.state.notice,selected:s.pause_menu.state.selected};
    s=await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+90000;
    while(!s.start_screen.open){
      assert(s.pause_menu.loading,'confirmed live New failed before start screen: '+JSON.stringify(s.pause_menu));
      assert.deepEqual(s.game,heldGame);assert.deepEqual(s.progress,before.progress);assert.equal(s.pause_menu.scene_epoch,before.epoch);
      assert(Date.now()<until,'live New worker timeout');await sleep(50);s=await call({op:'status'});
    }
    s=await held('live-new-held');assert.equal(s.start_screen.saved,'none');assert(!s.start_screen.resuming);
    assert.equal(s.pause_menu.scene_epoch,before.epoch+1);assert(!s.game.driving&&!s.game.boarding.play);
    assert.equal(s.physics.scene,null,'fresh held start retained the old Rapier Scene');assert.equal(s.player_vehicle.id,null);
    assert.equal(stored(autoPath(profile)),null,'confirmed New did not clear auto');assert.deepEqual(manuals(),manualBefore);
    s=await roam(s);const freshPlace=initialStartPlace(s,linkedPoint);
    if(!coreNew){
    s=await select(s,'place');if(focusWindow)s=await startScreenFocus(s,{call,focusWindow});
    await act('activate');s=await map('open','live-new-map');
    for(let i=0;i<3;i++)s=await call({op:'map',action:'zoom_in'});
    for(let i=0;i<3;i++)s=await act('up');
    const named=Date.now()+45000;
    while(!s.start_screen.place.map_view?.selected||s.start_screen.place.map_view.pending){
      assert.notEqual(s.start_screen.place.map_view?.note,'outside');assert(Date.now()<named,'live New repeated map name timeout');await sleep(50);s=await call({op:'status'});
    }
    assert.deepEqual(s.start_screen.place.map_view.selected.point,picked.point,'repeated ordinary map gesture changed the existing product point');
    await act('activate');s=await map('closed','live-new-map-start-here');
    }
    s=await select(s,'time');s=await act('right');s=await act('right');
    assert.equal(s.start_screen.screen.items.find(i=>i.item==='time').value,lang==='cs'?'Poledne':'Midday');
    s=await select(s,'go');await act('activate');s=await live('live-new-day');
    assert.equal(s.pause_menu.scene_epoch,before.epoch+1);assert.equal(s.physics.epoch,before.epoch+1);
    assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play&&!s.player_vehicle.controlled);
    assert.equal(s.start_screen.place.held,null,'live New retained its temporary cold owner');
    if(coreNew){assert.equal(s.start_screen.place.place,'link');assert.equal(s.start_screen.place.retargets,0);assert.equal(s.start_screen.place.spot,null);assert.equal(s.start_screen.place.moved_to,null);assert(near([s.game.walker.x,s.game.walker.y],linkedPoint,200));}
    else assert(near(s.start_screen.place.moved_to,picked.point,1e-6)&&near(s.start_screen.place.spot.point,picked.point,1e-6));
    assert(Math.abs(((s.progress.clock%86400)+86400)%86400-46800)<5,'Source Midday begins at13:00');
    assert.equal(stored(autoPath(profile)),null,'unplayed fresh scene rewrote auto');assert.deepEqual(manuals(),manualBefore);
    receipt.live_new={confirmation,previous_epoch:before.epoch,epoch:s.physics.epoch,auto_cleared:true,manual_sha256:manualBefore,launch_place:freshPlace,spot_point:picked.point,dressed:dressed(s,'live New'),capture_samples:(await shot('start-screen-live-new-day')).capture_samples??null};
    receipt.live_new.actual_step=await afterLive('live-new-day',s);
    assert.deepEqual(manuals(),manualBefore,'the bounded Tours tail changed manuals');
  }
  await stop();
  return receipt;
}

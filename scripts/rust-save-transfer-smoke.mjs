// Source-format native transfer correctness. Root owns serialized GPU execution.
// Diagnostic explicit paths exercise the same adapters; no OS dialog/drop claim.
import assert from 'node:assert/strict';
import {pointer} from './rust-ui-pointer-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join, resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import {command as send} from './rust-control.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {checkIn} from './game-lock.mjs';

const root = resolve(import.meta.dirname, '..');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const hash = value => createHash('sha256').update(value).digest('hex');
const slotPath = (profile, slot) => join(profile, `kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
const phase = s => (s.save_transfer?.state ?? s.save_transfer)?.phase;
const transfer = s => s.save_transfer?.state ?? s.save_transfer;
async function within(promise, ms, message) {
  let timer;
  try { return await Promise.race([promise, new Promise((_, reject) => { timer = setTimeout(() => reject(Error(message)), ms); })]); }
  finally { clearTimeout(timer); }
}
function read(path, max) {
  const stat = statSync(path);
  assert(stat.isFile() && stat.size <= max, 'bounded regular input required');
  const bytes = readFileSync(path); assert(bytes.length <= max); return bytes;
}
function json(path, value) {
  const raw = JSON.stringify(value, null, 2);
  assert(Buffer.byteLength(raw) < 16 * 1024 * 1024, 'bounded evidence JSON');
  writeFileSync(path, raw);
}
export function deriveImport(seed) {
  assert.equal(seed.v, 2); assert.equal(seed.area, 'ujezd');
  assert.equal(seed.car, null); assert.equal(seed.clock, 43200);
  assert.equal(seed.heat, 0); assert.deepEqual(seed.weather, {kind: 'clear', fixed: true});
  const imported = structuredClone(seed);
  imported.native_transfer_probe = {text: '\ud800', note: 'Újezd - příliš žluťoučký', list: [1, null, {future: true}]};
  imported.jobs.transfer_probe = {text: '\udfff', untouched: 123};
  imported['\udfff'] = {opaque: 'kept'};
  const original = structuredClone(imported);
  delete original.native_transfer_probe; delete original.jobs.transfer_probe; delete original['\udfff'];
  assert.deepEqual(original, seed, 'import probe changed gameplay/source fields');
  return imported;
}
export async function selfTest() {
  const fixture = JSON.parse(read(join(root, 'rust/tests/fixtures/saves.json'), 4 * 1024 * 1024));
  const seed = JSON.parse(fixture.cases.find(c => c.name === 'v2-minimal').raw);
  seed.clock = 43200; seed.weather = {kind: 'clear', fixed: true};
  const before = JSON.stringify(seed), probe = deriveImport(seed), validator = await sourceValidator();
  assert.equal(JSON.stringify(seed), before);
  assert.deepEqual(validator.upgrade(JSON.parse(JSON.stringify(probe))), probe);
  assert.equal(probe.native_transfer_probe.text.charCodeAt(0), 0xd800);
  assert.equal(probe.jobs.transfer_probe.text.charCodeAt(0), 0xdfff);
  assert.throws(() => deriveImport({...seed, car: {type: 'hatch'}}));
  assert.throws(() => deriveImport({...seed, clock: 1}));
  assert.equal(phase({save_transfer: {state: {phase: 'Preview'}}}), 'Preview');
  assert.equal(phase({save_transfer: {phase: 'Closed'}}), 'Closed');
}

async function main() {
  const argv = process.argv.slice(2), option = name => argv.find(a => a.startsWith(`--${name}=`))?.slice(name.length + 3);
  assert(argv.every(a => /^--(?:seed-profile|seed-slot|binary|facade-cache)=/.test(a)), 'unsupported argument');
  assert(option('seed-profile'), '--seed-profile=DIR containing genuine noon foot save required');
  const seedProfile = resolve(root, option('seed-profile')), seedSlot = option('seed-slot') ?? 'hand:1';
  assert(/^hand:\d+$/.test(seedSlot));
  const seedBytes = read(slotPath(seedProfile, seedSlot), 1024 * 1024), seed = JSON.parse(seedBytes);
  const validator = await sourceValidator(), probe = deriveImport(seed);
  assert(validator.upgrade(structuredClone(seed)) && validator.upgrade(structuredClone(probe)));
  const index = JSON.parse(read(join(root, 'public/data/ujezd_now/index.json'), 4 * 1024 * 1024));
  const [west, south, east, north] = index.bbox_wgs84;
  const crs = `+proj=tmerc +lat_0=${(south + north) / 2} +lon_0=${(west + east) / 2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
  const local = data => proj4('EPSG:4326', crs, [data.lon, data.lat]);
  const startPosition = local(seed);
  assert(Math.hypot(startPosition[0] - 2.7, startPosition[1] + 184) < .003, 'supply known-safe actual spawn noon foot seed');
  const binary = resolve(root, option('binary') ?? `rust/target/release/sop-native${process.platform === 'win32' ? '.exe' : ''}`);
  const binaryHash = hash(read(binary, 512 * 1024 * 1024));
  const out = join(root, 'docs/evidence/rust-save-transfer-smoke', `${Date.now()}-${process.pid}`);
  assert(!existsSync(out)); mkdirSync(out, {recursive: true});
  const profile = join(out, 'profile'); mkdirSync(profile);
  writeFileSync(slotPath(profile, 'hand:1'), seedBytes, {flag: 'wx'});
  const inputPath = join(out, 'Source import - Újezd & 1.json'), foreignPath = join(out, 'other-area.json');
  const inputRaw = JSON.stringify(probe), foreignRaw = JSON.stringify({...probe, area: 'not-ujezd'});
  writeFileSync(inputPath, inputRaw, {flag: 'wx'}); writeFileSync(foreignPath, foreignRaw, {flag: 'wx'});
  const exportedPath = join(out, 'Source export - česká & 1.json');
  let active, last, deadline, aborted = false, passed = false, failure, manualSlot, importedSlot, baseProofSlot;
  let quitPreviewReceipt;
  const trace = [], captures = [];
  const signals = ['SIGINT', 'SIGTERM', 'SIGHUP'];
  const before = new Map(signals.map(s => [s, process.listeners(s)]));
  const lease = await checkIn('bench', 'Exclusive native manual-save transfer correctness (no timing/OS dialog)');
  for (const signal of signals) for (const listener of process.listeners(signal)) if (!before.get(signal).includes(listener)) process.removeListener(signal, listener);
  const interrupted = () => { aborted = true; if (active && !active.exited) active.child.kill();
    if (!deadline) { json(join(out, 'result.json'), {passed: false, error: 'Interrupted before device admission'}); lease.out(); process.exit(130); } };
  for (const signal of signals) process.on(signal, interrupted);
  function bounded() { assert(!aborted, 'interrupted'); assert(Date.now() < deadline, 'whole-smoke deadline'); assert(!active?.overflow, 'owned log cap'); }
  async function call(command) {
    bounded(); assert(active?.confirmed && !active.exited, 'only confirmed owned child may receive commands');
    const response = await send(command, active.port); if (response.game) last = response; return response;
  }
  async function attempt(command) {
    let response, rejected = false;
    try { response = await call(command); } catch { rejected = true; }
    // rust-control rejects application errors as well as transport failures.
    // A rejection is not proof: require an independently reachable, valid
    // status, then the caller proves generation/panel/profile preservation.
    const state = response?.game ? response : await call({op: 'status'});
    assert(state.game && state.save_transfer, 'fresh transfer status unavailable after attempted command');
    valid(state);
    return {response, rejected, state};
  }
  function valid(s) {
    bounded(); assert.equal(s.handling, 'physical');
    assert(s.ground_ready && !s.blocked && Number.isFinite(s.ground), 'actual foot support unavailable');
    assert(!s.camera_blocked && s.follow_camera?.error === null); assert.equal(s.presentation_error, null);
    assert(!s.tile_errors?.length); assert(!s.game.driving); return s;
  }
  function mark(label, s = last) {
    assert(trace.length < 48); trace.push({label, game: s.game, progress: s.progress, save: s.save,
      saved_games: s.saved_games, save_transfer: s.save_transfer, pause_menu: s.pause_menu});
  }
  const fixed = fixedStepper({call, validate: valid, fast: true}), step = fixed.step;
  async function wait(predicate, label, timeout = 15000) {
    const until = Date.now() + timeout;
    do { const s = await call({op: 'status'}); if (predicate(s)) return s; await sleep(20); } while (Date.now() < until);
    throw Error(`${label}: ${JSON.stringify(last?.save_transfer)}`);
  }
  async function ready(label) {
    const s = await wait(s => s.ready && s.graphics?.ready && !s.graphics.initializing && !s.restoring
      && s.ground_ready && !s.streaming.pending_jobs && s.streaming.coarse_ready === s.streaming.wanted
      && !s.save.busy, label, 90000); valid(s); mark(label, s); return s;
  }
  const profileFiles = () => Object.fromEntries(readdirSync(profile).sort().map(name => {
    const path = join(profile, name); assert(statSync(path).isFile(), 'unexpected profile subdirectory');
    return [name, hash(read(path, 16 * 1024 * 1024))];
  }));
  const manualFiles = () => Object.fromEntries(Object.entries(profileFiles())
    .filter(([name]) => name.startsWith(`kv-${Buffer.from('save:hand:').toString('hex')}`)));
  const stable = s => ({game: s.game, progress: s.progress, save: s.save, epoch: s.pause_menu.scene_epoch});
  function unchanged(s, frozen, files) {
    assert.deepEqual(stable(s), frozen, 'import/export advanced or replaced live game/progress/save session');
    assert.deepEqual(profileFiles(), files, 'refusal/preview/export changed profile');
    assert.equal(hash(read(inputPath, 1024 * 1024)), hash(inputRaw));
    assert.equal(hash(read(foreignPath, 1024 * 1024)), hash(foreignRaw));
  }
  async function shot(label) {
    const s = await call({op: 'capture', path: join(out, `${label}.png`)});
    valid(s); assert(read(join(out, `${label}.png`), 8 * 1024 * 1024).length > 1000);
    const metadata = JSON.parse(read(join(out, `${label}.json`), 8 * 1024 * 1024));
    assert.deepEqual(metadata.game, s.game);
    captures.push({label, language: s.pause_menu.state.language, phase: phase(s), save_transfer: s.save_transfer}); mark(label, s); return s;
  }
  async function openSaved() {
    let s = await call({op: 'status'});
    if (!s.pause_menu.state.open) s = await call({op: 'pause_menu', action: 'toggle'});
    assert(s.game.paused);
    for (let n = 0; n < 5 && s.pause_menu.state.selected !== 2; n++) s = await call({op: 'pause_menu', action: 'down'});
    assert.equal(s.pause_menu.state.selected, 2);
    await call({op: 'pause_menu', action: 'activate'});
    s = await wait(s => s.saved_games?.state.open && s.saved_games.operation === 'Idle', 'Saved Games catalog');
    assert(s.saved_games.state.entries <= 8); return s;
  }
  async function select(slot) {
    let s = await call({op: 'status'});
    for (let n = 0; n < s.saved_games.state.entries && s.saved_games.state.selected_slot !== slot; n++) s = await call({op: 'saved_games', action: 'down'});
    assert.equal(s.saved_games.state.selected_slot, slot, 'exact slot is missing from ordinary catalog'); return s;
  }
  async function manualSave() {
    const before = await wait(s => !s.save.busy, 'prior save'); await call({op: 'save'});
    const s = await wait(s => !s.save.busy && s.save.completed > before.save.completed, 'actual manual save');
    assert(/^hand:\d+$/.test(s.save.last_slot) && s.save.last_slot !== 'hand:1');
    const raw = read(slotPath(profile, s.save.last_slot), 16 * 1024 * 1024), data = JSON.parse(raw);
    assert(validator.upgrade(structuredClone(data)) && data.car === null); return {state: s, slot: s.save.last_slot, raw, data};
  }
  async function cancel() {
    if(argv.includes('--pointer-ui'))await pointer(call).shortcut('transfer','Escape');
    else await call({op: 'save_transfer', action: 'cancel'});
    const s = await wait(s => phase(s) === 'Closed' && !s.save_transfer.busy, 'cancel/close transfer');
    assert(s.saved_games.state.open && s.game.paused, 'overlay close lost parent pause'); return s;
  }
  async function rejectDuplicate(path) {
    const before = await call({op: 'status'}), generation = before.save_transfer.request_generation;
    assert(Number.isSafeInteger(generation));
    assert(['Reading', 'Preview'].includes(phase(before)), 'duplicate check requires retained accepted work');
    mark(before.save_transfer.busy ? 'worker-busy-before-duplicate' : 'retained-preview-before-duplicate', before);
    const {state, rejected} = await attempt({op: 'save_transfer', action: 'import', path});
    assert.equal(state.save_transfer.request_generation, generation, 'refused drop replaced accepted work');
    assert(['Reading', 'Preview'].includes(phase(state)), 'refused drop replaced retained panel');
    mark(rejected ? 'duplicate-promise-rejected-status-verified' : 'duplicate-status-preserved', state);
    return state;
  }
  try {
    await lease.take(); deadline = Date.now() + 360000;
    const reservation = createServer(); await new Promise((r, j) => { reservation.once('error', j); reservation.listen(0, '127.0.0.1', r); });
    const port = reservation.address().port; await new Promise((r, j) => reservation.close(e => e ? j(e) : r()));
    assert.equal(hash(read(binary, 512 * 1024 * 1024)), binaryHash, 'binary changed before spawn');
    const args = ['--stream', '--source-atmosphere', '--scripted', '--mute', '--test-render-hz', '5', '--diagnostics', 'basic',
      '--data', join(root, 'public/data/ujezd_now'), '--assets', join(root, 'public'), '--save-dir', profile, '--resume', 'hand:1',
      '--test-port', String(port), '--width', '960', '--height', '640', ...(option('facade-cache') ? ['--facade-cache', resolve(root, option('facade-cache'))] : [])];
    const child = spawn(binary, args, {cwd: root, windowsHide: true,
      env: {...process.env, NO_COLOR: '1', RUST_LOG: 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    const a = active = {child, port, args, confirmed: false, exited: false, log: '', logBytes: 0};
    a.done = new Promise(r => { child.on('error', error => { a.exited = true; r({error: String(error)}); }); child.on('exit', (code, signal) => { a.exited = true; r({code, signal}); }); });
    const append = bytes => { a.logBytes += bytes.length; if (a.logBytes > 4 * 1024 * 1024) { a.overflow = true; child.kill(); } else a.log += bytes; };
    child.stdout.on('data', append); child.stderr.on('data', append);
    a.timer = setTimeout(() => { a.timeout = true; child.kill(); }, 330000);
    const listening = Date.now() + 20000;
    while (Date.now() < listening) { bounded(); assert(!a.exited, a.log);
      if (a.log.replace(/\x1b\[[0-9;]*m/g, '').split('\n').some(line => line.includes('native test API listening') && line.includes(String(port)))) { a.confirmed = true; break; }
      await sleep(30);
    }
    assert(a.confirmed, 'owned dynamic API port not confirmed');
    let s = await ready('cold-noon-foot'); assert.equal(s.progress.clock, seed.clock);
    await shot('cold-third');
    const manual = await manualSave(); manualSlot = manual.slot; mark('actual-manual-save', manual.state);
    s = await openSaved();
    if (s.pause_menu.state.language !== 'en') {
      await call({op: 'saved_games', action: 'back'}); await call({op: 'pause_menu', action: 'language'}); s = await openSaved();
    }
    assert.equal(s.pause_menu.state.language, 'en');
    let frozen = structuredClone(stable(s)), files = profileFiles();
    await call({op: 'save_transfer', action: 'import', path: foreignPath});
    s = await wait(s => phase(s) === 'Result' && !s.save_transfer.busy, 'foreign-area refusal');
    assert.equal(transfer(s).error, 'OtherArea'); unchanged(s, frozen, files); mark('foreign-area-refused', s); await cancel();
    await call({op: 'save_transfer', action: 'import', path: inputPath});
    s = await rejectDuplicate(inputPath); unchanged(s, frozen, files); mark('pending-work-refuses-duplicate', s);
    s = await wait(s => phase(s) === 'Preview' && !s.save_transfer.busy, 'English import preview');
    unchanged(s, frozen, files); await shot('import-preview-en');
    s = await step({throttle: 1}, 120); unchanged(s, frozen, files); mark('preview-pause-frozen', s); s = await cancel(); unchanged(s, frozen, files);
    await call({op: 'saved_games', action: 'back'});
    s = await call({op: 'pause_menu', action: 'language'}); assert.equal(s.pause_menu.state.language, 'cs');
    assert.equal(read(join(profile, 'kv-6c616e67.json'), 128).toString(), 'cs');
    s = await openSaved(); frozen = structuredClone(stable(s)); files = profileFiles();
    await call({op: 'save_transfer', action: 'import', path: inputPath});
    s = await wait(s => phase(s) === 'Preview' && !s.save_transfer.busy, 'Czech import preview');
    unchanged(s, frozen, files); await shot('import-preview-cs');
    if(argv.includes('--pointer-ui'))await pointer(call).shortcut('transfer','Enter');
    else await call({op: 'save_transfer', action: 'confirm'});
    s = await wait(s => phase(s) === 'Result' && !s.save_transfer.busy, 'confirmed manual import');
    assert(transfer(s).imported && transfer(s).error === null); importedSlot = s.save_transfer.last_imported_slot;
    assert(/^hand:\d+$/.test(importedSlot) && importedSlot !== 'hand:1' && importedSlot !== manualSlot);
    const importedRaw = read(slotPath(profile, importedSlot), 16 * 1024 * 1024), imported = JSON.parse(importedRaw);
    assert.deepEqual(imported, probe); assert(validator.upgrade(structuredClone(imported)));
    const newFiles = profileFiles(), importedName = slotPath(profile, importedSlot).slice(profile.length + 1);
    assert.deepEqual(Object.keys(newFiles).filter(name => !(name in files)), [importedName]);
    for (const [name, digest] of Object.entries(files)) assert.equal(newFiles[name], digest, 'import changed original slot/auto/preference');
    assert.deepEqual(stable(s), frozen); mark('exact-new-manual-no-live-mutation', s); await shot('imported-manual-cs'); await cancel();
    await call({op: 'saved_games', action: 'refresh'});
    await wait(s => s.saved_games.operation === 'Idle', 'import catalog refresh'); await select(importedSlot);
    await call({op: 'save_transfer', action: 'export', path: exportedPath});
    s = await wait(s => phase(s) === 'Result' && !s.save_transfer.busy, 'selected export');
    assert(transfer(s).exported && transfer(s).error === null);
    assert.deepEqual(read(exportedPath, 16 * 1024 * 1024), importedRaw); assert(validator.upgrade(JSON.parse(read(exportedPath, 16 * 1024 * 1024))));
    unchanged(s, frozen, newFiles); await shot('selected-export-cs'); await cancel();
    await call({op: 'save_transfer', action: 'export', path: exportedPath});
    s = await wait(s => phase(s) === 'Result' && !s.save_transfer.busy, 'no-overwrite refusal');
    assert.equal(transfer(s).error, 'AlreadyExists'); assert(!transfer(s).exported);
    assert.deepEqual(read(exportedPath, 16 * 1024 * 1024), importedRaw); unchanged(s, frozen, newFiles); mark('export-existing-file-refused', s); await cancel();
    // A real capture proves import did not replace the current lossless base.
    await call({op: 'saved_games', action: 'back'});
    const baseProof = await manualSave(); baseProofSlot = baseProof.slot;
    assert(!('native_transfer_probe' in baseProof.data) && !('transfer_probe' in baseProof.data.jobs));
    mark('current-baseline-kept-until-load', baseProof.state);
    await openSaved(); await select(importedSlot);
    const epoch = last.pause_menu.scene_epoch;
    s = await call({op: 'saved_games', action: 'activate'}); assert(s.saved_games.state.confirming && !s.restoring);
    await call({op: 'saved_games', action: 'activate'}); s = await ready('ordinary-imported-slot-loaded');
    assert.equal(s.pause_menu.scene_epoch, epoch + 1); assert.equal(s.progress.clock, probe.clock);
    assert.equal(s.progress.money, probe.money); assert.equal(s.progress.health, probe.health);
    assert(Math.hypot(s.game.walker.x - startPosition[0], s.game.walker.y - startPosition[1]) < .003);
    assert.equal(s.game.walker.h, Math.PI / 2, 'source foot resume heading rule');
    assert.deepEqual(read(slotPath(profile, 'auto'), 16 * 1024 * 1024), importedRaw, 'ordinary Load changed exact imported source auto');
    assert.deepEqual(read(slotPath(profile, importedSlot), 16 * 1024 * 1024), importedRaw);
    assert.equal(read(join(profile, 'kv-6c616e67.json'), 128).toString(), 'cs'); await shot('loaded-foot-third');
    assert.equal(hash(read(slotPath(seedProfile, seedSlot), 1024 * 1024)), hash(seedBytes), 'external source seed mutated');
    // Quit must retire an uncommitted preview before its normal final save,
    // without confirming/importing it or cancelling an active write unsafely.
    await openSaved();
    const manualsBeforeQuit = manualFiles(), exportBeforeQuit = hash(read(exportedPath, 16 * 1024 * 1024));
    await call({op: 'save_transfer', action: 'import', path: inputPath});
    s = await wait(s => phase(s) === 'Preview' && !s.save_transfer.busy, 'unconfirmed preview before ordinary quit');
    assert(s.game.paused && s.saved_games.state.open && !s.save.busy);
    assert.deepEqual(manualFiles(), manualsBeforeQuit);
    quitPreviewReceipt = {manual_files: manualsBeforeQuit, export_sha256: exportBeforeQuit,
      request_generation: s.save_transfer.request_generation, confirmed: false};
    mark('ordinary-quit-with-uncommitted-preview', s);
    await call({op: 'shutdown'}); const exit = await within(a.done, 20000, 'clean shutdown timed out');
    assert.equal(exit.code, 0, a.log); assert(!a.timeout && !/panicked|uncaptured GPU error/i.test(a.log)); clearTimeout(a.timer);
    assert.deepEqual(manualFiles(), manualsBeforeQuit, 'quit confirmed/replaced/deleted an uncommitted manual import');
    assert.equal(hash(read(exportedPath, 16 * 1024 * 1024)), exportBeforeQuit, 'quit changed the existing export');
    const finalAuto = JSON.parse(read(slotPath(profile, 'auto'), 16 * 1024 * 1024));
    assert.equal(finalAuto.v, 2); assert(validator.upgrade(structuredClone(finalAuto)), 'normal final autosave is not source-valid');
    Object.assign(quitPreviewReceipt, {clean_exit_code: exit.code, manual_files_unchanged: true,
      export_unchanged: true, final_auto_source_valid: true});
    passed = true;
  } catch (error) { failure = String(error.stack ?? error); throw error; }
  finally {
    if (active && !active.exited) {
      if (active.confirmed) try { await send({op: 'shutdown'}, active.port); } catch {}
      await within(active.done, 3000, 'cleanup wait').catch(() => {});
      if (!active.exited) { active.child.kill(); await within(active.done, 3000, 'owned child did not retire after kill').catch(() => {}); }
    }
    if (active) { clearTimeout(active.timer); writeFileSync(join(out, 'native.log'), active.log); }
    json(join(out, 'last.json'), {trace, last});
    json(join(out, 'result.json'), {passed, failure, correctness_only: true, performance_qualified: false,
      os_drop_checked: false, os_save_as_checked: false, diagnostic_selected_paths: true, audio_output_checked: false,
      binary_sha256: binaryHash, source_validator_sha256: validator.sha256, source_seed_sha256: hash(seedBytes),
      manual_slot: manualSlot, imported_slot: importedSlot, baseline_proof_slot: baseProofSlot,
      quit_preview: quitPreviewReceipt,
      input_sha256: hash(inputRaw), fixed_steps: fixed.stats, pid: active?.child.pid, args: active?.args,
      child_exited: active?.exited, captures, trace});
    for (const signal of signals) process.removeListener(signal, interrupted);
    if (!active || active.exited) lease.out();
  }
  console.log(`Passed explicit Source save transfer adapter/panel scenario: ${out}`);
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  (process.argv.includes('--self-test') ? selfTest() : main()).catch(error => { console.error(error); process.exitCode = 1; });
}

// Parameterized run-r165b/freeze-r165b/run-r161-cases recipes. No game/observer implementation here.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawn, spawnSync, execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';

export const MIN_FREE = 25 * 1024 ** 3;
export const frozenProfile = (mode, practical) => ({correctnessOnly: mode === 'native' && practical, optLevel: mode === 'native' && practical ? 1 : 3});
const json = p => JSON.parse(fs.readFileSync(p, 'utf8'));
const sha = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
const hash = p => sha(fs.readFileSync(p));
const write = (p, value) => fs.writeFileSync(p, JSON.stringify(value, null, 2) + '\n', {flag: 'wx'});
const utc = () => new Date().toISOString();
const protectedDocs = new Set(['plans/README.md', 'plans/042-rust-engine-port.md', 'docs/rust-engine-architecture.md']);
export const runtimeCommitted = (changed, untracked) => [...changed, ...untracked].every(name => protectedDocs.has(name));
const git = (cwd, ...args) => execFileSync('git', ['-C', cwd, ...args], {encoding: 'utf8', maxBuffer: 32 * 1024 ** 2}).trim();
const inside = (root, p) => {const r = path.relative(root, p); return r === '' || (!path.isAbsolute(r) && r !== '..' && !r.startsWith('..' + path.sep));};
function under(root, p) {if (!inside(root, p)) throw Error('path outside declared root: ' + p); return p;}
function noLinks(root, p) {
  under(root, p);
  for (let at = p; inside(root, at); at = path.dirname(at)) {
    if (fs.existsSync(at) && fs.lstatSync(at).isSymbolicLink()) throw Error('fixture/reparse link: ' + at);
    if (at === root) break;
  }
}
export function freeBytes(p) {const s = fs.statfsSync(p, {bigint: true}); return Number(s.bavail * s.bsize);}
export function guardDisk(p, measure = freeBytes) {
  const bytes = measure(p);
  if (!Number.isSafeInteger(bytes) || bytes < MIN_FREE) throw Error(`disk guard: ${bytes} bytes free; require ${MIN_FREE} (25 GiB)`);
  return {bytes, GiB: bytes / 1024 ** 3};
}
export function sourceIdentity(source) {
  // Includes tracked user edits without modifying them, and content of nonignored untracked files.
  const status = git(source, 'status', '--porcelain=v1', '-z', '--untracked-files=all');
  const diff = execFileSync('git', ['-C', source, 'diff', 'HEAD', '--binary'], {maxBuffer: 64 * 1024 ** 2});
  const names = execFileSync('git', ['-C', source, 'ls-files', '--others', '--exclude-standard', '-z'], {encoding: 'utf8'}).split('\0').filter(Boolean).sort();
  const changed = execFileSync('git', ['-C', source, 'diff', 'HEAD', '--name-only', '-z'], {encoding: 'utf8'}).split('\0').filter(Boolean);
  const untracked = names.map(name => {const p = under(source, path.resolve(source, name)); noLinks(source, p); return [name, hash(p)];});
  return {commit: git(source, 'rev-parse', 'HEAD'), statusSha256: sha(status), diffSha256: sha(diff), untrackedSha256: sha(JSON.stringify(untracked)),
    runtimeCommitted: runtimeCommitted(changed, names), protectedDocumentation: [...new Set([...changed, ...names])].filter(name => protectedDocs.has(name)).map(name => ({name, sha256: fs.existsSync(path.join(source, name)) ? hash(path.join(source, name)) : null}))};
}
export function sourceFixtures(source) {
  // Only literal includes in production/unit modules; cfg/concat includes remain Cargo's responsibility.
  const missing = [], checked = new Set();
  const walk = dir => {
    for (const entry of fs.readdirSync(dir, {withFileTypes: true})) {
      const p = path.join(dir, entry.name);
      if (entry.isSymbolicLink()) throw Error('fixture link in source tree: ' + p);
      if (entry.isDirectory()) walk(p);
      else if (entry.name.endsWith('.rs')) {
        const text = fs.readFileSync(p, 'utf8');
        for (const match of text.matchAll(/include_(?:bytes|str)!\s*\(\s*"([^"\n]+)"\s*\)/g)) {
          const input = under(source, path.resolve(path.dirname(p), match[1]));
          noLinks(source, input); checked.add(input);
          if (!fs.existsSync(input)) missing.push({module: p, input});
        }
      }
    }
  };
  for (const entry of fs.readdirSync(path.join(source, 'rust/crates'), {withFileTypes: true})) {
    const dir = path.join(source, 'rust/crates', entry.name, 'src'); if (entry.isDirectory() && fs.existsSync(dir)) walk(dir);
  }
  // This scan intentionally does not interpret cfg, comments or raw strings. Findings
  // are setup warnings, never a reason to quarantine a target or refuse a build.
  return {checked: checked.size, warnings: missing, scope: 'literal include candidates; cfg/comment context not resolved'};
}
function equalSource(a, b) {return JSON.stringify(a) === JSON.stringify(b);}
export function buildStages(manifest, practical = false, jobs = 1, nativeTestUnoptimized = false) {
  if (![1, 2].includes(jobs)) throw Error('bounded jobs must be 1 or 2');
  const common = ['--manifest-path', manifest, '--release', '-j', String(jobs), '--locked', '--offline'];
  const features = ['--features', 'sop-native/rapier-physics,sop-world/landmark-assets'];
  const stage = (name, args, subtype) => ({name, args, scope: 'cpu-logic', subtype});
  return [
    stage('native-strict', ['clippy', '-p', 'sop-native', '--bin', 'sop-native', ...common, ...features, '--', '-D', 'warnings'], 'declarations'),
    stage('native-no-physics-strict', ['clippy', '-p', 'sop-native', '--bin', 'sop-native', ...common, '--no-default-features', '--', '-D', 'warnings'], 'declarations'),
    stage('wasm-strict', ['clippy', '-p', 'sop-web', '--target', 'wasm32-unknown-unknown', ...common, '--', '-D', 'warnings'], 'declarations'),
    stage('library-test-build', ['test', '-p', 'sop-core', '-p', 'sop-app', '-p', 'sop-world', '-p', 'sop-render', '-p', 'sop-physics', '--lib', ...common, '--features', 'sop-world/landmark-assets', '--no-run', '--message-format=json'], 'test-build'),
    stage('native-test-build', ['test', '-p', 'sop-native', '--bin', 'sop-native', ...common, ...features, ...(nativeTestUnoptimized ? ['--config', 'profile.release.package.sop-native.opt-level=0'] : []), '--no-run', '--message-format=json'], 'test-build'),
    stage('native-production', [practical ? 'rustc' : 'build', '-p', 'sop-native', '--bin', 'sop-native', ...common, ...features, '--message-format=json', ...(practical ? ['--', '-C', 'opt-level=1'] : [])], 'production-build'),
    stage('wasm-production', ['build', '-p', 'sop-web', '--target', 'wasm32-unknown-unknown', ...common, '--message-format=json'], 'production-build'),
  ];
}
export function artifacts(text) {
  return text.split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line)).filter(row => row.reason === 'compiler-artifact');
}
export function matchCase(lists, suffix) {
  const matches = lists.flatMap(x => x.tests.filter(t => t.endsWith('::' + suffix + ': test') || t === suffix + ': test').map(t => ({exe: x.exe, name: t.slice(0, -6)})));
  if (matches.length !== 1) throw Error(`case ${suffix}: expected unique actual test, got ${matches.length}`);
  return matches[0];
}
function envFor(root, target) {
  const env = {...process.env, CARGO_TARGET_DIR: target,
    SOP_NATIVE_PUBLIC: path.join(root, 'public'), SOP_NATIVE_PUBLIC_ROOT: path.join(root, 'public'),
    SOP_NATIVE_DATA: path.join(root, 'public/data/praha_now'),
    SOP_POLICE_ROUTE_DATA: path.join(root, 'public/data/ujezd_now'), SOP_TEST_UJEZD_DATA: path.join(root, 'public/data/ujezd_now')};
  // The manifest enables only the native leaf. A global override would also
  // rebuild the accepted dependency bank, or disable this persistent cache.
  delete env.CARGO_INCREMENTAL;
  return env;
}
// spawn() is the ownership witness: never enumerate/kill unrelated Cargo or game processes.
export async function monitoredChild(command, args, options, {check = () => guardDisk(options.cwd), intervalMs = 10000, stop} = {}) {
  check();
  const child = spawn(command, args, {...options, windowsHide: true});
  const owner = {pid: child.pid, startedAt: utc()};
  let fault = null, stopping = false;
  const terminate = () => {
    if (stopping || child.exitCode !== null || !owner.pid) return;
    stopping = true;
    if (stop) stop(child, owner);
    else if (process.platform === 'win32') {
      const killed = spawnSync('taskkill.exe', ['/PID', String(owner.pid), '/T', '/F'], {windowsHide: true, encoding: 'utf8'});
      if (killed.status !== 0 && child.exitCode === null) child.kill();
    } else child.kill('SIGTERM');
  };
  const timer = setInterval(() => {try {check();} catch (e) {fault = String(e.message); console.error(fault); terminate();}}, intervalMs);
  const interrupt = () => {fault = 'operator interrupted owned child'; terminate();};
  process.once('SIGINT', interrupt); process.once('SIGTERM', interrupt);
  try {
    const outcome = await new Promise(resolve => {
      child.once('error', e => resolve({exit: null, error: String(e.message)}));
      child.once('close', (exit, signal) => resolve({exit, signal}));
    });
    return {...owner, ...outcome, fault};
  } finally {clearInterval(timer); process.removeListener('SIGINT', interrupt); process.removeListener('SIGTERM', interrupt);}
}
function options(args) {
  const out = {action: args.shift()};
  while (args.length) {
    const key = args.shift();
    if (!/^--[a-z-]+$/.test(key)) throw Error('expected option, got ' + key);
    if (['--practical', '--dry-run', '--native-only', '--native-test-unoptimized'].includes(key)) out[key.slice(2)] = true;
    else {if (!args.length || args[0].startsWith('--')) throw Error('value required: ' + key); out[key.slice(2)] = args.shift();}
  }
  return out;
}
function context(o) {
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/.test(o.batch ?? '')) throw Error('safe --batch name required');
  const root = fs.realpathSync(path.resolve(o.root ?? path.join(path.dirname(fileURLToPath(import.meta.url)), '..')));
  const source = fs.realpathSync(path.resolve(o.source ?? root));
  for (const rel of ['src', 'public', 'rust/assets', 'rust/tests', 'rust/crates/sop-render/assets']) noLinks(source, path.join(source, rel));
  const statePath = path.join(root, '.codex-attachments/rust-active-state.json');
  const state = json(statePath), slot = state.slots.find(x => x.id === (o.slot ?? 'integration'));
  if (!slot?.target || fs.realpathSync(path.resolve(root, slot.path)) !== source) throw Error('source must match selected fixed slot');
  const target = under(root, path.resolve(root, slot.target));
  const jobs = o.jobs === undefined ? (slot.id === 'integration' ? 2 : 1) : Number(o.jobs);
  if (![1, 2].includes(jobs) || (slot.id !== 'integration' && jobs !== 1)) throw Error('integration jobs 1/2; fixed workers use jobs 1');
  noLinks(root, target);
  const base = under(root, path.join(root, '.codex-attachments', o.batch.toLowerCase() + '-playable-batch'));
  return {root, source, target, base, statePath, state, o, jobs, env: envFor(root, target)};
}
function load(c) {const r = json(path.join(c.base, 'result.json')); if (!equalSource(r.source, sourceIdentity(c.source))) throw Error('candidate source changed'); if (r.target !== c.target) throw Error('candidate target changed'); return r;}
function save(c, r) {
  const next=path.join(c.base, `result.json.next-${process.pid}`);
  write(next,r); fs.renameSync(next,path.join(c.base,'result.json'));
}
export function attemptPhase(backend, attempt = '1') {
  if (!['native', 'wasm'].includes(backend) || !/^[1-9][0-9]{0,2}$/.test(String(attempt))) throw Error('positive --attempt 1..999 required');
  return `scenario-${backend}-attempt-${attempt}`;
}
function phasePath(c, name) {
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,159}$/.test(name)) throw Error('safe phase name required');
  return path.join(c.base, name + '.json');
}
export function publishPhase(c, r, receipt, separate = false) {
  if (separate) write(phasePath(c, receipt.name), receipt);
  else {r.checks.push(receipt); r.endedAt = receipt.endedAt; save(c, r);}
}
async function phase(c, r, row, command, args, {cwd = c.root, positive, separate = false} = {}) {
  if (!equalSource(r.source, sourceIdentity(c.source))) throw Error('source freeze changed before ' + row.name);
  const before = guardDisk(c.root), at = performance.now(), startedAt = utc();
  const stdout = path.join(c.base, row.name + '.jsonl'), stderr = path.join(c.base, row.name + '.log');
  if ([stdout, stderr, ...(separate ? [phasePath(c, row.name)] : [])].some(fs.existsSync)) throw Error('preserve existing phase; select a new positive --attempt for a scenario retry');
  const a = fs.openSync(stdout, 'wx'), b = fs.openSync(stderr, 'wx');
  let outcome;
  try {outcome = await monitoredChild(command, args, {cwd, env: c.env, stdio: ['ignore', a, b]});}
  finally {fs.closeSync(a); fs.closeSync(b);}
  const after = freeBytes(c.root);
  const same = equalSource(r.source, sourceIdentity(c.source));
  const ok = outcome.exit === 0 && !outcome.fault && same && (!positive || positive(fs.readFileSync(stdout, 'utf8')));
  const receipt = {...row, command, args, cwd, ...outcome, startedAt, endedAt: utc(), seconds: (performance.now() - at) / 1000,
    source: r.source, target: c.target, buildResult: path.join(c.base, 'result.json'),
    freeBefore: before, freeAfter: {bytes: after, GiB: after / 1024 ** 3}, sourceUnchanged: same, positive: ok,
    failureClassification: ok ? null : 'unclassified', stdout, stderr};
  if (ok && row.args?.includes('--message-format=json')) receipt.artifacts = artifacts(fs.readFileSync(stdout, 'utf8')).flatMap(x => [...(x.executable ? [x.executable] : []), ...(x.filenames ?? []).filter(p => p.endsWith('.wasm'))]).filter((p, i, all) => all.indexOf(p) === i).map(p => ({path: under(c.target, path.resolve(p)), sha256: hash(p)}));
  publishPhase(c, r, receipt, separate);
  console.log(JSON.stringify(receipt));
  if (!ok) throw Error('failed phase ' + row.name + '; preserved receipt; classify cause after review');
  guardDisk(c.root);
  return receipt;
}
async function build(c) {
  guardDisk(c.root);
  const stages = selectedStages(c);
  fs.mkdirSync(c.base); // Exclusive candidate name: never overwrite historical receipts.
  const r = {schema: 1, batch: c.o.batch, source: sourceIdentity(c.source), sourcePath: c.source, target: c.target,
    startedAt: utc(), checks: [], performanceQualified: false, practical: !!c.o.practical,
    newlyWorked: c.o.work ?? 'Unspecified: supply --work with this candidate delta',
    sharedState: {path: c.statePath, sha256: hash(c.statePath), history: c.state.history},
    timingContext: c.o.timing ? json(path.resolve(c.o.timing)) : null};
  write(path.join(c.base, 'active-state.json'), c.state); fs.writeFileSync(path.join(c.base, 'source.txt'), r.source.commit + '\n', {flag: 'wx'}); save(c, r);
  const fixture = sourceFixtures(c.source);
  write(path.join(c.base, 'source-fixtures.json'), fixture);
  if (fixture.warnings.length) console.warn(`${fixture.warnings.length} possible fixture setup issues: see source-fixtures.json; conditional findings are warnings`);
  r.requestedStages = stages.map(x => x.name); save(c, r);
  try {
    for (const stage of stages) {
      await phase(c, r, stage, 'powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(c.root, 'scripts/rust.ps1'), ...stage.args]);
      if (stage.name === 'native-test-build' && c.o.cases) await runCases(c, r, json(path.resolve(c.o.cases)));
    }
  } catch (e) {r.stoppedAt = utc(); r.stop = {message: e.message, classification: 'unclassified'}; save(c, r); throw e;}
  r.completedAt = utc(); save(c, r);
}
function selectedStages(c) {
  let stages = buildStages(path.join(c.source, 'rust/Cargo.toml'), c.o.practical, c.jobs, !!c.o['native-test-unoptimized']);
  if (c.o['native-only']) stages = stages.filter(x => !x.name.startsWith('wasm-'));
  if (c.o.stages) {const wanted = c.o.stages.split(','); stages = stages.filter(x => wanted.includes(x.name)); if (stages.length !== wanted.length) throw Error('unknown/duplicate stage');}
  return stages;
}
async function runCases(c, r, groups) {
  for (const [mode, names] of Object.entries(groups)) {
    const spec = {common: ['library-test-build', ['sop_core', 'sop_app', 'sop_world', 'sop_render', 'sop_physics']], native: ['native-test-build', ['sop-native']]}[mode];
    if (!spec || !Array.isArray(names)) throw Error('case groups must be common/native arrays');
    if (!r.checks.some(x => x.name === spec[0] && x.positive)) throw Error('positive matching test build required');
    const bins = artifacts(fs.readFileSync(path.join(c.base, spec[0] + '.jsonl'), 'utf8')).filter(x => x.executable && spec[1].includes(x.target.name));
    if (bins.length !== spec[1].length) throw Error('complete actual executable set required');
    const lists = [];
    for (const bin of bins) {
      under(c.target, path.resolve(bin.executable));
      const built = r.checks.find(x => x.name === spec[0] && x.positive).artifacts?.find(x => path.resolve(x.path) === path.resolve(bin.executable));
      if (!built || built.sha256 !== hash(bin.executable)) throw Error('test artifact changed after build');
      const row = await phase(c, r, {name: mode + '-list-' + bin.target.name, scope: 'setup-observer', subtype: 'test-discovery'}, bin.executable, ['--list']);
      lists.push({exe: bin.executable, tests: fs.readFileSync(row.stdout, 'utf8').split(/\r?\n/)});
    }
    for (const suffix of names) {
      if (!/^[A-Za-z0-9_]+$/.test(suffix)) throw Error('safe exact case suffix required');
      const m = matchCase(lists, suffix);
      const built = r.checks.find(x => x.name === spec[0] && x.positive).artifacts.find(x => path.resolve(x.path) === path.resolve(m.exe));
      if (built.sha256 !== hash(m.exe)) throw Error('test artifact changed before execution');
      await phase(c, r, {name: mode + '-' + suffix, scope: 'cpu-logic', subtype: 'rules-save-order'}, m.exe, [m.name, '--exact', '--include-ignored', '--nocapture'], {positive: text => /\b1 passed\b/.test(text)});
    }
  }
}
export function packageHashes(dir) {
  return fs.readdirSync(dir).sort().map(name => {const p = path.join(dir, name); if (!fs.lstatSync(p).isFile()) throw Error('flat regular package files required'); return {name, bytes: fs.statSync(p).size, sha256: hash(p)};});
}
async function freeze(c, r, mode) {
  guardDisk(c.root);
  const name = mode === 'native' ? 'native-production' : mode === 'wasm' ? 'wasm-production' : null;
  if (!name || !r.checks.some(x => x.name === name && x.positive)) throw Error('positive matching production build required');
  const rows = artifacts(fs.readFileSync(path.join(c.base, name + '.jsonl'), 'utf8'));
  const candidates = mode === 'native' ? rows.filter(x => x.target.name === 'sop-native' && x.executable).map(x => x.executable)
    : rows.filter(x => x.target.name === 'sop_web').flatMap(x => x.filenames.filter(p => p.endsWith('.wasm')));
  if (candidates.length !== 1) throw Error('one exact matching Cargo artifact required');
  const input = under(c.target, path.resolve(candidates[0])), digest = hash(input);
  const built = r.checks.find(x => x.name === name && x.positive).artifacts?.find(x => path.resolve(x.path) === input);
  if (!built || built.sha256 !== digest) throw Error('production artifact changed after build; do not rebuild blindly');
  const root = path.join(c.root, '.codex-attachments');
  const dest = mode === 'native' ? path.join(root, 'qualified-binaries', digest.slice(0, 8)) : path.join(root, c.o.batch.toLowerCase() + '-browser-pkg');
  if (mode === 'native') {
    fs.mkdirSync(path.dirname(dest), {recursive: true}); fs.mkdirSync(dest);
    fs.copyFileSync(input, path.join(dest, 'sop-native.exe'), fs.constants.COPYFILE_EXCL);
    if (hash(input) !== digest || hash(path.join(dest, 'sop-native.exe')) !== digest) throw Error('artifact changed while freezing');
  } else {
    const cli = path.join(root, 'tools/wasm-bindgen-0.2.130/wasm-bindgen-0.2.130-x86_64-pc-windows-msvc/wasm-bindgen.exe');
    if (execFileSync(cli, ['--version'], {encoding: 'utf8'}).trim() !== 'wasm-bindgen 0.2.130') throw Error('bindgen version');
    fs.mkdirSync(dest);
    await phase(c, r, {name: 'wasm-bindgen', scope: 'setup-observer', subtype: 'freeze-package'}, cli, ['--target', 'web', '--out-dir', dest, '--out-name', 'sop_web', input]);
    if (hash(input) !== digest) throw Error('Wasm artifact changed while packaging');
  }
  if (!equalSource(r.source, sourceIdentity(c.source))) throw Error('source moved while freezing');
  const receipt = {source: r.source, input, inputSha256: digest, dest, files: packageHashes(dest), createdAt: utc(), performanceQualified: false, ...frozenProfile(mode, r.practical)};
  write(path.join(c.base, mode + '-frozen.json'), receipt);
  console.log(JSON.stringify(receipt));
}
function prepareQa(c, r) {
  guardDisk(c.root);
  const frozen = json(path.join(c.base, 'wasm-frozen.json'));
  if (!equalSource(frozen.source, r.source)) throw Error('frozen candidate mismatch');
  if (!r.source.runtimeCommitted) throw Error('QA checkout requires committed runtime source (only the exact three protected user docs may differ)');
  if (JSON.stringify(packageHashes(frozen.dest)) !== JSON.stringify(frozen.files)) throw Error('frozen package changed');
  const qa = fs.realpathSync(path.join(c.root, '.claude/worktrees/rust-qualification-r165b'));
  // No tracked-path fixture links may be traversed by Git checkout.
  for (const rel of ['src', 'public', 'rust/assets', 'rust/tests', 'rust/crates/sop-render/assets']) noLinks(qa, path.join(qa, rel));
  if (git(qa, 'status', '--porcelain=v1', '--untracked-files=normal')) throw Error('QA must have clean tracked/nonignored state');
  const dest = under(qa, path.join(qa, 'rust/browser/pkg')); noLinks(qa, dest);
  let archive = null, oldFiles = null;
  if (fs.existsSync(dest)) {
    if (!fs.lstatSync(dest).isDirectory() || !git(qa, 'check-ignore', '--', 'rust/browser/pkg')) throw Error('only genuine ignored QA pkg may move');
    oldFiles = packageHashes(dest);
    archive = under(qa, path.join(qa, '.codex-attachments', 'pkg-before-' + c.o.batch.toLowerCase() + '-' + Date.now()));
    noLinks(qa, archive);
    if (fs.existsSync(archive) || path.parse(dest).root !== path.parse(archive).root) throw Error('exclusive same-volume archive required');
    fs.mkdirSync(path.dirname(archive), {recursive: true});
    fs.renameSync(dest, archive); // Same-volume atomic rename of this exact ignored directory only.
    if (JSON.stringify(packageHashes(archive)) !== JSON.stringify(oldFiles)) throw Error('archive changed');
  }
  execFileSync('git', ['-C', qa, 'checkout', '--detach', r.source.commit], {stdio: 'inherit'});
  if (git(qa, 'rev-parse', 'HEAD') !== r.source.commit) throw Error('QA source mismatch');
  fs.cpSync(frozen.dest, dest, {recursive: true, errorOnExist: true, force: false});
  if (JSON.stringify(packageHashes(dest)) !== JSON.stringify(frozen.files)) throw Error('QA package copy hash');
  write(path.join(c.base, 'qa-prepared.json'), {source: r.source.commit, qa, dest, archive, oldFiles, files: frozen.files, preparedAt: utc()});
}
async function scenario(c, r) {
  const spec = json(path.resolve(c.o.spec));
  if (!['native', 'wasm'].includes(spec.backend) || !Array.isArray(spec.args) || !spec.args.every(x => typeof x === 'string')) throw Error('scenario backend/native|wasm and string args required');
  const frozen = json(path.join(c.base, spec.backend + '-frozen.json'));
  if (JSON.stringify(packageHashes(frozen.dest)) !== JSON.stringify(frozen.files)) throw Error('immutable frozen files changed');
  const qa = spec.backend === 'wasm' ? json(path.join(c.base, 'qa-prepared.json')).qa : c.source;
  const script = under(qa, path.resolve(qa, spec.script)); noLinks(qa, script);
  if (!fs.existsSync(script)) throw Error('existing observer script missing');
  if (spec.backend === 'wasm' && git(qa, 'rev-parse', 'HEAD') !== r.source.commit) throw Error('QA source mismatch');
  const values = {'{root}': c.root, '{qa}': qa, '{binary}': path.join(frozen.dest, 'sop-native.exe'), '{assets}': path.join(c.root, 'public')};
  const args = spec.args.map(a => Object.entries(values).reduce((s, [key, value]) => s.replaceAll(key, value), a));
  await phase(c, r, {name: attemptPhase(spec.backend, c.o.attempt), scope: 'gpu-visual', subtype: 'ordinary-existing-observer', observer: script, visualReview: 'pending', failureClassification: 'unclassified'}, process.execPath, [script, ...args], {cwd: qa, separate: true});
}
export async function main(argv) {
  const o = options([...argv]), c = context(o);
  if (o.action === 'plan' || o['dry-run']) {
    const env = envFor(c.root, c.target), keys = ['CARGO_INCREMENTAL', 'CARGO_TARGET_DIR', 'SOP_NATIVE_PUBLIC', 'SOP_NATIVE_PUBLIC_ROOT', 'SOP_NATIVE_DATA', 'SOP_POLICE_ROUTE_DATA', 'SOP_TEST_UJEZD_DATA'];
    console.log(JSON.stringify({batch: o.batch, source: sourceIdentity(c.source), sourcePath: c.source, target: c.target, free: guardDisk(c.root), fixtures: sourceFixtures(c.source), env: Object.fromEntries(keys.map(k => [k, env[k]])), stages: selectedStages(c), sharedState: c.statePath}, null, 2)); return;
  }
  if (o.action === 'build') return build(c);
  const r = o.action === 'classify' ? json(path.join(c.base, 'result.json')) : load(c);
  if (o.action === 'cases') return runCases(c, r, json(path.resolve(o.cases)));
  if (o.action === 'freeze') return freeze(c, r, o.mode);
  if (o.action === 'prepare-qa') return prepareQa(c, r);
  if (o.action === 'scenario') return scenario(c, r);
  if (o.action === 'classify') {
    if (!['setup-observer', 'cpu-logic', 'gpu-visual'].includes(o.category) || !o.reason || !o.phase) throw Error('--phase --category setup-observer|cpu-logic|gpu-visual --reason required');
    const separate = phasePath(c, o.phase);
    const row = r.checks.find(x => x.name === o.phase) ?? (fs.existsSync(separate) ? json(separate) : null); if (!row) throw Error('known phase required');
    const receipt = {phase: o.phase, phaseReceipt: fs.existsSync(separate) ? separate : path.join(c.base, 'result.json'), category: o.category, subtype: o.subtype ?? null, reason: o.reason, reviewedAt: utc()};
    fs.appendFileSync(path.join(c.base, 'reviews.jsonl'), JSON.stringify(receipt) + '\n'); console.log(JSON.stringify(receipt)); return;
  }
  throw Error('action: plan|build|cases|freeze|prepare-qa|scenario|classify');
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2)).catch(e => {console.error(e.stack); process.exitCode = 1;});

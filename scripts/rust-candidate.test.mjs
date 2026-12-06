import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {test} from 'node:test';
import {MIN_FREE, guardDisk, buildStages, matchCase, artifacts, monitoredChild, packageHashes, runtimeCommitted, frozenProfile, attemptPhase, publishPhase} from './rust-candidate.mjs';

test('25GiB hard boundary and identical -j1/offline command plan', () => {
  assert.deepEqual(frozenProfile('native', true), {correctnessOnly: true, optLevel: 1});
  assert.deepEqual(frozenProfile('wasm', true), {correctnessOnly: false, optLevel: 3});
  assert.deepEqual(frozenProfile('native', false), {correctnessOnly: false, optLevel: 3});
  assert.throws(() => guardDisk('.', () => MIN_FREE - 1), /disk guard/);
  assert.equal(guardDisk('.', () => MIN_FREE).bytes, MIN_FREE);
  const stages = buildStages('C:/fixed slot/rust/Cargo.toml');
  assert.equal(stages.filter(x => x.name === 'native-production').length, 1);
  assert.equal(stages.find(x => x.name === 'native-production').args[0], 'build');
  for (const x of stages) {
    assert.equal(x.args[x.args.indexOf('-j') + 1], '1');
    assert.ok(x.args.includes('--locked') && x.args.includes('--offline'));
    assert.equal(x.args[x.args.indexOf('--manifest-path') + 1], 'C:/fixed slot/rust/Cargo.toml');
  }
  assert.ok(buildStages('x', true).find(x => x.name === 'native-production').args.includes('opt-level=1'));
  assert.equal(buildStages('x', false, 2)[0].args[buildStages('x', false, 2)[0].args.indexOf('-j') + 1], '2');
  assert.throws(() => buildStages('x', false, 8), /bounded jobs/);
});
test('exact-case discovery refuses absent or ambiguous suffix, preserves actual artifact', () => {
  const rows = artifacts('{"reason":"compiler-artifact","target":{"name":"sop_core"},"executable":"actual.exe"}\n{"reason":"build-finished","success":true}\n');
  assert.equal(rows.length, 1);
  const lists = [{exe: 'actual.exe', tests: ['parent::real_case: test']}];
  assert.deepEqual(matchCase(lists, 'real_case'), {exe: 'actual.exe', name: 'parent::real_case'});
  assert.throws(() => matchCase(lists, 'missing'), /unique actual test/);
  assert.throws(() => matchCase([...lists, ...lists], 'real_case'), /got 2/);
});
test('monitor fails before spawn, and terminates only its owned long child on disk breach', async () => {
  let called = 0;
  await assert.rejects(monitoredChild('never-start-this', [], {cwd: process.cwd()}, {check: () => {throw Error('preflight');}}), /preflight/);
  const outcome = await monitoredChild(process.execPath, ['-e', 'setInterval(()=>{},1000)'], {cwd: process.cwd(), stdio: 'ignore'}, {
    intervalMs: 20,
    check: () => {if (++called > 1) throw Error('disk guard test');},
    stop: (child, owner) => {assert.equal(child.pid, owner.pid); assert.equal(child.exitCode, null); child.kill();},
  });
  assert.equal(outcome.fault, 'disk guard test'); assert.ok(outcome.pid > 0);
});
test('package manifest binds all file bytes and refuses nested/unexpected directory', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sop-candidate-selfcheck-'));
  try {
    fs.writeFileSync(path.join(dir, 'sop_web.js'), 'old');
    const old = packageHashes(dir); fs.writeFileSync(path.join(dir, 'sop_web.js'), 'new');
    assert.notDeepEqual(packageHashes(dir), old);
    fs.mkdirSync(path.join(dir, 'unexpected'));
    assert.throws(() => packageHashes(dir), /flat regular/);
    fs.rmdirSync(path.join(dir, 'unexpected')); fs.unlinkSync(path.join(dir, 'sop_web.js'));
  } finally {fs.rmdirSync(dir);}
});
test('only exact protected user documents may drift from committed QA runtime', () => {
  assert.ok(runtimeCommitted(['plans/README.md'], ['docs/rust-engine-architecture.md', 'plans/042-rust-engine-port.md']));
  assert.ok(runtimeCommitted([], []));
  assert.equal(runtimeCommitted(['rust/crates/sop-web/src/host.rs'], []), false);
  assert.equal(runtimeCommitted([], ['docs/other.md']), false);
});
test('two scenario attempts preserve failures and cannot overwrite a concurrent build result', () => {
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'sop-phase-receipts-'));
  const c={base:dir};
  const stale={checks:[{name:'native-production',positive:true}]};
  const latest={checks:[...stale.checks,{name:'wasm-production',positive:true}]};
  const result=path.join(dir,'result.json');fs.writeFileSync(result,JSON.stringify(latest));
  const before=fs.readFileSync(result,'utf8');
  const a={name:attemptPhase('native',1),positive:false};
  const b={name:attemptPhase('native',2),positive:true};
  try {
    publishPhase(c,stale,a,true);publishPhase(c,stale,b,true);
    assert.equal(fs.readFileSync(result,'utf8'),before,'scenario never writes stale build snapshot');
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(dir,a.name+'.json'))),a);
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(dir,b.name+'.json'))),b);
    assert.throws(()=>publishPhase(c,stale,a,true),/EEXIST/);
    for(const n of [0,-1,'../2','02',1000])assert.throws(()=>attemptPhase('native',n),/positive --attempt/);
    publishPhase(c,latest,{name:'cpu-next',endedAt:'2026-12-07T00:00:00Z'},false);
    assert.deepEqual(JSON.parse(fs.readFileSync(result)).checks.map(x=>x.name),['native-production','wasm-production','cpu-next']);
  } finally {for(const p of [a.name+'.json',b.name+'.json','result.json'])fs.unlinkSync(path.join(dir,p));fs.rmdirSync(dir);}
});
test('actual portable wrapper File/@args path preserves literal -- before -D warnings without Cargo', {skip: process.platform !== 'win32'}, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sop-argv-spy-'));
  fs.mkdirSync(path.join(dir, 'scripts'));
  fs.mkdirSync(path.join(dir, 'rust'));
  const actual = fileURLToPath(new URL('./rust.ps1', import.meta.url));
  // Byte-identical script in a temporary root with no portable toolchain; cargo is only this spy.
  fs.copyFileSync(actual, path.join(dir, 'scripts/rust.ps1'));
  fs.writeFileSync(path.join(dir, 'spy.mjs'), 'console.log(JSON.stringify(process.argv.slice(2)));\n');
  fs.writeFileSync(path.join(dir, 'cargo.cmd'), `@"${process.execPath}" "${path.join(dir, 'spy.mjs')}" %*\r\n`);
  try {
    const args = buildStages('C:/fixed slot/rust/Cargo.toml')[0].args;
    const result = spawnSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(dir, 'scripts/rust.ps1'), ...args], {cwd: dir, env: {...process.env, PATH: dir + path.delimiter + process.env.PATH}, encoding: 'utf8', windowsHide: true});
    // rust.ps1 enters its root/rust; that directory is deliberately ordinary, never a fixture link.
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout.trim()), args);
  } finally {
    for (const p of ['cargo.cmd', 'spy.mjs', 'scripts/rust.ps1']) fs.unlinkSync(path.join(dir, p));
    fs.rmdirSync(path.join(dir, 'scripts')); fs.rmdirSync(path.join(dir, 'rust')); fs.rmdirSync(dir);
  }
});

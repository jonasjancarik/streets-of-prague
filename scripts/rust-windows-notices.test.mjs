import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { closure, LIMITS, lockChecksums, planNotices, writeNotices } from './rust-windows-notices.mjs';
import { parseFeatureSelection } from './cargo-feature-selection.mjs';
import { dependencyNoticesIdentity } from './rust-package-windows.mjs';

const registry = 'registry+https://github.com/rust-lang/crates.io-index';
const hash = 'a'.repeat(64);
function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'sop-notices-'));
  t.after(() => {
    assert(root.startsWith(join(tmpdir(), 'sop-notices-')));
    rmSync(root, { recursive: true, force: true });
  });
  const workspace = join(root, 'rust'), cache = join(root, 'cache');
  mkdirSync(workspace); mkdirSync(cache);
  const packages = [], nodes = [];
  function pkg(name, { local = false, proc = false, license = 'MIT' } = {}) {
    const dir = join(local ? workspace : cache, name); mkdirSync(dir);
    const id = local ? `path+file://${dir}#${name}@1.0.0` : `${registry}#${name}@1.0.0`;
    writeFileSync(join(dir, 'Cargo.toml'), '[package]\n');
    const p = { id, name, version: '1.0.0', source: local ? null : registry,
      manifest_path: join(dir, 'Cargo.toml'), license, license_file: null,
      targets: [{ kind: [proc ? 'proc-macro' : 'lib'] }] };
    packages.push(p); nodes.push({ id, deps: [] }); return p;
  }
  const native = pkg('sop-native', { local: true, license: null });
  const a = pkg('ordinary'), build = pkg('builder'), macro = pkg('derive', { proc: true });
  const shared = pkg('shared'), dev = pkg('dev-only'), unused = pkg('other-platform');
  const edge = (from, to, kind = null) => nodes.find(n => n.id === from.id).deps.push({ pkg: to.id, dep_kinds: [{ kind, target: null }] });
  edge(native, a); edge(native, build, 'build'); edge(native, macro); edge(native, dev, 'dev');
  edge(a, shared); edge(build, shared); edge(macro, shared);
  const bytes = Buffer.from('Copyright Example\r\nMIT test notice\r\n');
  for (const p of [a, build, macro, dev, unused]) writeFileSync(join(cache, p.name, 'LICENSE-MIT'), bytes);
  const metadata = { packages, resolve: { nodes }, workspace_members: [native.id] };
  const lock = Buffer.from(packages.filter(p => p.source).map(p => `[[package]]\nname = "${p.name}"\nversion = "1.0.0"\nsource = "${registry}"\nchecksum = "${hash}"\n`).join('\n'));
  return { root, workspace, cache, packages, metadata, lock, a, shared, bytes,
    plan: () => planNotices(Buffer.from(JSON.stringify(metadata)), lock, workspace) };
}

test('reachable normal/build and proc-macro roles exclude dev and unreachable target crates', t => {
  const f = fixture(t), rows = closure(f.metadata);
  assert.deepEqual(rows.map(r => [r.pkg.name, r.roles]), [
    ['builder', ['build']], ['derive', ['build']], ['ordinary', ['runtime']],
    ['shared', ['build', 'runtime']], ['sop-native', ['runtime']],
  ]);
  assert.equal(lockChecksums(f.lock).get('ordinary@1.0.0'), hash);
});

test('verbatim nested/declared legal files, hashes, byte accounting and explicit missing inventory', t => {
  const f = fixture(t), dir = join(f.cache, 'ordinary');
  mkdirSync(join(dir, 'vendor')); mkdirSync(join(dir, 'vendor', 'legal'));
  writeFileSync(join(dir, 'vendor', 'legal', 'third-party.txt'), 'Actual nested notice\n');
  writeFileSync(join(dir, 'grant.txt'), 'Actual declared text\n'); f.a.license_file = 'grant.txt';
  writeFileSync(join(dir, 'README.md'), 'Do not copy source/readme automatically');
  const plan = f.plan();
  assert.deepEqual(plan.manifest.missing_licenses, ['shared@1.0.0']);
  assert.equal(plan.files.length, 5);
  assert.equal(plan.manifest.totals.copied_bytes, plan.files.reduce((sum, p) => sum + p.data.length, 0));
  const output = join(f.root, 'new notices & 1'); writeNotices(plan, output);
  assert.deepEqual(readFileSync(join(output, 'crates/ordinary-1.0.0/LICENSE-MIT')), f.bytes);
  for (const file of plan.files) {
    const bytes = readFileSync(join(output, file.path));
    assert.equal(createHash('sha256').update(bytes).digest('hex'), file.sha256);
  }
  assert(!existsSync(join(output, 'crates/ordinary-1.0.0/README.md')));
  const manifest = readFileSync(join(output, 'notices-manifest.json'), 'utf8');
  assert(!manifest.includes(f.root)); assert(!manifest.includes('file://'));
  assert.equal(JSON.stringify(f.plan().manifest), JSON.stringify(plan.manifest));
  assert.throws(() => writeNotices(plan, output), /already exists/);
  assert.deepEqual(readFileSync(join(output, 'crates/ordinary-1.0.0/LICENSE-MIT')), f.bytes);
  assert.throws(() => writeNotices(plan, join(dir, 'output')), /overlaps/);
});

test('missing/mismatched lock identity and private registries refuse without output', t => {
  const f = fixture(t);
  assert.throws(() => planNotices(Buffer.from(JSON.stringify(f.metadata)), Buffer.from(''), f.workspace), /absent from Cargo.lock/);
  f.a.source = 'registry+https://token@private.invalid/index';
  assert.throws(f.plan, /public crates.io/);
  f.a.source = registry; f.a.license = 'C:\\Users\\someone\\private';
  assert.throws(f.plan, /declared licence/);
  f.a.license = 'MIT'; f.a.license_file = '.env';
  writeFileSync(join(f.cache, 'ordinary', '.env'), 'TOKEN=private');
  assert.throws(f.plan, /Private\/configuration/);
});

test('declared path escape and symlink/junction refuse; never copy external data', t => {
  const f = fixture(t), outside = join(f.root, 'private'); mkdirSync(outside);
  writeFileSync(join(outside, 'LICENSE'), 'private');
  f.a.license_file = '../../private/LICENSE'; assert.throws(f.plan, /escapes/);
  f.a.license_file = null;
  symlinkSync(outside, join(f.cache, 'ordinary', 'vendor'), process.platform === 'win32' ? 'junction' : 'dir');
  assert.throws(f.plan, /link refused/);
});

test('bounded file and metadata admission, case collisions and copied private paths refuse', t => {
  const f = fixture(t), file = join(f.cache, 'ordinary', 'LICENSE-MIT');
  writeFileSync(file, Buffer.alloc(LIMITS.file + 1)); assert.throws(f.plan, /bounded regular file/);
  writeFileSync(file, 'Build path C:\\Users\\person\\projects\\source'); assert.throws(f.plan, /Private source path/);
  writeFileSync(file, f.bytes);
  // Distinct safe crate identities may still collide on a Windows destination.
  const second = f.packages.find(p => p.name === 'builder'); second.name = 'Ordinary';
  const lock = Buffer.concat([f.lock, Buffer.from(`\n[[package]]\nname = "Ordinary"\nversion = "1.0.0"\nsource = "${registry}"\nchecksum = "${hash}"\n`)]);
  assert.throws(() => planNotices(Buffer.from(JSON.stringify(f.metadata)), lock, f.workspace), /collision/);
  assert.throws(() => planNotices(Buffer.alloc(LIMITS.metadata + 1), f.lock, f.workspace), /Metadata byte cap/);
});

test('feature metadata drives a versioned notice closure and package proof; stale/tampered provenance refuses', t => {
  const f=fixture(t),root=f.metadata.packages.find(p=>p.name==='sop-native');
  const node=f.metadata.resolve.nodes.find(n=>n.id===root.id);
  root.features={default:[],extra:['dep:other-platform']};node.features=['default','extra'];
  const extra=f.metadata.packages.find(p=>p.name==='other-platform');
  node.deps.push({pkg:extra.id,dep_kinds:[{kind:null,target:null}]});
  const selected=parseFeatureSelection(['--features=extra'],'sop-native');
  const plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,selected);
  assert.equal(plan.manifest.schema,'sop-windows-dependency-notices/2');
  assert(plan.manifest.collection.endsWith('--features sop-native/extra'));
  assert.deepEqual(plan.manifest.feature_proof.activatedFeatures,['default','extra']);
  assert(plan.manifest.third_party_crates.some(p=>p.name==='other-platform'));
  const files=()=>[...plan.files.map(f=>({rel:f.path,bytes:f.data})),
    {rel:'INDEX.txt',bytes:Buffer.from(plan.index+'\n')},{rel:'Cargo.lock',bytes:f.lock},
    {rel:'notices-manifest.json',bytes:Buffer.from(JSON.stringify(plan.manifest))}];
  assert.deepEqual(dependencyNoticesIdentity(files()).featureProof,plan.manifest.feature_proof);
  const proof=structuredClone(plan.manifest.feature_proof);
  plan.manifest.feature_proof.activatedFeatures=['default'];
  assert.throws(()=>dependencyNoticesIdentity(files()),/Requested feature absent/);
  plan.manifest.feature_proof=proof;plan.manifest.collection+=' --all-features';
  assert.throws(()=>dependencyNoticesIdentity(files()),/target\/collection/);
  plan.manifest.collection=plan.manifest.collection.replace(' --all-features','');
  plan.manifest.feature_proof.package.version='2.0.0';
  assert.throws(()=>dependencyNoticesIdentity(files()),/workspace root differs/);
  node.features=['default'];
  assert.throws(()=>planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,selected),/not activated/);
  const legacy=f.plan();assert.equal(legacy.manifest.schema,'sop-windows-dependency-notices/1');
  assert(!('feature_proof' in legacy.manifest),'old schema remains unchanged');
});

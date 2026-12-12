import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join,resolve } from 'node:path';
import {NAGA,NAGA_LICENSES,NAGA_EVIDENCE} from './rust-vendored-naga.mjs';
import { closure, LIMITS, lockChecksums, planNotices, writeNotices,renderNoticeIndex } from './rust-windows-notices.mjs';
import {supplementProof,archiveVcs,extractEglHeader,extractRegistryHeader,ashSourceHeaders,SUPPLEMENT_DIAGNOSTIC,SUPPLEMENT_GAP} from './rust-upstream-notices.mjs';
import {gzipSync} from 'node:zlib';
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

test('Unix notices bind exact target collection and schema while preserving Windows preview import',t=>{
  const f=fixture(t);
  for(const target of ['x86_64-unknown-linux-gnu','x86_64-apple-darwin','aarch64-apple-darwin']){
    const plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,f.workspace,target);
    assert.equal(plan.manifest.schema,'sop-native-dependency-notices/5');assert.equal(plan.manifest.target,target);
    const files=()=>[...plan.files.map(row=>({rel:row.path,bytes:row.data})),{rel:'INDEX.txt',bytes:Buffer.from(plan.index+'\n')},{rel:'Cargo.lock',bytes:f.lock},{rel:'notices-manifest.json',bytes:Buffer.from(JSON.stringify(plan.manifest))}];
    const identity=dependencyNoticesIdentity(files(),target);assert.equal(identity.target,target);assert.deepEqual(identity.missingLicenses,['shared@1.0.0']);
    assert.throws(()=>dependencyNoticesIdentity(files()),/schema.*target/);
    plan.manifest.collection=plan.manifest.collection.replace(target,'x86_64-pc-windows-gnullvm');assert.throws(()=>dependencyNoticesIdentity(files(),target),/target\/collection/);
  }
  const old=f.plan();assert.equal(old.manifest.schema,'sop-windows-dependency-notices/1');
});

function vendoredFixture(t){
  const f=fixture(t),dir=join(f.workspace,'vendor','naga');
  cpSync(resolve(import.meta.dirname,'../rust/vendor/naga'),dir,{recursive:true});
  const p={id:`path+file://${dir}#naga@30.0.2`,name:NAGA.name,version:NAGA.version,source:null,
    manifest_path:join(dir,'Cargo.toml'),license:NAGA.license,license_file:null,targets:[{kind:['lib']}]};
  f.metadata.packages.push(p);f.metadata.resolve.nodes.push({id:p.id,deps:[]});
  f.metadata.resolve.nodes.find(n=>n.id===f.metadata.workspace_members[0]).deps.push({pkg:p.id,dep_kinds:[{kind:null,target:null}]});
  f.lock=Buffer.concat([f.lock,Buffer.from('\n[[package]]\nname = "naga"\nversion = "30.0.2"\n')]);
  f.plan=()=>planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace);
  return Object.assign(f,{naga:p,vendor:dir});
}
function packagedFiles(plan,lock){return [...plan.files.map(f=>({rel:f.path,bytes:f.data})),
  {rel:'INDEX.txt',bytes:Buffer.from(plan.index+'\n')},{rel:'Cargo.lock',bytes:lock},
  {rel:'notices-manifest.json',bytes:Buffer.from(JSON.stringify(plan.manifest))}];}

test('actual pinned Naga notices and patch evidence survive collection and portable package identity',t=>{
  const f=vendoredFixture(t),plan=f.plan(),naga=plan.manifest.third_party_crates.find(p=>p.name==='naga');
  assert.equal(plan.manifest.schema,'sop-windows-dependency-notices/3');
  assert.equal(naga.source,'vendored');assert.equal(naga.lock_checksum_sha256,null);
  assert.equal(naga.provenance.verified_source_files,156);assert.equal(naga.provenance.modified_files.length,1);
  assert.equal(naga.provenance.modified_files[0].path,'src/back/glsl/writer.rs');
  assert.deepEqual(naga.texts.map(t=>t.path),NAGA_LICENSES.map(n=>'crates/naga-30.0.2/'+n));
  assert.deepEqual(naga.provenance.evidence.map(t=>t.path),NAGA_EVIDENCE.map(n=>'crates/naga-30.0.2/'+n));
  assert.equal(plan.manifest.totals.registry_crates,4);assert.equal(plan.manifest.totals.vendored_crates,1);
  const identity=dependencyNoticesIdentity(packagedFiles(plan,f.lock));
  assert.equal(identity.registryCrates,4);assert.equal(identity.vendoredCrates,1);
  assert.deepEqual(identity.vendoredSources[0],{name:NAGA.name,version:NAGA.version,provenance:naga.provenance});
  const output=join(f.root,'notices');writeNotices(plan,output);
  for(const name of [...NAGA_LICENSES,...NAGA_EVIDENCE])assert.deepEqual(readFileSync(join(output,'crates/naga-30.0.2',name)),readFileSync(join(f.vendor,name)));
  assert(!JSON.stringify(plan.manifest).includes(f.root));
  assert(plan.index.includes('Vendored: rust/vendor/naga'));assert(plan.index.includes('RAW_DEPTH.patch'));
  // The checked provenance authenticates CRLF and LF; output remains verbatim.
  const original=readFileSync(join(f.vendor,'LOCAL_CHANGES.md'));
  writeFileSync(join(f.vendor,'LOCAL_CHANGES.md'),original.toString('utf8').replaceAll('\r\n','\n'));
  const lf=f.plan(),lfnaga=lf.manifest.third_party_crates.find(p=>p.name==='naga');
  assert.equal(lfnaga.provenance.source_tree_sha256_lf,naga.provenance.source_tree_sha256_lf);
  assert(dependencyNoticesIdentity(packagedFiles(lf,f.lock)).vendoredSources.length===1);
});

test('vendored Naga rejects arbitrary paths, identities, sources and changed authenticated evidence',t=>{
  const f=vendoredFixture(t),p=f.naga;
  for(const [key,value]of [['name','private-local'],['version','30.0.3'],['license','MIT'],['manifest_path',join(f.root,'private','Cargo.toml')],['source','git+https://token@private.invalid/naga']]){
    const old=p[key];p[key]=value;assert.throws(f.plan,/vendored Naga|crates.io/i);p[key]=old;
  }
  for(const name of ['UPSTREAM_SOURCE.json','LOCAL_CHANGES.md','RAW_DEPTH.patch','LICENSE.MIT','src/back/glsl/writer.rs']){
    const path=join(f.vendor,name),bytes=readFileSync(path);writeFileSync(path,Buffer.concat([bytes,Buffer.from('changed')]));
    assert.throws(f.plan,/authentication differs/);writeFileSync(path,bytes);
  }
  const lock=f.lock;f.lock=Buffer.concat([lock,Buffer.from('source = "registry+https://private.invalid"\n')]);
  assert.throws(f.plan,/captured Cargo.lock/);f.lock=lock;
  writeFileSync(join(f.vendor,'extra-private.txt'),'do not distribute');assert.throws(f.plan,/Unrecorded/);
});

test('vendored Naga refuses a linked source directory and importer rechecks all copied provenance',t=>{
  const f=vendoredFixture(t),plan=f.plan();
  const files=()=>packagedFiles(plan,f.lock);
  const c=plan.manifest.third_party_crates.find(p=>p.name==='naga');
  const tree=c.provenance.source_tree_sha256_lf;c.provenance.source_tree_sha256_lf='0'.repeat(64);
  assert.throws(()=>dependencyNoticesIdentity(files()),/provenance differs/);c.provenance.source_tree_sha256_lf=tree;
  const patch=plan.files.find(f=>f.path.endsWith('/RAW_DEPTH.patch')),bytes=patch.data;
  patch.data=Buffer.from('replacement patch');assert.throws(()=>dependencyNoticesIdentity(files()),/authentication differs/);patch.data=bytes;
  c.source='crates.io';assert.throws(()=>dependencyNoticesIdentity(files()),/fields differ/);c.source='vendored';
  const moved=join(f.root,'original-naga-src');renameSync(join(f.vendor,'src'),moved);
  symlinkSync(moved,join(f.vendor,'src'),process.platform==='win32'?'junction':'dir');
  assert.throws(f.plan,/link refused|link\/nonregular/);
});

test('pinned original supplement keeps installed gap and dirty state through package import',t=>{
  const f=fixture(t),dir=resolve(import.meta.dirname,'../rust/third_party/rapier');
  const record=readFileSync(join(dir,'PROVENANCE.json')),r=JSON.parse(record),p=r.packages[0];
  const vcs=Buffer.from(JSON.stringify({git:{sha1:r.commit,dirty:true},path_in_vcs:p.pathInVcs}));
  const text=readFileSync(join(dir,'LICENSE'));
  const locked=new Map([[`${p.name}@${p.version}`,p.lockedArchiveSha256]]);
  const proof=()=>supplementProof('rapier',record,new Map([['LICENSE',text]]),new Map([[`${p.name}@${p.version}`,vcs]]),locked);
  assert.equal(proof().packages[0].vcsDirty,true);
  f.shared.name=p.name;f.shared.version=p.version;f.shared.license='Apache-2.0';
  f.lock=Buffer.concat([f.lock,Buffer.from(`\n[[package]]\nname = "${p.name}"\nversion = "${p.version}"\nsource = "${registry}"\nchecksum = "${p.lockedArchiveSha256}"\n`)]);
  const plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace);
  const files=[['PROVENANCE.json',record],['LICENSE',text],[`archives/${p.name}-${p.version}.cargo-vcs.json`,vcs]].map(([path,data])=>({path:`upstream/rapier/${path}`,bytes:data.length,sha256:createHash('sha256').update(data).digest('hex'),data}));
  const c=plan.manifest.third_party_crates.find(c=>c.name===p.name);c.upstream_supplement='rapier';c.diagnostics.push(SUPPLEMENT_DIAGNOSTIC);
  const m=plan.manifest;m.schema='sop-windows-dependency-notices/4';m.upstream_supplements=[{id:'rapier',repository:r.repository,commit:r.commit,files:files.map(({data,...f})=>f)}];
  m.missing_installed_texts=[`${p.name}@${p.version}`];m.missing_licenses=[];m.totals.vendored_crates=0;m.totals.copied_files+=files.length;m.totals.copied_bytes+=files.reduce((n,f)=>n+f.bytes,0);m.release_gaps.push(SUPPLEMENT_GAP);
  plan.files.push(...files);const packaged=()=>{plan.index=renderNoticeIndex(m);return packagedFiles(plan,f.lock);};
  const imported=dependencyNoticesIdentity(packaged());assert.deepEqual(imported.missingLicenses,[]);assert.deepEqual(imported.missingInstalledTexts,m.missing_installed_texts);
  const before=files[2].data;files[2].data=Buffer.from(JSON.stringify({git:{sha1:r.commit,dirty:false},path_in_vcs:p.pathInVcs}));
  assert.throws(()=>dependencyNoticesIdentity(packaged()),/size\/hash differs/);
  const fileProof=m.upstream_supplements[0].files[2],beforeProof={...fileProof};
  fileProof.bytes=files[2].data.length;fileProof.sha256=createHash('sha256').update(files[2].data).digest('hex');
  assert.throws(()=>dependencyNoticesIdentity(packaged()),/VCS\/path\/dirty proof differs/);
  Object.assign(fileProof,beforeProof);files[2].data=before;
  m.missing_installed_texts=[];assert.throws(()=>dependencyNoticesIdentity(packaged()),/installed-text gap list differs/);m.missing_installed_texts=[`${p.name}@${p.version}`];
  c.upstream_supplement='unreviewed';assert.throws(()=>dependencyNoticesIdentity(packaged()),/does not own exact crate/);c.upstream_supplement='rapier';
  const wrong=new Map(locked);wrong.set(`${p.name}@${p.version}`,'0'.repeat(64));
  assert.throws(()=>supplementProof('rapier',record,new Map([['LICENSE',text]]),new Map([[`${p.name}@${p.version}`,vcs]]),wrong),/exact Cargo.lock/);
  assert.throws(()=>supplementProof('rapier',Buffer.from('{}'),new Map(),new Map(),locked),/authentication differs/);
});

test('published archive proof checks compressed checksum and exact regular VCS member without extraction',()=>{
  const pkg={name:'fixture',version:'1.0.0'},vcs=Buffer.from('{"git":{"sha1":"'+ '1'.repeat(40)+'"}}');
  const h=Buffer.alloc(512);h.write('fixture-1.0.0/.cargo_vcs_info.json');h.write(vcs.length.toString(8).padStart(11,'0')+'\0',124);h.fill(32,148,156);h[156]=48;
  const sum=h.reduce((n,v)=>n+v,0);h.write(sum.toString(8).padStart(6,'0')+'\0 ',148);
  const tar=Buffer.concat([h,vcs,Buffer.alloc((512-vcs.length%512)%512),Buffer.alloc(1024)]),archive=gzipSync(tar),hash=createHash('sha256').update(archive).digest('hex');
  assert.deepEqual(archiveVcs(archive,pkg,hash),vcs);
  assert.throws(()=>archiveVcs(archive,pkg,'0'.repeat(64)),/checksum differs/);
  h[156]=50;h.fill(32,148,156);h.write(h.reduce((n,v)=>n+v,0).toString(8).padStart(6,'0')+'\0 ',148);
  const link=gzipSync(Buffer.concat([h,tar.subarray(512)]));
  assert.throws(()=>archiveVcs(link,pkg,createHash('sha256').update(link).digest('hex')),/linked or oversized/);
});

// Optional actual published source/cache proof: no XML corpus is copied into
// fixtures or output. The release collector requires this exact public input.
test('reviewed vendor texts bind to the installed parent archives', {skip:!process.env.SOP_KHRONOS_SOURCE}, t=>{
  const rust=resolve(import.meta.dirname,'../rust');
  for(const id of ['khronos-api','meshopt-rs','rspirv']){
    const dir=join(rust,'third_party',id);
    const [pkg]=JSON.parse(readFileSync(join(dir,'PROVENANCE.json'))).packages;
    const f=fixture(t),{name,version,lockedArchiveSha256}=pkg;
    Object.assign(f.shared,{name,version,manifest_path:resolve(process.env.SOP_KHRONOS_SOURCE,'../../../../',name+'-'+version,'Cargo.toml')});
    f.lock=Buffer.concat([f.lock,Buffer.from(`\n[[package]]\nname = "${name}"\nversion = "${version}"\nsource = "${registry}"\nchecksum = "${lockedArchiveSha256}"\n`)]);
    const plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,rust);
    const identity=()=>dependencyNoticesIdentity(packagedFiles(plan,f.lock));
    const record='VENDORED-PROVENANCE.json',vendor=JSON.parse(readFileSync(join(dir,record)));
    const rows=plan.manifest.upstream_supplements.find(s=>s.id===id).files;
    for(const file of [record,...vendor.files.map(f=>f.localFile)]){
      const path='upstream/'+id+'/'+file,entry=plan.files.find(f=>f.path===path),row=rows.find(f=>f.path===path);
      assert.deepEqual(entry.data,readFileSync(join(dir,file)));
      const hash=row.sha256;
      entry.data[1]^=1;row.sha256=createHash('sha256').update(entry.data).digest('hex');
      assert.throws(identity,/Pinned vendor (text|provenance) differs/);
      entry.data[1]^=1;row.sha256=hash;
    }
    assert(identity().upstreamSupplements.length>0);
  }
});

test('reviewed EGL header reaches real notice output and reimports with exact provenance', {skip:!process.env.SOP_KHRONOS_SOURCE}, t=>{
  const sourcePath=process.env.SOP_KHRONOS_SOURCE,source=readFileSync(sourcePath),header=extractEglHeader(source);
  assert.equal(header[0].data.length,1219);assert(header[0].data.toString().includes('Copyright (c) 2013-2017 The Khronos Group Inc.'));
  assert(header[0].data.toString().includes('THE MATERIALS ARE PROVIDED "AS IS"'));
  assert.deepEqual(header[0].data,source.subarray(0,1219));
  for(const changed of [Buffer.concat([source,Buffer.from('x')]),source.subarray(1),Buffer.from(source)]){
    if(changed.length===source.length)changed[changed.length-1]^=1;
    assert.throws(()=>extractEglHeader(changed),/source size\/hash differs/);
  }
  const f=fixture(t);f.shared.name='khronos_api';f.shared.version='3.1.0';f.shared.manifest_path=resolve(sourcePath,'../../../Cargo.toml');
  const checksum='e2db585e1d738fc771bf08a151420d3ed193d9d895a36df7f6f8a9456b911ddc';
  f.lock=Buffer.concat([f.lock,Buffer.from('\n[[package]]\nname = "khronos_api"\nversion = "3.1.0"\nsource = "'+registry+'"\nchecksum = "'+checksum+'"\n')]);
  const plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,resolve(import.meta.dirname,'../rust'));
  const prefix='upstream/khronos-api/source-headers/',paths=plan.files.filter(p=>p.path.startsWith(prefix));assert.equal(paths.length,12);
  assert.deepEqual(paths.find(p=>p.path.endsWith('header.txt')).data,header[0].data);
  const output=join(f.root,'actual-egl-notices');writeNotices(plan,output);
  assert.deepEqual(readFileSync(join(output,prefix+'egl.xml.header.txt')),header[0].data);
  const identity=()=>dependencyNoticesIdentity(packagedFiles(plan,f.lock));assert(identity().upstreamSupplements.length>0);
  const row=paths.find(p=>p.path.endsWith('header.txt')),saved=row.data;row.data=Buffer.from(saved);row.data[100]^=1;
  assert.throws(identity,/hash differs|size\/hash differs/);row.data=saved;
  const manifestRow=plan.manifest.upstream_supplements[0].files.find(f=>f.path===row.path),savedHash=manifestRow.sha256;
  row.data=Buffer.from(saved);row.data[100]^=1;manifestRow.sha256=createHash('sha256').update(row.data).digest('hex');
  assert.throws(identity,/EGL header size\/hash differs/);row.data=saved;manifestRow.sha256=savedHash;
  const provenance=paths.find(p=>p.path.endsWith('PROVENANCE.json')),savedProof=provenance.data,proofRow=plan.manifest.upstream_supplements[0].files.find(f=>f.path===provenance.path),savedProofHash=proofRow.sha256;
  provenance.data=Buffer.from(savedProof);provenance.data[30]^=1;proofRow.sha256=createHash('sha256').update(provenance.data).digest('hex');
  assert.throws(identity,/EGL source-header provenance differs/);provenance.data=savedProof;proofRow.sha256=savedProofHash;
  const completeFiles=plan.files;
  plan.files=completeFiles.filter(f=>f!==row);assert.throws(identity,/absent|size\/hash differs/);plan.files=completeFiles;
  const supplement=plan.manifest.upstream_supplements[0],allRows=supplement.files;
  for(const name of ['gl','glx','wgl','egl_angle_ext','gl_angle_ext']){
    const path=(name.endsWith('_ext')?'api_angle/scripts/':'api/xml/')+name+'.xml';
    const bytes=readFileSync(resolve(sourcePath,'../../../'+path));
    const pair=extractRegistryHeader(path,bytes);
    bytes[bytes.length-1]^=1;
    assert.throws(()=>extractRegistryHeader(path,bytes),/registry source differs/);
    for(const {relative,data} of pair){
      const file=completeFiles.find(f=>f.path==='upstream/khronos-api/'+relative);
      assert.deepEqual(readFileSync(join(output,file.path)),data);
      const rec=allRows.find(r=>r.path===file.path),hash=rec.sha256;
      file.data[20]^=1;
      rec.sha256=createHash('sha256').update(file.data).digest('hex');
      assert.throws(identity,/Registry (source header|provenance) differs/);
      file.data[20]^=1;rec.sha256=hash;
      plan.files=completeFiles.filter(f=>f!==file);supplement.files=allRows.filter(f=>f!==rec);
      assert.throws(identity,/supplement file count differs/);
      plan.files=completeFiles;supplement.files=allRows;
    }
  }
  for(const target of ['x86_64-unknown-linux-gnu','aarch64-apple-darwin']){const host=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,resolve(import.meta.dirname,'../rust'),target);assert.equal(dependencyNoticesIdentity(packagedFiles(host,f.lock),target).target,target);}

  assert(plan.manifest.release_gaps.includes(SUPPLEMENT_GAP));
  // Frozen old outputs retain their explicit source-file gap and remain verifiable.
  for(const keepEgl of [true,false]){
    const keep=f=>!['upstream/khronos-api/angle-LICENSE','upstream/khronos-api/VENDORED-PROVENANCE.json'].includes(f.path)
      &&(!f.path.startsWith(prefix)||keepEgl&&f.path.startsWith(prefix+'egl.xml.'));
    const removed=completeFiles.filter(f=>!keep(f));
    const legacy={...plan,manifest:structuredClone(plan.manifest),files:plan.files.filter(keep)};
    legacy.manifest.upstream_supplements[0].files=allRows.filter(keep);
    legacy.manifest.totals.copied_files-=removed.length;
    legacy.manifest.totals.copied_bytes-=removed.reduce((n,f)=>n+f.bytes,0);
    legacy.index=renderNoticeIndex(legacy.manifest);
    assert(dependencyNoticesIdentity(packagedFiles(legacy,f.lock)).upstreamSupplements.length>0);
  }
});

test('pinned Ash/Vulkan short notices refuse changed text, provenance and linked directories',t=>{
  const f=fixture(t),actual=resolve(import.meta.dirname,'../rust/third_party/ash-vulkan'),copy=join(f.root,'reviewed-ash');cpSync(actual,copy,{recursive:true});
  const rows=ashSourceHeaders(copy);assert.equal(rows.length,4);assert(rows.find(f=>f.relative==='source-headers/vk.xml.header.txt').data.includes(Buffer.from('SPDX-License-Identifier: Apache-2.0 OR MIT')));
  assert(rows.find(f=>f.relative==='source-headers/vulkan_core.h.header.txt').data.includes(Buffer.from('SPDX-License-Identifier: Apache-2.0')));
  for(const row of rows){const p=join(copy,row.relative);writeFileSync(p,Buffer.concat([row.data,Buffer.from('x')]));assert.throws(()=>ashSourceHeaders(copy),/Pinned Ash\/Vulkan/);writeFileSync(p,row.data);}
  const moved=join(f.root,'original-ash-headers');renameSync(join(copy,'source-headers'),moved);symlinkSync(moved,join(copy,'source-headers'),process.platform==='win32'?'junction':'dir');assert.throws(()=>ashSourceHeaders(copy),/Linked Ash source-header/);
});
test('actual Ash archive and Git provenance reach offline notice output and all host package imports',{skip:!process.env.SOP_ASH_MANIFEST},t=>{
  const f=fixture(t);f.shared.name='ash';f.shared.version='0.38.0+1.3.281';f.shared.license='MIT OR Apache-2.0';f.shared.manifest_path=process.env.SOP_ASH_MANIFEST;
  const checksum='0bb44936d800fea8f016d7f2311c6a4f97aebd5dc86f09906139ec848cf3a46f';f.lock=Buffer.concat([f.lock,Buffer.from('\n[[package]]\nname = "ash"\nversion = "0.38.0+1.3.281"\nsource = "'+registry+'"\nchecksum = "'+checksum+'"\n')]);
  const workspace=resolve(import.meta.dirname,'../rust'),plan=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,workspace),rows=plan.files.filter(p=>p.path.startsWith('upstream/ash-vulkan/source-headers/'));
  assert.equal(rows.length,4);assert(plan.manifest.third_party_crates.find(p=>p.name==='ash').texts.length===2,'installed root notices stay included');
  const output=join(f.root,'ash-notices');writeNotices(plan,output);for(const row of rows)assert.deepEqual(readFileSync(join(output,row.path)),row.data);
  const identity=()=>dependencyNoticesIdentity(packagedFiles(plan,f.lock));assert.equal(identity().upstreamSupplements[0].id,'ash-vulkan');
  for(const target of ['x86_64-unknown-linux-gnu','aarch64-apple-darwin']){const host=planNotices(Buffer.from(JSON.stringify(f.metadata)),f.lock,f.workspace,null,workspace,target);assert.equal(dependencyNoticesIdentity(packagedFiles(host,f.lock),target).target,target);}
  for(const row of rows){const before=row.data,m=plan.manifest.upstream_supplements[0].files.find(f=>f.path===row.path),hash=m.sha256;row.data=Buffer.from(before);row.data[0]^=1;m.sha256=createHash('sha256').update(row.data).digest('hex');assert.throws(identity,/Pinned Ash\/Vulkan/);row.data=before;m.sha256=hash;}
  const before=plan.files;plan.files=plan.files.filter(f=>f!==rows[0]);assert.throws(identity,/absent|size\/hash/);plan.files=before;
  assert(plan.manifest.release_gaps.includes(SUPPLEMENT_GAP));
});

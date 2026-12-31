// Fixture checks for scripts/rust-package-windows.mjs. CPU-only: nothing here runs
// the game; launcher checks substitute copies of Windows' whoami.exe and cmd.exe.
//   node --test scripts/rust-package-windows.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, symlinkSync,
  unlinkSync, writeFileSync, rmdirSync, openSync, readSync, closeSync,
} from 'node:fs';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { gzipSync } from 'node:zlib';
import {nativeBuildRecord,nativeBuildIdentity,nativeBuildVersion,checkNativeReleaseEnvironment,cleanNativeReleaseSource,nativeReleaseFlags,nativeReleasePlan,verifyNativeReleaseArtifact} from './rust-native-build-identity.mjs';
import { dirname, join, resolve } from 'node:path';
import {
  build, classifyDll, dataClosure, facadeTileIdentity, formedSedanIdentity, formedCoupeIdentity, importProblems, launcherText, nearTrafficIdentity, peInfo, safeRelative,
  sourcePathAudit, verify, walk, launchStart, archive, validateSpec, standingTransitIdentity, boatServiceIdentity, busServiceIdentity,
  fileIdentity, elevationIdentity, stopBankIdentity, requireFullStopMetadata,
} from './rust-package-windows.mjs';

const repo = resolve(import.meta.dirname, '..');
const spec = JSON.parse(readFileSync(join(repo, 'scripts/rust-windows-runtime-assets.json'), 'utf8'));
const system32 = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32');
const windows = process.platform === 'win32';
const evidence = join(repo,'.codex-attachments');
mkdirSync(evidence,{recursive:true});
const temp = mkdtempSync(join(evidence, 'package-tests-'));
// Retain these owned fixtures with the test log, including failed cases.
let n = 0;
const stamp={format:'sop-native-build/1',product:'Streets of Prague Native',native:'0.1.0',game:'v-fixture-abc123',commit:'a'.repeat(40),dirty:false};
function releaseSourceFixture(){
  const root=join(temp,`clean release source ${++n}`);mkdirSync(root);
  const files={'package.json':'{"name":"streets-of-prague"}', 'rust/Cargo.toml':'[workspace]\n[workspace.package]\nversion = "0.1.0"\n', 'rust/Cargo.lock':'version = 4\n[[package]]\nname = "cc"\nversion = "1.12.0"\n', 'rust/rust-toolchain.toml':'[toolchain]\nchannel = "1.100.1"\n', 'rust/crates/sop-native/build.rs':'// fixture only; no compilation\n'};
  for(const name of ['sop-native','sop-core','sop-world','sop-app','sop-render','sop-physics'])files[`rust/crates/${name}/Cargo.toml`]=`[package]\nname = "${name}"\nversion = "0.1.0"\n`;
  for(const [name,text]of Object.entries(files)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),text);}
  mkdirSync(join(root,'public/data/praha_now'),{recursive:true});writeFileSync(join(root,'public/data/praha_now/index.json'),'{}');
  const git=(...args)=>{const r=spawnSync('git',['-C',root,...args],{encoding:'utf8',windowsHide:true,env:{...process.env,GIT_AUTHOR_DATE:'2026-01-02T03:04:05Z',GIT_COMMITTER_DATE:'2026-01-02T03:04:05Z'}});assert.equal(r.status,0,r.stderr);return r.stdout.trim();};
  git('init','--quiet');git('add','.');git('-c','user.name=release fixture','-c','user.email=fixture@example.invalid','commit','--quiet','-m','release fixture');
  return {root,git};
}

function instructionAliasFixture(name='.claude/skills',target='../.agents/skills'){
 const f=releaseSourceFixture();f.git('config','core.symlinks','false');
 mkdirSync(join(f.root,'.agents/skills'),{recursive:true});writeFileSync(join(f.root,'.agents/skills/SKILL.md'),'Instruction fixture; not compiler input\n');
 mkdirSync(dirname(join(f.root,name)),{recursive:true});writeFileSync(join(f.root,name),target);
 f.git('add','.');const blob=f.git('hash-object','-w',name);f.git('update-index','--add','--cacheinfo','120000,'+blob+','+name);
 f.git('-c','user.name=release fixture','-c','user.email=fixture@example.invalid','commit','--quiet','-m','instruction alias');return f;
}
test('clean release authenticates only the exact tracked instruction alias',()=>{
 const f=instructionAliasFixture();
 if(windows){const source=cleanNativeReleaseSource(f.root,{});assert.deepEqual(source.metadataAliases,[{path:'.claude/skills',target:'../.agents/skills',blob:'2b7a412b8fa0fb7e985b0793321bd4e698f2b6cd',gitMode:'120000',checkoutKind:'windows-git-emulated'}]);}
 else {unlinkSync(join(f.root,'.claude/skills'));symlinkSync('../.agents/skills',join(f.root,'.claude/skills'));assert.equal(cleanNativeReleaseSource(f.root,{}).metadataAliases[0].checkoutKind,'symlink');}
 const wrong=instructionAliasFixture('.claude/skills','../../outside');assert.throws(()=>cleanNativeReleaseSource(wrong.root,{}),/symlink\/submodule/);
 const generic=instructionAliasFixture('rust/other-link');assert.throws(()=>cleanNativeReleaseSource(generic.root,{}),/symlink\/submodule/);
 const linked=instructionAliasFixture();const target=join(linked.root,'.agents/skills'),moved=join(linked.root,'instruction-target');renameSync(target,moved);symlinkSync(moved,target,windows?'junction':'dir');writeFileSync(join(linked.root,'.git/info/exclude'),'instruction-target/\n');assert.throws(()=>cleanNativeReleaseSource(linked.root,{}),/linked/);
});

test('release recipe rejects inherited policy without printing its values',()=>{
  checkNativeReleaseEnvironment({PATH:'ordinary',RUST_LOG:'info'});
  for(const key of ['RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','RUSTC_WRAPPER','CARGO_PROFILE_RELEASE_DEBUG','CFLAGS_x86_64_pc_windows_gnullvm','SOURCE_DATE_EPOCH','SOP_NATIVE_BUILD_JSON','GIT_INDEX_FILE']){
    assert.throws(()=>checkNativeReleaseEnvironment({[key]:'private-value'}),error=>error.message.includes(key)&&!error.message.includes('private-value'));
  }
});
test('release remaps preserve spaces, explicit encoding and specific-root precedence',()=>{
  const flags=nativeReleaseFlags([['C:\\build tree','/sop/source'],['C:\\build tree\\sdk','/sop/toolchain'],['D:\\cargo home','/sop/cargo']]);
  assert.deepEqual(flags.encodedRust.split('\x1f'),flags.rust);
  assert(flags.rust.includes('--remap-path-prefix=C:/build tree/sdk=/sop/toolchain'));
  assert(flags.rust.indexOf('--remap-path-prefix=C:/build tree/sdk=/sop/toolchain')>flags.rust.indexOf('--remap-path-prefix=C:/build tree=/sop/source'));
  assert(flags.shellC.includes("'-ffile-prefix-map=C:/build tree/sdk=/sop/toolchain'"));
  assert(flags.rust.includes('link-arg=-Wl,--no-insert-timestamp'));
  assert.throws(()=>nativeReleaseFlags([['C:/a','/sop/source'],['C:/a','/sop/cargo']]),/ambiguous/);
});
test('release source reads actual clean HEAD/lock/time and refuses dirty or hidden inputs',()=>{
  const f=releaseSourceFixture(),source=cleanNativeReleaseSource(f.root,{});
  assert.equal(source.commit,f.git('rev-parse','HEAD'));assert.equal(source.sourceDateEpoch,'1767323045');assert.equal(source.dirty,false);
  assert.equal(source.lockSha256,createHash('sha256').update(readFileSync(join(f.root,'rust/Cargo.lock'))).digest('hex'));
  f.git('update-index','--skip-worktree','package.json');assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/skip-worktree/);f.git('update-index','--no-skip-worktree','package.json');
  f.git('update-index','--assume-unchanged','package.json');assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/assume-unchanged/);f.git('update-index','--no-assume-unchanged','package.json');
  writeFileSync(join(f.root,'untracked.rs'),'// real untracked input');assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/dirty or has untracked/);unlinkSync(join(f.root,'untracked.rs'));
  appendFileSync(join(f.root,'rust/Cargo.lock'),'\n# changed');assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/dirty/);
});
test('release source rejects filtered lockfile bytes even when Git reports clean',()=>{
  const f=releaseSourceFixture(), lock=join(f.root,'rust/Cargo.lock');
  f.git('config','core.autocrlf','true');
  writeFileSync(lock,readFileSync(lock,'utf8').replaceAll('\n','\r\n'));
  // Refresh the index after changing the checkout size. Any changed blob
  // still fails the clean-status assertion as a staged modification.
  f.git('add','rust/Cargo.lock');
  assert.equal(f.git('status','--porcelain=v1'),'');
  assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/Cargo.lock checkout bytes/);
});
test('release source refuses sparse checkout rather than calling omitted source clean',()=>{
  const f=releaseSourceFixture();f.git('config','core.sparseCheckout','true');assert.throws(()=>cleanNativeReleaseSource(f.root,{}),/sparse/);
});
test('release plan probes real pinned tools but creates no target or Cargo output',{skip:!windows||!process.env.SOP_RELEASE_TEST_TOOLCHAIN},()=>{
  const f=releaseSourceFixture(),targetDir=join(temp,`absent release target ${++n}`);
  const opts={checkout:f.root,targetDir,toolchainRoot:process.env.SOP_RELEASE_TEST_TOOLCHAIN};
  const plan=nativeReleasePlan(opts,{});
  assert(!existsSync(targetDir));assert.equal(plan.verification.reproducibleBuildVerified,false);
  assert.equal(plan.environment.SOURCE_DATE_EPOCH,'1767323045');assert.equal(plan.environment.CC_SHELL_ESCAPED_FLAGS,'1');
  assert(plan.cargoArgs.includes('--locked')&&plan.cargoArgs.includes('--offline')&&plan.cargoArgs.includes('sop-native/rapier-physics'));
  assert(plan.toolComponents.length>0&&plan.tools.rustc.sha256.length===64);
  assert.throws(()=>nativeReleasePlan({...opts,targetDir:f.root},{}),/fresh/);
  assert.throws(()=>nativeReleasePlan({...opts,targetDir:join(f.root,'new target')},{}),/outside source/);
  mkdirSync(join(f.root,'.cargo'));writeFileSync(join(f.root,'.cargo/config.toml'),'[build]\nrustflags=[]\n');f.git('add','.');f.git('-c','user.name=fixture','-c','user.email=fixture@example.invalid','commit','--quiet','-m','fixture config');
  assert.throws(()=>nativeReleasePlan(opts,{}),/implicit Cargo configuration/);
});
test('release verification reads actual PE/stamp/path bytes, never executes or infers source',{skip:!windows},async()=>{
  const f=releaseSourceFixture(),source=cleanNativeReleaseSource(f.root,{}),exe=join(temp,`release-pe-${++n}.exe`);
  const original=readFileSync(join(system32,'whoami.exe')),peOffset=original.readUInt32LE(0x3c),base=Buffer.from(original);base.writeUInt32LE(0,peOffset+8);
  const identity={...stamp,commit:source.commit,game:source.describe};writeFileSync(exe,Buffer.concat([base,nativeBuildRecord(identity)]));
  const plan={source,expectedExecutable:exe,remappings:[{from:f.root,to:'/sop/source'}]};
  const verified=await verifyNativeReleaseArtifact(plan);assert.equal(verified.buildIdentity.dirty,false);assert.equal(verified.pe.linkTimestamp,0);assert.equal(verified.sourceCommitVerified,false);
  assert.equal(verified.sha256,createHash('sha256').update(readFileSync(exe)).digest('hex'));
  writeFileSync(exe,Buffer.concat([base,nativeBuildRecord({...identity,dirty:true})]));await assert.rejects(verifyNativeReleaseArtifact(plan),/build identity/);
  writeFileSync(exe,Buffer.concat([original,nativeBuildRecord(identity)]));await assert.rejects(verifyNativeReleaseArtifact(plan),/timestamp/);
  writeFileSync(exe,Buffer.concat([base,nativeBuildRecord(identity),Buffer.from(f.root)]));await assert.rejects(verifyNativeReleaseArtifact(plan),/host source/);
});
test('PowerShell explicit release help never reaches Cargo; normal Cargo passthrough stays intact',{skip:!windows},()=>{
  const script=join(repo,'scripts/rust.ps1');
  const help=spawnSync('pwsh',['-NoProfile','-File',script,'native-release-plan','--help'],{encoding:'utf8',windowsHide:true,timeout:30000});assert.equal(help.status,0,help.stderr);assert.match(help.stdout,/CLEAN_FULL_CHECKOUT/);
  if(existsSync(join(repo,'.local-rust/cargo/bin/cargo.exe')))return; // optional local toolchain owns this normal path
  const fake=join(temp,`cargo passthrough ${++n}`);mkdirSync(fake);copyFileSync(join(system32,'cmd.exe'),join(fake,'cargo.exe'));
  const passthrough=spawnSync('pwsh',['-NoProfile','-File',script,'/d','/c','exit','17'],{encoding:'utf8',windowsHide:true,timeout:30000,env:{...process.env,PATH:`${fake};${process.env.PATH??process.env.Path}`}});assert.equal(passthrough.status,17,passthrough.stderr);
});
test('Native build identity authenticates one bounded canonical record without executing input',()=>{
  const record=nativeBuildRecord(stamp);
  assert.equal(record.length,1024);assert.deepEqual(nativeBuildIdentity(Buffer.concat([Buffer.from('ordinary PE data'),record])),stamp);
  assert.equal(nativeBuildIdentity(Buffer.from('no build stamp')),null);
  assert.throws(()=>nativeBuildIdentity(Buffer.concat([record,record])),/multiple/);
  assert.throws(()=>nativeBuildIdentity(record.subarray(0,1000)),/incomplete/);
  const bad=Buffer.from(record);bad[900]=1;assert.throws(()=>nativeBuildIdentity(bad),/padding/);
  assert.throws(()=>nativeBuildRecord({...stamp,commit:'not a source hash'}),/source identity/);
  assert.throws(()=>nativeBuildRecord({...stamp,private_path:'C:/private'}),/schema/);
  const unknown={...stamp,game:null,commit:null,dirty:null};assert.deepEqual(nativeBuildIdentity(nativeBuildRecord(unknown)),unknown);
});
test('full Praha checks the combined stop identity independently of file names', () => {
  assert.throws(() => requireFullStopMetadata('7ad11ceaef6cf4ca139bc53e5c10f8575cb7e9375a8ef85356c2dab3cbd7fbcf'), /combined bus and tram/);
  // The full Windows package pins the December edition of the combined bank.
  assert.throws(() => requireFullStopMetadata('951a8143fc29bd86eeae1f22366843b1cbc7e5f3766ec0578be433334c578888'), /combined bus and tram/);
  requireFullStopMetadata('662561d2a1ac1e42aeb9c65ca81161108e9c03c78eb287808d75f506ac0917dc');
});

test('full play cannot silently shed a family, bank or presentation group', () => {
  const load = () => JSON.parse(readFileSync(join(repo,'scripts/rust-windows-full-runtime-assets.json')));
  const withoutWaiting = load();
  const play = withoutWaiting.launchers[0];
  play.args = play.args.filter(a => a !== '--stop-waiting');
  assert.throws(() => validateSpec(withoutWaiting), /missing --stop-waiting/);
  const unused = load();
  const launcher = unused.launchers[0];
  launcher.prepared = launcher.prepared.filter(n => n !== 'formedCoupe');
  assert.throws(() => validateSpec(unused), /missing preparation formedCoupe/);
  const partial = load();
  const extra = structuredClone(partial.launchers[0]);
  extra.file = 'extra.cmd';
  partial.launchers.push(extra);
  partial.launchers[0].groups = extra.groups.filter(g => g !== 'missionDialog');
  assert.throws(() => validateSpec(partial), /full play launcher missing public/);
});

test('full Native catalogue includes all admitted body portraits, roles and installed presentation inputs',()=>{
  const full=validateSpec(JSON.parse(readFileSync(join(repo,'scripts/rust-windows-full-runtime-assets.json'))));
  assert.equal(full.profile,'full-city');
  const files=new Set(Object.values(full.groups).flatMap(g=>g.files));
  assert.equal(full.groups.characters.files.filter(f=>f.startsWith('rocketbox/')).length,14);
  assert.equal(full.groups.characters.files.filter(f=>f.startsWith('portraits/')).length,28);
  const source=readFileSync(join(repo,'rust/crates/sop-render/src/start_poster.rs'),'utf8');
  const posters=[...source.matchAll(/path: "((?:portraits|skylines|start)[/][^"]+[.]webp)"/g)].map(m=>m[1]);
  assert.equal(posters.length,29);
  const nativeSites=JSON.parse(readFileSync(join(repo,'rust/assets/landmark-sites-native.json')));
  const infrastructure=JSON.parse(readFileSync(join(repo,'assets/infrastructure/placements.json')));
  nativeSites.models.push(...infrastructure.models);
  nativeSites.placed.push(...infrastructure.placed);
  const pinnedSites=JSON.parse(readFileSync(join(repo,'rust/assets/landmark-sites-e0af0444.json')));
  const landmarks=nativeSites.models.map(model=>model.file);
  const names=nativeSites.models.map(model=>model.name).sort();
  assert.equal(new Set(names).size,names.length,'duplicate native landmark');
  assert(!pinnedSites.models.some(model=>names.includes(model.name)),'native landmark shadows a pinned placement');
  assert.deepEqual(nativeSites.placed.map(site=>site.name).sort(),names,'unpaired native landmark placement');
  for(const file of landmarks)assert.deepEqual(full.assetIdentity[file],fileIdentity(join(repo,'public',file)),file);
  for(const file of [...posters,...landmarks,'street-pigeon.glb','rocketbox/crowd.bin.gz','rocketbox/crowd.webp']){
    for(const launcher of full.launchers)assert(launcher.groups.some(g=>full.groups[g].files.includes(file)),file);
  }
  assert.equal(full.groups.missionDialog.files.length,10);
  for(const id of ['courier','driver','paramedic-f','conductor','foreman','mechanic','barmaid','bouncer'])assert(files.has('portraits/'+id+'.webp'));
  assert(files.has('skylines/hradcany.webp')&&files.has('portraits/cast.json'));
  assert(full.launchers.every(l=>l.groups.includes('missionDialog')));
  for(const file of ['ironwork.webp','ironwork-normal.webp','hradcany-horizon.glb','hradcany-lights.webp','city-landmarks/zizkov.glb','charles-arches.glb','helicopters.glb','rocketbox/medic-female-adult-05.ktx2','rocketbox/fire-male-adult-17.ktx2','rocketbox/dustman-male-adult-10.ktx2','audio/body-2.m4a'])assert(files.has(file),file);
  for(const file of files){assert.match(full.assetIdentity[file].sha256,/^[a-f0-9]{64}$/);assert(full.assetIdentity[file].bytes>0);}
  assert.equal(full.requiredPreparations.length,8);
  assert(full.launchers[0].args.includes('--rapier-r2'));
  assert.equal(spec.launchers[0].args.includes('--police'),false,'legacy preview remains selectable');
  const text=launcherText(full.launchers[0],'ujezd_now',[],null,{departures:'public/data/praha_now'});
  assert(text.includes('--data "public\\data\\ujezd_now"'));
  assert(text.includes('--departures "public\\data\\praha_now"'));
  assert.throws(()=>launcherText(full.launchers[0],'ujezd_now',[],null,{departures:'../private'}),/relative path/);
});

test('only the pinned optional shop textures can accompany a portable build', {skip: !windows}, () => {
  const f = fixture(), out = join(f.out, 'shop preview');
  const name = 'shop-textures-v1.bc3', path = join(f.root, name);
  put(path, 'unrelated upload bytes');
  assert.throws(() => build({...f.opts, out, shopTextures: path}), /shop texture revision mismatch/);
  assert(!existsSync(out));
  build({...f.opts, out});
  const file = join(out, 'package-manifest.json'), manifest = JSON.parse(readFileSync(file));
  assert(!manifest.files.some(row => row.path === name));
  copyFileSync(path, join(out, name));
  manifest.files.push({path: name, role: 'asset', ...fileIdentity(path)});
  put(file, JSON.stringify(manifest));
  assert.throws(() => verify(out), /shop texture revision mismatch/);
});

test('dry package plan hashes complete inputs but creates no package or archive',{skip:!windows},()=>{
  const f=fixture(),out=join(f.out,'Dry planned preview');
  // The sparse test checkout may omit licence sources; use the explicit real
  // repository for its immutable existing notices, never copy its game data.
  const actualRepo=process.env.SOP_PACKAGE_TEST_REPO??repo;
  const before=fileIdentity(f.exe);
  const plan=build({...f.opts,repo:actualRepo,out,dryRun:true});
  assert.equal(plan.ok,true);assert.equal(plan.dryRun,true);assert.equal(plan.outputCreated,false);
  assert.deepEqual({bytes:plan.binary.bytes,sha256:plan.binary.sha256},before);
  assert(plan.files.some(r=>r.path==='public/data/ujezd_now/tiles/0_1.levels.bin.gz'));
  assert(plan.files.some(r=>r.path==='play.cmd'));assert(plan.files.every(r=>/^[a-f0-9]{64}$/.test(r.sha256)));
  assert(!existsSync(out));assert(!existsSync(out+'.zip'));
  const cli=spawnSync(process.execPath,[join(repo,'scripts/rust-package.mjs'),'build','--binary',f.exe,'--public',f.pub,'--data',f.data,'--repo',actualRepo,'--out',out,'--dry-run'],{encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:2<<20});
  assert.equal(cli.status,0,cli.stdout+cli.stderr);assert.equal(JSON.parse(cli.stdout).dryRun,true);assert(!existsSync(out));
  assert.throws(()=>build({...f.opts,repo:actualRepo,out,dryRun:true,zip:true}),/cannot create an archive/);
  unlinkSync(join(f.data,'tiles/0_1.levels.bin.gz'));
  assert.throws(()=>build({...f.opts,repo:actualRepo,out,dryRun:true}),/required runtime files/);
  assert(!existsSync(out));assert.deepEqual(fileIdentity(f.exe),before);
});

test('country input gate rejects noncanonical or corrupt real-cell transport without inventing elevation',()=>{
  assert.throws(()=>elevationIdentity('13_1_2.png',Buffer.alloc(1)),/canonical Source/);
  assert.throws(()=>elevationIdentity('12_4096_2.png',Buffer.alloc(1)),/canonical Source/);
  assert.throws(()=>elevationIdentity('12_01_2.png',Buffer.alloc(1)),/canonical Source/);
  assert.throws(()=>elevationIdentity('12_1_2.png',Buffer.alloc(1)),/PNG/);
});
const completeStopBank=process.env.SOP_STOP_BANK;
const stopData=process.env.SOP_STOP_DATA;
test('actual complete stop bank authenticates immutable metadata and every compressed image range',{skip:!completeStopBank||!stopData},()=>{
  const raw=readFileSync(join(completeStopBank,'stop-bank-v2.json'));
  const images=join(completeStopBank,'stop-images-v2.bin');
  // One bounded range at a time; no data copies or decoded image bank.
  const fd=openSync(images,'r');
  try{
    const identity=stopBankIdentity(raw,(offset,n)=>{const bytes=Buffer.alloc(n);assert.equal(readSync(fd,bytes,0,n,offset),n);return bytes;},readFileSync(join(stopData,'buses.json')),JSON.parse(readFileSync(join(stopData,'index.json'))));
    if(JSON.parse(raw).tram){
      assert.equal(identity.signs,3722);
      assert.equal(identity.tramSigns,620);
      assert.equal(identity.tramCatalogSha256,'7a03cd482a0f20f4373db204cb29714cb092d74a4d1f1d34fab548b4e87227f4');
    }else assert.equal(identity.signs,3102);
    assert.equal(identity.imagesBytes,fileIdentity(images).bytes);
    assert.throws(()=>stopBankIdentity(Buffer.concat([raw,Buffer.from(' ')]),()=>{throw Error('must refuse before range read');},null,null),/metadata identity/);
  }finally{closeSync(fd);}
});
test('Native supplied-executable identity is carried into package and rederived at verification',{skip:!windows},()=>{
  const f=fixture();appendFileSync(f.exe,nativeBuildRecord(stamp));const out=join(f.out,'Stamped preview');
  const built=build({...f.opts,out,sourceCommit:stamp.commit});assert.deepEqual(built.binaryBuildIdentity,stamp);
  const file=join(out,'package-manifest.json'),m=JSON.parse(readFileSync(file,'utf8'));
  assert.deepEqual(m.binary.buildIdentity,stamp);assert.equal(m.binary.sourceCommitVerified,false);assert.equal(m.binary.version,nativeBuildVersion(stamp));
  assert.equal(verify(out).ok,true);
  m.binary.sourceCommit='b'.repeat(40);writeFileSync(file,JSON.stringify(m));assert.throws(()=>verify(out),/source commit differs/);
  m.binary.sourceCommit=stamp.commit;m.binary.buildIdentity={...stamp,dirty:true};writeFileSync(file,JSON.stringify(m));assert.throws(()=>verify(out),/build identity differs/);
  const refused=join(f.out,'Wrong claimed commit');assert.throws(()=>build({...f.opts,out:refused,sourceCommit:'b'.repeat(40)}),/claimed source commit differs/);assert(!existsSync(refused));
});
test('Native unknown or unstamped executable never inherits the packaging checkout identity',{skip:!windows},()=>{
  const f=fixture();const plain=join(f.out,'Unknown legacy');build({...f.opts,out:plain});
  const a=JSON.parse(readFileSync(join(plain,'package-manifest.json'),'utf8'));assert.equal(a.binary.buildIdentity,null);assert.equal(a.binary.sourceCommit,null);assert.equal(a.binary.sourceCommitVerified,false);
  const unknown={...stamp,game:null,commit:null,dirty:null};appendFileSync(f.exe,nativeBuildRecord(unknown));const out=join(f.out,'Explicit unknown');build({...f.opts,out});
  const b=JSON.parse(readFileSync(join(out,'package-manifest.json'),'utf8'));assert.deepEqual(b.binary.buildIdentity,unknown);assert.equal(b.binary.sourceCommit,null);assert.equal(verify(out).ok,true);
});
const noticeSource=process.env.SOP_DEPENDENCY_NOTICES;
function noticeFixture() {
  const f=fixture(),notices=join(f.root,'notices');mkdirSync(notices);
  for(const file of walk(realpathSync(noticeSource))) put(join(notices,file.rel),readFileSync(file.path));
  const original=readFileSync(join(notices,'notices-manifest.json'));
  return {...f,notices,noticeManifest:JSON.parse(original),noticeOriginal:original};
}

test('optional offline inventory keeps manual notices, missing-text gaps and legacy omission', {skip:!windows||!noticeSource},()=>{
  const f=noticeFixture(),out=join(f.out,'Notices preview & 1');
  const sourceHash=createHash('sha256').update(f.noticeOriginal).digest('hex');
  const result=build({...f.opts,out,dependencyNotices:f.notices});
  assert.equal(result.dependencyNotices.copiedFiles,f.noticeManifest.totals.copied_files);assert.equal(result.dependencyNotices.copiedBytes,f.noticeManifest.totals.copied_bytes);
  assert.equal(result.dependencyNotices.files,f.noticeManifest.totals.copied_files+3);assert.deepEqual(result.dependencyNotices.missingLicenses,f.noticeManifest.missing_licenses);
  const vendors=f.noticeManifest.third_party_crates.filter(c=>c.source==='vendored').map(c=>({name:c.name,version:c.version,provenance:c.provenance}));
  if(vendors.length)assert.deepEqual(result.dependencyNotices.vendoredSources,vendors);
  for(const id of result.dependencyNotices.missingLicenses)assert(result.gaps.includes(`Missing installed Rust crate licence text: ${id}.`));
  const m=JSON.parse(readFileSync(join(out,'package-manifest.json')));
  assert(m.files.filter(f=>f.role==='dependency-notice').every(f=>f.path.startsWith('third-party/rust/')));
  assert(!JSON.stringify(m).includes(f.root));assert(!JSON.stringify(m).includes(noticeSource));
  for(const l of spec.licenceFiles)assert(existsSync(join(out,l.to)),'existing manual credit removed');
  assert.deepEqual(readFileSync(join(out,'third-party/rust/notices-manifest.json')),f.noticeOriginal);
  assert.equal(verify(out).ok,true);
  const packed=archive(out);assert.deepEqual(packed.dependencyNotices,result.dependencyNotices);
  const cliOut=join(f.out,'CLI notices & 1');
  const cli=spawnSync(process.execPath,[join(repo,'scripts/rust-package-windows.mjs'),'build','--binary',f.exe,'--public',f.pub,'--data',f.data,'--out',cliOut,`--dependency-notices=${f.notices}`],
    {encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:2<<20});
  assert.equal(cli.status,0,cli.stdout+cli.stderr);assert.equal(JSON.parse(cli.stdout).dependencyNotices.files,f.noticeManifest.totals.copied_files+3);
  const plain=join(f.out,'Legacy without optional inventory');build({...f.opts,out:plain});
  const p=JSON.parse(readFileSync(join(plain,'package-manifest.json')));
  assert(!('dependencyNotices'in p));assert(!existsSync(join(plain,'third-party/rust')));
  assert(p.gaps.includes('Third-party Rust crate licence aggregation remains release work.'));
  assert.equal(createHash('sha256').update(readFileSync(join(noticeSource,'notices-manifest.json'))).digest('hex'),sourceHash);
});

test('actual inventory refuses tamper/traversal/private/extra/link inputs before output', {skip:!windows||!noticeSource},()=>{
  const f=noticeFixture(),manifestPath=join(f.notices,'notices-manifest.json');
  const first=f.noticeManifest.third_party_crates.flatMap(c=>c.texts)[0],textPath=join(f.notices,first.path),text=readFileSync(textPath);
  let serial=0;
  const refuse=(pattern)=>{const out=join(f.out,`refused-${++serial}`);assert.throws(()=>build({...f.opts,out,dependencyNotices:f.notices}),pattern);assert(!existsSync(out));};
  appendFileSync(textPath,'tamper');refuse(/notice size\/hash mismatch/);writeFileSync(textPath,text);
  writeFileSync(textPath,Buffer.alloc((1<<20)+1));refuse(/file exceeds/);writeFileSync(textPath,text);
  for(const [mutate,pattern]of[
    [m=>m.target='x86_64-unknown-linux-gnu',/target\/collection/],
    [m=>m.missing_licenses=[],/missing-license list/],
    [m=>m.cargo_lock_sha256='0'.repeat(64),/checkout Cargo.lock/],
    [m=>m.third_party_crates[0].texts[0].path='crates/x/../../private',/relative path/],
    [m=>m.private_path='C:/Users/private/profile',/private path/],
  ]){const m=structuredClone(f.noticeManifest);mutate(m);writeFileSync(manifestPath,JSON.stringify(m));refuse(pattern);writeFileSync(manifestPath,f.noticeOriginal);}
  put(join(f.notices,'extra.txt'),'extra');refuse(/extra\/missing dependency/);unlinkSync(join(f.notices,'extra.txt'));
  mkdirSync(join(f.notices,'empty-extra'));refuse(/extra empty/);rmdirSync(join(f.notices,'empty-extra'));
  put(join(f.notices,'.env'),'TOKEN=not-shipped');refuse(/refusing to package/);unlinkSync(join(f.notices,'.env'));
  const privateDir=join(f.root,'private');mkdirSync(privateDir);
  symlinkSync(privateDir,join(f.notices,'linked'),'junction');refuse(/link or junction/);
});

test('verify rederives actual inventory despite changed outer hashes and cannot omit review gaps', {skip:!windows||!noticeSource},()=>{
  const f=noticeFixture(),out=join(f.out,'Verify notices');build({...f.opts,out,dependencyNotices:f.notices});
  const outerPath=join(out,'package-manifest.json'),original=JSON.parse(readFileSync(outerPath));
  const first=f.noticeManifest.third_party_crates.flatMap(c=>c.texts)[0],target=join(out,'third-party/rust',first.path),bytes=readFileSync(target);
  appendFileSync(target,'changed');
  const changed=structuredClone(original),row=changed.files.find(f=>f.path===`third-party/rust/${first.path}`),actual=readFileSync(target);
  row.bytes=actual.length;row.sha256=createHash('sha256').update(actual).digest('hex');writeFileSync(outerPath,JSON.stringify(changed));
  assert.throws(()=>verify(out),/dependency notice size\/hash mismatch/);
  writeFileSync(target,bytes);writeFileSync(outerPath,JSON.stringify(original));
  const noGaps=structuredClone(original);noGaps.gaps=noGaps.gaps.filter(g=>!g.startsWith('Missing installed Rust crate'));
  writeFileSync(outerPath,JSON.stringify(noGaps));assert.throws(()=>verify(out),/missing dependency review gap/);
  writeFileSync(outerPath,JSON.stringify(original));assert.equal(verify(out).ok,true);
  mkdirSync(join(out,'third-party/rust','empty-extra'));assert.throws(()=>verify(out),/extra empty/);
});

function put(path, bytes = 'fixture') {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, bytes);
}

/** Small source tree: a real system x64 PE as the binary, a two-tile map and the public files. */
function fixture() {
  const root = join(temp, `case ${++n}`);
  const exe = join(root, 'bin', 'sop-native.exe');
  mkdirSync(dirname(exe), { recursive: true });
  copyFileSync(join(system32, 'hostname.exe'), exe);
  const data = join(root, 'public', 'data', 'ujezd_now');
  const index = { format: 2, area: 'ujezd', built: 'fixture', pipeline: 'fixture', gzip: true, tiles: [[0, 0, 1, 1], [0, 1, 1, 1]], terrain: { structures: ['0_1'] } };
  put(join(data, 'index.json'), JSON.stringify(index));
  put(join(data, 'footfall.json'), '{}');
  put(join(data, 'footfall.png'));
  put(join(data, 'lines.json'), '{"lines":[]}');
  put(join(data, 'metro.json'), '{"lines":[]}');
  put(join(data, 'tiles/0_0.json'), JSON.stringify({ ipr: { n: 1 } }));
  put(join(data, 'tiles/0_0.height.bin.gz'));
  put(join(data, 'tiles/0_0.ipr.bin.gz'));
  put(join(data, 'tiles/0_1.json'), JSON.stringify({ ipr: null }));
  put(join(data, 'tiles/0_1.height.bin.gz'));
  put(join(data, 'tiles/0_1.levels.bin.gz'));
  put(join(data, 'addresses/a.json'), '[]');
  const pub = join(root, 'public');
  const files = new Set([...spec.publicLicenceFiles, ...Object.values(spec.groups).flatMap((g) => g.files)]);
  for (const f of files) put(join(pub, f), `asset ${f}`);
  put(join(pub, 'unrelated.glb'), 'not needed');
  const out = join(root, 'out');
  mkdirSync(out);
  return { root, exe, data, pub, out, opts: { binary: exe, public: pub, data, repo } };
}

test('classifies DLLs and refuses non-system imports', () => {
  assert.equal(classifyDll('KERNEL32.dll'), 'system');
  assert.equal(classifyDll('api-ms-win-crt-heap-l1-1-0.dll'), 'system');
  assert.equal(classifyDll('vulkan-1.dll'), 'driver');
  assert.equal(classifyDll('VCRUNTIME140.dll'), 'vc-runtime');
  assert.equal(classifyDll('libunwind.dll'), 'mingw-runtime');
  assert.equal(classifyDll('mystery.dll'), 'unclassified');
  const info = { imports: [{ dll: 'KERNEL32.dll', class: 'system' }, { dll: 'VCRUNTIME140.dll', class: 'vc-runtime' }], delayImports: [] };
  assert.equal(importProblems(info).length, 1);
  assert.throws(() => peInfo(Buffer.from('not a PE file at all, just text....................................')), /not a PE/);
});

test('reads PE imports of a real Windows executable', { skip: !windows }, () => {
  const info = peInfo(readFileSync(join(system32, 'hostname.exe')));
  assert.equal(info.format, 'PE32+');
  assert.ok(info.imports.some((i) => /kernel32|api-ms-win/i.test(i.dll)));
  assert.deepEqual(importProblems(info), []);
});

test('rejects traversal and unsafe relative paths', () => {
  for (const bad of ['../x', 'a/../b', '/abs', 'C:/x', 'a\\b', 'a//b', 'x.', 'a/ b ', 'f:stream', '', 'AUX.txt','a/COM1','NUL','a/line\nbreak']) assert.throws(() => safeRelative(bad), /invalid relative path/);
  assert.equal(safeRelative('public/data/ujezd_now/tiles/0_0.json'), 'public/data/ujezd_now/tiles/0_0.json');
});

test('map closure follows the native tile readers', () => {
  const index = { format: 2, gzip: true, tiles: [[0, 0], [2, 1]], tin: { tiles: ['2_1'] }, terrain: { structures: ['0_0'] } };
  const tiles = { 'tiles/0_0.json': { ipr: {} }, 'tiles/2_1.json': { ipr: null } };
  assert.deepEqual(dataClosure(index, (r) => tiles[r]), [
    'tiles/0_0.json', 'tiles/0_0.height.bin.gz', 'tiles/0_0.ipr.bin.gz', 'tiles/0_0.levels.bin.gz',
    'tiles/2_1.json', 'tiles/2_1.height.bin.gz', 'tiles/2_1.tin.bin.gz',
  ]);
  assert.throws(() => dataClosure({ format: 1, tiles: [] }, () => null), /format 2/);
});

test('survey closure follows packed and inline passage banks',()=>{
  const index={format:2,tiles:[[0,0],[1,0]]};
  const rows=dataClosure(index,rel=>rel.endsWith('.json')
    ? {nativePaint:{},passages:[{}]} : {packed:rel.includes('0_0')?{}:null});
  assert.deepEqual(rows.filter(r=>r.includes('.passages.')),[
    'tiles/0_0.passages.json.gz','tiles/0_0.passages.bin.gz','tiles/1_0.passages.json.gz'
  ]);
});

test('full-city closure remains bounded and start uses exact indexed coverage',()=>{
  const index={format:2,tiles:Array.from({length:5000},(_,i)=>[i,0]),tin:{tiles:['4999_0']},tile:250,origin:[100,100],size:[1250000,250]};
  const rows=dataClosure(index,()=>({ipr:null}));assert.equal(rows.length,10001);
  assert(rows.includes('tiles/4999_0.tin.bin.gz'));
  assert.deepEqual(launchStart(index,'-50.5,20.25'),{at:[-50.5,20.25],tile:[0,0]});
  for(const v of ['NaN,0','0,Infinity','0,0,1','0&x,0','0,0\n',[],[NaN,0],[1e8,0]])assert.throws(()=>launchStart(index,v),/start/);
  assert.throws(()=>launchStart(index,[-100.01,0]),/extent/);
  assert.throws(()=>launchStart({...index,tiles:[[1,0]]},[0,0]),/indexed/);
  assert.throws(()=>dataClosure({...index,tiles:Array.from({length:16385},(_,i)=>[i,0])},()=>null),/tile count/);
});

test('versioned launcher start is rederived from copied map and cannot be changed in the manifest alone',{skip:!windows},()=>{
  const f=fixture(),index=JSON.parse(readFileSync(join(f.data,'index.json')));
  Object.assign(index,{origin:[0,0],size:[250,500],tile:250});
  put(join(f.data,'index.json'),JSON.stringify(index));
  const out=join(f.out,'Indexed map launch & 1');build({...f.opts,out,start:'5,5'});
  assert.equal(verify(out).ok,true);
  assert(readFileSync(join(out,'play.cmd'),'utf8').includes('--at=5,5'));
  const path=join(out,'package-manifest.json'),m=JSON.parse(readFileSync(path));
  assert.equal(m.schema,'sop-windows-portable-preview/3');
  assert.deepEqual(m.data.start,{at:[5,5],tile:[0,0]});
  m.data.start={at:[5,255],tile:[0,1]};writeFileSync(path,JSON.stringify(m));
  assert.throws(()=>verify(out),/launcher .* differs/);
  const refused=join(f.out,'Out of map');assert.throws(()=>build({...f.opts,out:refused,start:'-1,5'}),/extent/);assert(!existsSync(refused));
});

test('verified archive excludes exercised local profile and refuses existing ZIP',{skip:!windows},()=>{
  const f=fixture(),out=join(f.out,'Archive (tested) & 1');build({...f.opts,out});
  put(join(out,'profile','private-save.json'),'PRIVATE NOT FOR DISTRIBUTION');
  const result=archive(out);assert(result.zip.sha256.match(/^[a-f0-9]{64}$/));
  const tar=join(system32,'tar.exe'),listing=spawnSync(tar,['-t','-f',result.zip.path],{encoding:'utf8',windowsHide:true});
  assert.equal(listing.status,0,listing.stderr);assert(!listing.stdout.includes('profile/'));assert(!listing.stdout.includes('private-save'));
  assert(listing.stdout.includes('package-manifest.json')&&listing.stdout.includes('sop-native.exe'));
  assert.throws(()=>archive(out),/zip already exists/);
  assert.equal(readFileSync(join(out,'profile','private-save.json'),'utf8'),'PRIVATE NOT FOR DISTRIBUTION');
});

test('launchers only use plain flags and safe map names', () => {
  assert.throws(() => launcherText({ title: 't', args: ['--x', '& del *'] }, 'ujezd_now'), /plain flag/);
  assert.throws(() => launcherText({ title: 't', args: ['--stream'] }, 'a&b'), /unsafe/);
  const text = launcherText(spec.launchers[0], 'ujezd_now');
  assert.match(text, /^@echo off\r\n/);
  assert.match(text, /"%~dp0sop-native\.exe" --stream --source-atmosphere --assets "public" --data "public\\data\\ujezd_now" --save-dir "profile" %\*/);
  assert.doesNotMatch(text, /\(\s*\r\n/, 'no parenthesised blocks that a ) in the folder name could break');
});

test('builds, verifies and detects tampering', () => {
  const f = fixture();
  const out = join(f.out, 'Streets of Prague (preview) & co');
  const claimed='0123456789abcdef0123456789abcdef01234567';
  const result = build({ ...f.opts, out, sourceCommit: claimed });
  assert.equal(result.ok, true);
  const manifest = JSON.parse(readFileSync(join(out, 'package-manifest.json'), 'utf8'));
  assert.equal(manifest.binary.sourceCommit, claimed);
  assert.equal(manifest.binary.sourceCommitVerified, false);
  assert.equal(manifest.data.tiles, 2);
  assert.ok(manifest.files.every((x) => /^[0-9a-f]{64}$/.test(x.sha256)));
  assert.ok(manifest.files.some((x) => x.path === 'public/data/ujezd_now/addresses/a.json'));
  assert.ok(!existsSync(join(out, 'public/unrelated.glb')), 'only declared public files are packaged');
  assert.ok(!JSON.stringify(manifest).includes(temp), 'no local absolute paths in the manifest');
  // A writable profile created by the launcher is not part of the artifact.
  put(join(out, 'profile/autosave.json'), '{}');
  assert.equal(verify(out).ok, true);
  appendFileSync(join(out, 'public/audio/amb-night.m4a'), 'x');
  assert.throws(() => verify(out), /hash mismatch public\/audio\/amb-night\.m4a/);
  put(join(out, 'extra.txt'), 'x');
  assert.throws(() => verify(out), /unlisted file extra\.txt/);
  unlinkSync(join(out, 'public/data/ujezd_now/tiles/0_1.levels.bin.gz'));
  assert.throws(() => verify(out), /missing public\/data\/ujezd_now\/tiles\/0_1\.levels\.bin\.gz/);
});

test('refuses an existing output without touching it', () => {
  const f = fixture();
  const out = join(f.out, 'existing');
  put(join(out, 'keep.txt'), 'mine');
  assert.throws(() => build({ ...f.opts, out }), /already exists/);
  assert.equal(readFileSync(join(out, 'keep.txt'), 'utf8'), 'mine');
  assert.throws(() => build({ ...f.opts, out: `${f.out}/a/../b` }), /\.\. segments/);
  assert.throws(() => build({ ...f.opts, out: join(f.root, 'missing-parent', 'x') }), /parent directory does not exist/);
});

test('refuses missing assets and incomplete maps before writing', () => {
  let f = fixture();
  unlinkSync(join(f.pub, 'rocketbox/male-adult-07.glb'));
  let out = join(f.out, 'pkg');
  assert.throws(() => build({ ...f.opts, out }), /missing[\s\S]*public\/rocketbox\/male-adult-07\.glb/);
  assert.ok(!existsSync(out));
  f = fixture();
  unlinkSync(join(f.data, 'tiles/0_0.ipr.bin.gz'));
  out = join(f.out, 'pkg');
  assert.throws(() => build({ ...f.opts, out }), /data\/tiles\/0_0\.ipr\.bin\.gz/);
  assert.ok(!existsSync(out));
  f = fixture();
  unlinkSync(join(f.data, 'footfall.png'));
  assert.throws(() => build({ ...f.opts, out: join(f.out, 'pkg') }), /data\/footfall\.png/);
});
test('requires genuine map-side mission input and preserves its authenticated bytes', () => {
  const f = fixture(), out = join(f.out, 'Mission inputs');
  const lines = Buffer.from('{"lines":[],"fixture":"complete source input supplied by caller"}');
  writeFileSync(join(f.data, 'lines.json'), lines);
  const result = build({ ...f.opts, out });
  assert.equal(result.ok, true);
  const m = JSON.parse(readFileSync(join(out, 'package-manifest.json')));
  const row = m.files.find(f => f.path === 'public/data/ujezd_now/lines.json');
  assert.equal(row.role, 'data');
  assert.equal(row.bytes, lines.length);
  assert.equal(row.sha256, createHash('sha256').update(lines).digest('hex'));
  assert.deepEqual(readFileSync(join(out, row.path)), lines);
  assert(!existsSync(join(out, 'public/lines.json')), 'mission reader uses --data, not public root');
  unlinkSync(join(f.data, 'lines.json'));
  const refused = join(f.out, 'Missing mission input');
  assert.throws(() => build({ ...f.opts, out: refused }), /data\/lines\.json/);
  assert(!existsSync(refused));
});

test('refuses overlapping, linked and forbidden inputs', () => {
  let f = fixture();
  assert.throws(() => build({ ...f.opts, out: join(f.data, 'pkg') }), /overlaps (data|public)/);
  assert.throws(() => build({ ...f.opts, out: join(f.pub, 'pkg') }), /overlaps public/);
  f = fixture();
  mkdirSync(join(f.data, 'node_modules'));
  assert.throws(() => build({ ...f.opts, out: join(f.out, 'pkg') }), /refusing to package node_modules/);
  if (windows) {
    f = fixture();
    symlinkSync(join(f.root, 'bin'), join(f.data, 'linked'), 'junction');
    assert.throws(() => build({ ...f.opts, out: join(f.out, 'pkg') }), /refusing link or junction/);
    f = fixture();
    const target = join(f.root, 'elsewhere');
    mkdirSync(target);
    symlinkSync(target, join(f.out, 'via'), 'junction');
    assert.throws(() => build({ ...f.opts, out: join(f.out, 'via', 'pkg') }), /link or junction/);
    assert.ok(!existsSync(join(target, 'pkg')));
  }
});

/** Run a launcher the way Explorer does, with a stub in place of the game. */
function runLauncher(dir, file, stub) {
  copyFileSync(join(system32, stub), join(dir, 'sop-native.exe'));
  return spawnSync(process.env.ComSpec ?? 'cmd.exe', ['/d', '/s', '/c', `""${join(dir, file)}" --mute"`], {
    windowsVerbatimArguments: true, input: stub==='cmd.exe' ? '@cd\r\nexit 0\r\n' : '', encoding: 'utf8', timeout: 30000,
  });
}

test('launchers work from a folder with spaces, parentheses and &', { skip: !windows }, () => {
  const f = fixture();
  const out = join(f.out, 'Program Files (x86) & Co');
  build({ ...f.opts, out });
  // whoami rejects the game's flags: the failure path must report the exit code and keep the log.
  const failed = runLauncher(out, 'play.cmd', 'whoami.exe');
  assert.equal(failed.status, 1, failed.stdout + failed.stderr);
  assert.match(failed.stdout, /exited with code 1/);
  const log = readFileSync(join(out, 'profile', 'last-run.log'), 'utf8');
  assert.ok(log.length>0,'failure output was redirected to the portable profile log');
  // cmd.exe with stdin at EOF exits 0: the success path returns without pausing.
  const ok = runLauncher(out, 'play-city-life.cmd', 'cmd.exe');
  assert.equal(ok.status, 0, ok.stdout + ok.stderr);
  assert.doesNotMatch(ok.stdout, /exited with code/);
  assert.ok(existsSync(join(out, 'profile', 'last-run.log')));
  assert.ok(readFileSync(join(out,'profile','last-run.log'),'utf8').includes(out),'stub runs from the quoted package folder');
});

test('bounds empty-directory enumeration and rejects intermediate public junctions', {skip:!windows},()=>{
  const f=fixture();
  const empty=join(f.root,'empty');mkdirSync(empty);
  for(const name of ['a','b','c'])mkdirSync(join(empty,name));
  assert.throws(()=>walk(empty,{entryLimit:2}),/directory entries/);
  const source=join(f.pub,'rocketbox'),target=join(f.root,'rocketbox');
  assert.equal(dirname(realpathSync(source)),realpathSync(f.pub));
  renameSync(source,target);symlinkSync(target,source,'junction');
  const out=join(f.out,'linked-input');
  assert.throws(()=>build({...f.opts,out}),/linked input/);
  assert.ok(!existsSync(out));
});

test('strict source-path gate is optional, diagnostic counts never leak matched paths',()=>{
  const f=fixture();
  appendFileSync(f.exe,'C:\\Users\\private-developer\\.local-rust\\registry\\source.rs');
  const audit=sourcePathAudit(readFileSync(f.exe));assert.equal(audit.clean,false);
  const refused=join(f.out,'strict');
  assert.throws(()=>build({...f.opts,out:refused,strictSourcePaths:true}),/host source paths/);
  assert.ok(!existsSync(refused));
  const accepted=join(f.out,'developer');build({...f.opts,out:accepted});
  const manifest=readFileSync(join(accepted,'package-manifest.json'),'utf8');
  assert.ok(!manifest.includes('private-developer'));
  assert.equal(JSON.parse(manifest).binary.sourcePaths.clean,false);
  assert.equal(verify(accepted).ok,true);
});

test('verification refuses malformed metadata, changed PE report and linked profile', {skip:!windows},()=>{
  const f=fixture(),out=join(f.out,'verify');build({...f.opts,out});
  const path=join(out,'package-manifest.json'),original=JSON.parse(readFileSync(path,'utf8'));
  const altered=structuredClone(original);altered.binary.pe.imports=[];put(path,JSON.stringify(altered));
  assert.throws(()=>verify(out),/dependency report/);
  altered.binary.pe=original.binary.pe;altered.files[0].bytes=-1;put(path,JSON.stringify(altered));
  assert.throws(()=>verify(out),/invalid manifest size/);
  altered.files='not a list';put(path,JSON.stringify(altered));
  assert.throws(()=>verify(out),/file-count/);
  put(path,JSON.stringify(original));
  const profile=join(f.root,'external-profile');mkdirSync(profile);put(join(profile,'keep.txt'),'unchanged');
  symlinkSync(profile,join(out,'profile'),'junction');
  assert.throws(()=>verify(out),/real local directory/);
  assert.equal(readFileSync(join(profile,'keep.txt'),'utf8'),'unchanged');
});

// ------------------------------------------------- optional prepared inputs

const sha = (b) => createHash('sha256').update(b).digest('hex');
const u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };

/** Fixture map with the identity fields the facade reader compares, a real
 * gzip IPR payload for tile 0_0, and generated SOPFACA1/SOPNEAR1 inputs. */
function preparedFixture() {
  const f = fixture();
  const index = { format: 2, area: 'ujezd', built: 'fixture', pipeline: 'fixture', gzip: true, size: [500, 250], origin: [250, 125],
    bbox_wgs84: [14.39, 50.07, 14.41, 50.08], tiles: [[0, 0, 1, 1], [0, 1, 1, 1]], terrain: { structures: ['0_1'] } };
  put(join(f.data, 'index.json'), JSON.stringify(index));
  const tile = { i: 0, j: 0, box: [0, 0, 250, 250], ipr: { buildings: 1, triangles: 4 } };
  put(join(f.data, 'tiles/0_0.json'), JSON.stringify(tile));
  const ipr = Buffer.concat([u32(4), Buffer.alloc(32, 7)]);
  put(join(f.data, 'tiles/0_0.ipr.bin.gz'), gzipSync(ipr));
  const facades = join(f.root, 'prepared (facades) & co');
  put(join(facades, 'tiles/0_0.facades.bin'), facadeBin(f, index, tile, ipr));
  const near = join(f.root, 'prepared near', 'near-traffic-v1.bin');
  put(near, nearBin(readFileSync(join(f.pub, 'cars.glb'))));
  return { ...f, index, tile, ipr, facades, near, prepared: { ...f.opts, facadeCache: facades, nearTrafficCache: near } };
}

function facadeBin(f, index, tile, ipr, { inputs = ['index.json', 'tiles/0_0.json', 'tiles/0_0.height.bin.gz', 'tiles/0_0.ipr.bin.gz', 'tiles/0_1.json'], trailing = 0 } = {}) {
  const meta = Buffer.from(JSON.stringify({ version: 1, area: index.area, built: index.built, size: index.size, origin: index.origin,
    bbox: index.bbox_wgs84, reference: 180, tile: [tile.i, tile.j], box: tile.box, ipr_sha256: sha(ipr), ipr_triangles: 4, groups: 2,
    source_hashes: { 'src/facades.ts': 'a'.repeat(64) },
    input_hashes: Object.fromEntries(inputs.map((r) => [r, sha(readFileSync(join(f.data, r)))])), profile: {} }));
  const group = (parents, lengths) => Buffer.concat([u32(parents.length), ...lengths.map(u32), Buffer.alloc(12), ...parents.map(u32),
    Buffer.alloc(lengths.reduce((n, l) => n + l, 0) * 4)]);
  const payload = Buffer.concat([meta, Buffer.alloc(Math.ceil(meta.length / 4) * 4 - meta.length),
    group([0, 2], [9, 9, 9, 0, 0, 0, 0, 0, 0, 0, 0, 12]), group([3], [9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), Buffer.alloc(trailing)]);
  return Buffer.concat([Buffer.from('SOPFACA1'), u32(1), u32(meta.length), u32(2), u32(4), u32(payload.length), u32(0),
    Buffer.from(sha(payload), 'hex'), payload]);
}

function nearBin(cars, { classes = ['hatch', 'sedan', 'suv', 'van', 'coupe', 'estate', 'taxi', 'pickup', 'mini', 'mpv', 'smallvan', 'classic'] } = {}) {
  const span = 3 * 52 + 3 * 4;
  const bodies = classes.map((c, i) => ({ class: c, vertex_offset: i * span, vertex_count: 3, index_offset: i * span + 156, index_count: 3,
    groups: [], wheel_mounts: Array(16).fill(0), cabin_layout: [], bounds: [[0, 0, 0], [1, 1, 1]] }));
  const data = Buffer.alloc(classes.length * span);
  const meta = Buffer.from(JSON.stringify({ format: 'sop-near-traffic-v1', source_stage: 'source-street-wheels-pre-formed', three_revision: '187',
    cars_sha256: sha(cars), source_hashes: Object.fromEntries(['src/car.ts', 'src/streetWheels.ts', 'src/passengerCabin.ts',
      'src/registrationPlates.ts', 'src/sedanFinish.ts'].map((s) => [s, 'b'.repeat(64)])),
    generator_sha256: 'c'.repeat(64), payload_sha256: sha(data), bodies }));
  const tail = Buffer.concat([meta, data]);
  return Buffer.concat([Buffer.from('SOPNEAR1'), u32(1), u32(meta.length), u32(data.length), u32(classes.length), Buffer.alloc(8),
    Buffer.from(sha(tail), 'hex'), tail]);
}

test('packages explicit prepared facades and near cars with package-relative launchers', () => {
  const f = preparedFixture();
  const out = join(f.out, 'Streets of Prague (prepared) & 1');
  const result = build({ ...f.prepared, out });
  assert.deepEqual(result.preparations.map((p) => p.name), ['facades', 'nearTraffic']);
  assert.deepEqual(result.preparations[0].tiles, ['0_0']);
  const manifest = JSON.parse(readFileSync(join(out, 'package-manifest.json'), 'utf8'));
  assert.equal(manifest.schema, 'sop-windows-portable-preview/3');
  assert.ok(!JSON.stringify(manifest).includes(f.root), 'no source cache path in the manifest');
  const roles = Object.fromEntries(manifest.files.map((x) => [x.path, x.role]));
  assert.equal(roles['assets/native/facades/tiles/0_0.facades.bin'], 'prepared');
  assert.equal(roles['assets/native/near-traffic-v1.bin'], 'prepared');
  for (const t of spec.groups.facades.files) assert.equal(roles[`public/${t}`], 'asset', `${t} ships with prepared facades`);
  const play = readFileSync(join(out, 'play.cmd'), 'utf8'), city = readFileSync(join(out, 'play-city-life.cmd'), 'utf8');
  assert.match(play, /--stream --source-atmosphere --facade-cache "assets\\native\\facades" --assets "public"/);
  assert.doesNotMatch(play, /near-traffic/, 'near cars need --traffic, which play.cmd does not pass');
  assert.match(city, /--cycles --facade-cache "assets\\native\\facades" --near-traffic-cache "assets\\native\\near-traffic-v1\.bin" --assets/);
  assert.match(readFileSync(join(out, 'README-PREVIEW.txt'), 'utf8'), /facades for 1 of 2 map tiles \(0_0\)/);
  assert.equal(verify(out).ok, true);
  // Exact verification re-derives each identity from the packaged bytes.
  const tampered = JSON.parse(JSON.stringify(manifest));
  tampered.preparations[0].tiles[0].groups = 3;
  put(join(out, 'package-manifest.json'), JSON.stringify(tampered));
  assert.throws(() => verify(out), /preparation facades identity differs/);
  put(join(out, 'package-manifest.json'), JSON.stringify(manifest));
  put(join(out, 'assets/native/extra.bin'), 'x');
  assert.throws(() => verify(out), /unlisted file assets\/native\/extra\.bin/);
  unlinkSync(join(out, 'assets/native/extra.bin'));
  appendFileSync(join(out, 'assets/native/near-traffic-v1.bin'), 'x');
  assert.throws(() => verify(out), /hash mismatch assets\/native\/near-traffic-v1\.bin[\s\S]*nearTraffic/);
});

test('without preparations the base package is explicit and unchanged', () => {
  const f = preparedFixture();
  const out = join(f.out, 'base');
  const result = build({ ...f.opts, out });
  assert.deepEqual(result.preparations, []);
  assert.ok(!existsSync(join(out, 'assets')));
  assert.ok(!existsSync(join(out, 'public/facades.webp')), 'facade textures ship only with prepared facades');
  assert.ok(!existsSync(join(out, 'public/sedan-street.glb')));
  assert.ok(!existsSync(join(out, 'public/sedan-upholstery.webp')));
  assert.ok(!existsSync(join(out, 'public/coupe-street.glb')));
  assert.ok(!existsSync(join(out, 'public/coupe-street.glb')));
  assert.equal(readFileSync(join(out, 'play.cmd'), 'utf8'), launcherText(spec.launchers[0], 'ujezd_now'));
  assert.match(readFileSync(join(out, 'README-PREVIEW.txt'), 'utf8'), /Base preview: no prepared facades or near-car bank/);
  assert.ok(result.gaps.some((g) => /Base preview/.test(g)));
  const manifest = JSON.parse(readFileSync(join(out, 'package-manifest.json'), 'utf8'));
  assert.deepEqual(manifest.launchers[1].prepared, []);
  assert.ok(!manifest.preparations.some(p=>p.kind==='formed-coupe'));
});

const formedCache = process.env.SOP_FORMED_SEDAN_CACHE;
const realNearCache = process.env.SOP_NEAR_TRAFFIC_CACHE;
const coupeCache = process.env.SOP_FORMED_COUPE_CACHE;
const formedSha = '8ec245533c008218feb122498ddd08b701fd53c34d8c50cd335ee193f7186304';
const formedSources = () => ['cars.glb','sedan-street.glb','sedan-upholstery.webp'].map(file=>readFileSync(join(repo,'public',file)));

test('formed Sedan requires the exact complete real cache and matching public sources', {skip:!formedCache}, () => {
  const cache=readFileSync(formedCache), assets=formedSources();
  const identity=formedSedanIdentity(cache,...assets);
  assert.equal(identity.sha256,formedSha);
  assert.equal(identity.vertices,84006);assert.equal(identity.indices,368424);assert.equal(identity.bytes,5850966);
  assert.throws(()=>formedSedanIdentity(nearBin(assets[0]),...assets),/header/);
  const wrongCounts=Buffer.from(cache);wrongCounts.writeUInt32LE(84005,16);
  assert.throws(()=>formedSedanIdentity(wrongCounts,...assets),/counts/);
  const damaged=Buffer.from(cache);damaged[damaged.length-1]^=1;
  assert.throws(()=>formedSedanIdentity(damaged,...assets),/checksum/);
  const other=Buffer.from(cache);other[80]^=1;
  Buffer.from(sha(other.subarray(64)),'hex').copy(other,32);
  assert.throws(()=>formedSedanIdentity(other,...assets),/audited complete runtime/);
  for(let i=0;i<assets.length;i++) {
    const wrong=assets.slice();wrong[i]=Buffer.from('different source asset');
    assert.throws(()=>formedSedanIdentity(cache,...wrong),/canonical public/);
  }
});

test('formed cache is an explicit validated near sibling with complete package closure', {skip:!formedCache||!realNearCache}, () => {
  const f=fixture();
  for(const name of ['cars.glb','sedan-street.glb','sedan-upholstery.webp']) copyFileSync(join(repo,'public',name),join(f.pub,name));
  const opts={...f.opts,nearTrafficCache:realNearCache,formedSedanCache:formedCache};
  const out=join(f.out,'Formed Sedan (prepared) & 1');
  const result=build({...opts,out});assert.equal(result.ok,true);
  const path=join(out,'package-manifest.json');
  const manifest=JSON.parse(readFileSync(path,'utf8'));
  const formed=manifest.preparations.find(p=>p.kind==='formed-sedan');
  assert.equal(formed.flag,null);assert.equal(formed.sha256,formedSha);
  assert.equal(sha(readFileSync(join(out,'assets/native/formed-sedan-v1.bin'))),formedSha);
  for(const file of ['cars.glb','sedan-street.glb','sedan-upholstery.webp']) {
    assert.equal(sha(readFileSync(join(out,'public',file))),sha(readFileSync(join(repo,'public',file))));
  }
  assert.ok(!JSON.stringify(manifest).includes(resolve(formedCache)));
  assert.ok(!JSON.stringify(manifest).includes(f.root));
  const city=readFileSync(join(out,'play-city-life.cmd'),'utf8');
  assert.match(city,/--near-traffic-cache "assets\\native\\near-traffic-v1.bin"/);
  assert.doesNotMatch(city,/--formed-sedan/,'native discovers the sibling, no invented native flag');
  assert.ok(manifest.launchers[1].prepared.includes('formedSedan'));
  assert.ok(!manifest.launchers[0].prepared.includes('formedSedan'));
  assert.equal(verify(out).ok,true);
  const changed=structuredClone(manifest);changed.preparations.find(p=>p.kind==='formed-sedan').vertices--;
  put(path,JSON.stringify(changed));assert.throws(()=>verify(out),/formedSedan identity differs/);
  changed.preparations=changed.preparations.filter(p=>p.kind!=='near-traffic');
  put(path,JSON.stringify(changed));assert.throws(()=>verify(out),/requires near traffic/);
  put(path,JSON.stringify(manifest));
  const refused=join(f.out,'refused dependency');
  assert.throws(()=>build({...f.opts,formedSedanCache:formedCache,out:refused}),/requires --near-traffic-cache/);
  assert.ok(!existsSync(refused));
  const missing=join(f.out,'refused texture');unlinkSync(join(f.pub,'sedan-upholstery.webp'));
  assert.throws(()=>build({...opts,out:missing}),/ENOENT|upholstery/);assert.ok(!existsSync(missing));
  copyFileSync(join(repo,'public/sedan-upholstery.webp'),join(f.pub,'sedan-upholstery.webp'));
  const wrong=join(f.root,'near masquerading as formed.bin');put(wrong,readFileSync(realNearCache));
  assert.throws(()=>build({...opts,formedSedanCache:wrong,out:join(f.out,'refused wrong bank')}),/header/);
  assert.ok(!existsSync(join(f.out,'refused wrong bank')));
});

const coupeSha='013a9c6316303f94e7029db0338832dc2c88b38d96084b9b5e8b5471daa5f9e6';
const coupeSources=()=>['cars.glb','coupe-street.glb'].map(file=>readFileSync(join(repo,'public',file)));
function rewriteCoupeMetadata(cache,mutate){const m=cache.readUInt32LE(12),p=JSON.parse(cache.subarray(64,64+m));mutate(p);const text=Buffer.from(JSON.stringify(p)),head=Buffer.from(cache.subarray(0,64)),body=Buffer.concat([text,cache.subarray(64+m)]);head.writeUInt32LE(text.length,12);Buffer.from(sha(body),'hex').copy(head,32);return Buffer.concat([head,body]);}
test('formed Coupe authenticates the complete actual source cache, groups and raw assets', {skip:!coupeCache},()=>{
  const cache=readFileSync(coupeCache),assets=coupeSources(),id=formedCoupeIdentity(cache,...assets);
  assert.equal(id.sha256,coupeSha);assert.equal(id.bytes,2326882);assert.equal(id.vertices,33578);assert.equal(id.indices,142824);
  assert.deepEqual(id.groups,[{start:0,count:140508,material:0},{start:140508,count:1116,material:1},{start:141624,count:1200,material:2}]);
  assert.throws(()=>formedCoupeIdentity(nearBin(assets[0]),...assets),/header/);
  if(formedCache)assert.throws(()=>formedCoupeIdentity(readFileSync(formedCache),...assets),/header/,'Sedan is not a Coupe cache');
  assert.throws(()=>formedCoupeIdentity(Buffer.alloc((16<<20)+1),...assets),/budget/);
  for(const [offset,value]of[[8,2],[16,33577],[20,142823],[24,32]]){const b=Buffer.from(cache);b.writeUInt32LE(value,offset);assert.throws(()=>formedCoupeIdentity(b,...assets),/counts/);}
  assert.throws(()=>formedCoupeIdentity(cache.subarray(0,-1),...assets),/length/);
  assert.throws(()=>formedCoupeIdentity(Buffer.concat([cache,Buffer.from([0])]),...assets),/length/);
  const bad=Buffer.from(cache);bad[bad.length-1]^=1;assert.throws(()=>formedCoupeIdentity(bad,...assets),/checksum/);
  for(const [change,pattern]of[
    [p=>p.groups[2].count--,/groups/],[p=>p.format='sop-formed-sedan-v1',/stage/],
    [p=>p.source_hashes['C:/Users/private/token']='0'.repeat(64),/host path/],
    [p=>p.payload_sha256='0'.repeat(64),/geometry/],[p=>p.materials[0].shininess=67,/audited complete runtime/],
  ])assert.throws(()=>formedCoupeIdentity(rewriteCoupeMetadata(cache,change),...assets),pattern);
  for(let i=0;i<assets.length;i++){const wrong=assets.slice();wrong[i]=Buffer.from('other model');assert.throws(()=>formedCoupeIdentity(cache,...wrong),/canonical public/);}
  assert.equal(sha(readFileSync(coupeCache)),coupeSha,'read-only real cache changed');
});

test('formed Coupe optional sibling has exact closure, CLI and independently verified manifest', {skip:!windows||!coupeCache||!realNearCache},()=>{
  const f=fixture();for(const name of ['cars.glb','coupe-street.glb'])copyFileSync(join(repo,'public',name),join(f.pub,name));
  const opts={...f.opts,nearTrafficCache:realNearCache,formedCoupeCache:coupeCache},out=join(f.out,'Formed Coupe (prepared) & 1');
  const result=build({...opts,out});assert(result.gaps.some(g=>g.includes('formed Coupe is authenticated on CPU only')));
  const path=join(out,'package-manifest.json'),m=JSON.parse(readFileSync(path)),p=m.preparations.find(p=>p.kind==='formed-coupe');
  assert.equal(p.target,'assets/native/formed-coupe-v1.bin');assert.equal(p.flag,null);assert.equal(p.sha256,coupeSha);
  assert.equal(sha(readFileSync(join(out,p.target))),coupeSha);for(const n of ['cars.glb','coupe-street.glb'])assert.deepEqual(readFileSync(join(out,'public',n)),readFileSync(join(repo,'public',n)));
  assert(!existsSync(join(out,'public/sedan-street.glb')));assert(!existsSync(join(out,'public/sedan-upholstery.webp')));
  assert(sourcePathAudit(Buffer.from(JSON.stringify(m))).clean,'private source path in package manifest');
  assert(m.launchers[1].prepared.includes('formedCoupe')&&!m.launchers[0].prepared.includes('formedCoupe'));
  const launcher=readFileSync(join(out,'play-city-life.cmd'),'utf8');assert.match(launcher,/--near-traffic-cache/);assert.doesNotMatch(launcher,/--formed-coupe/,'only the real near CLI option is passed');assert.equal(verify(out).ok,true);
  const changed=structuredClone(m);changed.preparations.find(p=>p.kind==='formed-coupe').groups[1].count--;put(path,JSON.stringify(changed));assert.throws(()=>verify(out),/formedCoupe identity differs/);
  const noGap=structuredClone(m);noGap.gaps=noGap.gaps.filter(g=>!g.startsWith('Optional formed Coupe'));put(path,JSON.stringify(noGap));assert.throws(()=>verify(out),/qualification gap/);
  put(path,JSON.stringify(m));const target=join(out,p.target),original=readFileSync(target),tampered=Buffer.from(original);tampered[tampered.length-1]^=1;put(target,tampered);
  const outer=structuredClone(m);outer.files.find(f=>f.path===p.target).sha256=sha(tampered);outer.preparations.find(p=>p.kind==='formed-coupe').sha256=sha(tampered);put(path,JSON.stringify(outer));assert.throws(()=>verify(out),/checksum/);put(target,original);put(path,JSON.stringify(m));assert.equal(verify(out).ok,true);
  const refused=join(f.out,'Refused missing near');assert.throws(()=>build({...f.opts,formedCoupeCache:coupeCache,out:refused}),/requires --near-traffic-cache/);assert(!existsSync(refused));
  const wrong=join(f.root,'near masquerading as Coupe.bin');put(wrong,readFileSync(realNearCache));const badOut=join(f.out,'Refused wrong cache');assert.throws(()=>build({...opts,formedCoupeCache:wrong,out:badOut}),/header/);assert(!existsSync(badOut));
  const missing=join(f.out,'Refused missing shell');unlinkSync(join(f.pub,'coupe-street.glb'));assert.throws(()=>build({...opts,out:missing}),/ENOENT|coupe-street/);assert(!existsSync(missing));copyFileSync(join(repo,'public/coupe-street.glb'),join(f.pub,'coupe-street.glb'));
  const specPath=join(f.root,'wrong sibling.json'),wrongSpec=structuredClone(spec);wrongSpec.preparations.formedCoupe.target='assets/native/arbitrary.bin';put(specPath,JSON.stringify(wrongSpec));const wrongOut=join(f.out,'Refused renamed sibling');assert.throws(()=>build({...opts,spec:specPath,out:wrongOut}),/exact near-traffic sibling/);assert(!existsSync(wrongOut));
  const cliOut=join(f.out,'CLI Coupe & 1'),cli=spawnSync(process.execPath,[join(repo,'scripts/rust-package-windows.mjs'),'build','--binary',f.exe,'--public',f.pub,'--data',f.data,'--near-traffic-cache',realNearCache,`--formed-coupe-cache=${coupeCache}`,'--out',cliOut],{encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:2<<20});
  assert.equal(cli.status,0,cli.stdout+cli.stderr);assert.equal(verify(cliOut).ok,true);
  if(formedCache){for(const name of ['sedan-street.glb','sedan-upholstery.webp'])copyFileSync(join(repo,'public',name),join(f.pub,name));const both=join(f.out,'Both genuine formed families');build({...opts,formedSedanCache:formedCache,out:both});assert.equal(verify(both).ok,true);assert.equal(JSON.parse(readFileSync(join(both,'package-manifest.json'))).preparations.length,3);}
});

test('refuses mismatched, incomplete or unexpected prepared inputs before writing', () => {
  const refuse = (f, opts, pattern) => {
    const out = join(f.out, `refused ${++n}`);
    assert.throws(() => build({ ...opts, out }), pattern);
    assert.ok(!existsSync(out));
  };
  let f = preparedFixture();
  put(join(f.near), nearBin(Buffer.from('another cars.glb')));
  refuse(f, f.prepared, /different public cars\.glb/);
  put(join(f.near), nearBin(readFileSync(join(f.pub, 'cars.glb')), { classes: ['hatch', 'sedan', 'suv', 'van', 'coupe', 'estate', 'pickup', 'taxi', 'mini', 'mpv', 'smallvan', 'classic'] }));
  refuse(f, f.prepared, /class\/geometry/);
  refuse(f, { ...f.opts, nearTrafficCache: dirname(f.near) }, /must be a regular file/);
  f = preparedFixture();
  put(join(f.facades, 'tiles/notes.txt'), 'developer note');
  refuse(f, f.prepared, /unexpected facade cache entry tiles\/notes\.txt/);
  f = preparedFixture();
  put(join(f.facades, 'tiles/0_0.facades.bin'), facadeBin(f, f.index, f.tile, f.ipr, { trailing: 4 }));
  refuse(f, f.prepared, /payload SHA-256|trailing payload/);
  f = preparedFixture();
  put(join(f.data, 'tiles/0_1.json'), JSON.stringify({ ipr: null, changed: true }));
  refuse(f, f.prepared, /prepared from a different tiles\/0_1\.json/);
  f = preparedFixture();
  put(join(f.facades, 'tiles/5_5.facades.bin'), readFileSync(join(f.facades, 'tiles/0_0.facades.bin')));
  refuse(f, f.prepared, /5_5 is not in the map index/);
  f = preparedFixture();
  mkdirSync(join(f.facades, 'cache'));
  refuse(f, f.prepared, /refusing to package cache/);
  f = preparedFixture();
  const raw = readFileSync(join(f.facades, 'tiles/0_0.facades.bin'));
  const shortened = raw.subarray(0, raw.length - 4);
  assert.throws(() => facadeTileIdentity('tiles/0_0.facades.bin', shortened, f.index, (r) => readFileSync(join(f.data, r))), /version\/length/);
  assert.throws(() => nearTrafficIdentity(readFileSync(f.near).subarray(0, 40), Buffer.alloc(0)), /header/);
  // Supplying an input whose kind no launcher declares is refused, not packaged unused.
  const custom = structuredClone(spec);
  for (const l of custom.launchers) delete l.prepared;
  const path = join(f.root, 'unused-spec.json'); put(path, JSON.stringify(custom));
  refuse(f, { ...f.prepared, spec: path }, /no launcher uses preparation/);
  custom.launchers[0].prepared = ['nearTraffic']; put(path, JSON.stringify(custom));
  refuse(f, { ...f.prepared, spec: path }, /preparation nearTraffic needs --traffic/);
});

test('prepared launcher paths resolve from a folder with spaces, parentheses and &', { skip: !windows }, () => {
  const f = preparedFixture();
  const out = join(f.out, 'Program Files (x86) & Prepared');
  build({ ...f.prepared, out });
  copyFileSync(join(system32, 'cmd.exe'), join(out, 'sop-native.exe'));
  const script = '@if exist "assets\\native\\near-traffic-v1.bin" if exist "assets\\native\\facades\\tiles\\0_0.facades.bin" echo PREPARED-RELATIVE-OK\r\nexit 0\r\n';
  const run = spawnSync(process.env.ComSpec ?? 'cmd.exe', ['/d', '/s', '/c', `""${join(out, 'play-city-life.cmd')}" --mute"`], {
    windowsVerbatimArguments: true, input: script, encoding: 'utf8', timeout: 30000 });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  assert.match(readFileSync(join(out, 'profile', 'last-run.log'), 'utf8'), /PREPARED-RELATIVE-OK/);
});

test('malformed PE/header and runtime paths refuse before package creation', {skip:!windows},()=>{
  const f=fixture(),exe=readFileSync(f.exe),pe=exe.readUInt32LE(0x3c);
  const broken=Buffer.from(exe);broken.writeUInt16LE(0xffff,pe+6);
  assert.throws(()=>peInfo(broken),/section table/);
  const short=Buffer.from(exe);short.writeUInt16LE(2,pe+20);
  assert.throws(()=>peInfo(short),/optional header/);
  const custom=structuredClone(spec);custom.publicLicenceFiles=['../private.txt'];
  const path=join(f.root,'bad-spec.json');put(path,JSON.stringify(custom));
  const out=join(f.out,'bad');
  assert.throws(()=>build({...f.opts,out,spec:path}),/invalid relative path/);assert.ok(!existsSync(out));
  const conflict=structuredClone(spec);conflict.licenceFiles[0].to='sop-native.exe/extra.txt';
  put(path,JSON.stringify(conflict));
  assert.throws(()=>build({...f.opts,out,spec:path}),/file\/directory package conflict/);assert.ok(!existsSync(out));
  const dll=structuredClone(spec);dll.groups.world.files.push('kernel32.dll');put(join(f.pub,'kernel32.dll'),'not copied');
  put(path,JSON.stringify(dll));
  assert.throws(()=>build({...f.opts,out,spec:path}),/never redistributes DLLs/);assert.ok(!existsSync(out));
  assert.throws(()=>dataClosure({format:2,tiles:[[0,0],[0,0]]},()=>({})),/duplicate map tile/);
});

// Admission only: existing packaged launchers stay unchanged until live review.
test('police launcher requires its real assets, cycle owners and prepared near body',()=>{
  const valid=structuredClone(spec),l=valid.launchers.find(l=>l.args.includes('--cycles'));
  assert(l);l.args.push('--police');l.groups.push('police');
  assert.equal(validateSpec(valid),valid);
  for(const [mutate,pattern]of[
    [l=>l.groups=l.groups.filter(g=>g!=='police'),/lacks required asset group/],
    [l=>l.args=l.args.filter(a=>a!=='--cycles'),/police requires cycles/],
    [l=>l.prepared=[],/police requires cycles and prepared near traffic/],
  ]){const bad=structuredClone(valid);mutate(bad.launchers.find(l=>l.args.includes('--police')));assert.throws(()=>validateSpec(bad),pattern);}
  assert(!spec.launchers.some(l=>l.args.includes('--police')));
});

test('police package requires both actual role donors and uniforms',()=>{
 const complete=structuredClone(spec);const l=complete.launchers[1];l.args.push('--police');l.groups.push('police');validateSpec(complete);
 for(const file of ['rocketbox/male-adult-10.glb','rocketbox/police-male-adult-10.ktx2','rocketbox/female-adult-05.glb','rocketbox/police-female-adult-05.ktx2']){
  const missing=structuredClone(complete);missing.groups.police.files=missing.groups.police.files.filter(f=>f!==file);
  assert.throws(()=>validateSpec(missing),/complete two-role asset closure/,file);
 }
 assert(spec.groups.world.files.includes('passage-finishes.webp'));
});

test('tram service launcher requires actual police/complete prepared bank without altering old launchers',()=>{
 const base=structuredClone(spec);validateSpec(base);
 const active=structuredClone(base.launchers[1]);active.file='play-tram-passenger.cmd';active.args.push('--police','--trams');active.groups.push('police','tramService');active.prepared.push('tramService');base.launchers.push(active);validateSpec(base);
 const absent=structuredClone(base);absent.launchers.at(-1).prepared=absent.launchers.at(-1).prepared.filter(n=>n!=='tramService');assert.throws(()=>validateSpec(absent),/trams require/);
 const inspector=structuredClone(base);inspector.launchers.at(-1).args=inspector.launchers.at(-1).args.filter(n=>n!=='--police');assert.throws(()=>validateSpec(inspector),/trams require/);
 assert(!spec.launchers.some(l=>l.args.includes('--trams')),'new unqualified profile must not alter old launchers');
});


test('standing transit package profiles require complete banks and existing inspectors',()=>{
 for(const [flag,name]of [['--funiculars','funicularService'],['--ferries','ferryService']]){
  const valid=structuredClone(spec),l=valid.launchers[1];l.args.push('--police',flag,'--rapier-r1','--rapier-r2');l.groups.push('police');l.prepared.push(name);validateSpec(valid);
  const noFoundation=structuredClone(valid);noFoundation.launchers[1].args=noFoundation.launchers[1].args.filter(f=>f!=='--rapier-r1');assert.throws(()=>validateSpec(noFoundation),/Rapier R2 requires R1/);
  for(const missing of [flag==='--ferries'?'ferryService':'funicularService','nearTraffic']){
   const bad=structuredClone(valid);bad.launchers[1].prepared=bad.launchers[1].prepared.filter(n=>n!==missing);
   assert.throws(()=>validateSpec(bad),/requires|require/);
  }
  const noInspector=structuredClone(valid);noInspector.launchers[1].args=noInspector.launchers[1].args.filter(f=>f!=='--police');assert.throws(()=>validateSpec(noInspector),/requires police/);
 }
 assert(!spec.launchers.some(l=>l.args.includes('--ferries')||l.args.includes('--funiculars')),'default preview profiles remain explicitly bounded');
});

test('transit package cannot emit a mandatory bank flag without its supplied preparation',()=>{
 const f=fixture(),custom=structuredClone(spec),l=custom.launchers[1];l.args.push('--police','--ferries');l.groups.push('police');l.prepared.push('ferryService');
 const path=join(f.root,'transit-spec.json'),out=join(f.out,'missing-transit');writeFileSync(path,JSON.stringify(custom));
 assert.throws(()=>build({...f.opts,spec:path,out}),/requires supplied near-traffic preparation/);
 assert(!existsSync(out));
});

for(const [kind,bank,source]of [
 ['funicular-service',process.env.SOP_NATIVE_FUNI_BANK??join(repo,'.claude/worktrees/rust-funicular-passenger/.codex-attachments/cache/funicular-v1.bin'),'index.json'],
 ['ferry-service',process.env.SOP_NATIVE_FERRY_BANK??join(repo,'.codex-attachments/cache/ferry-service-v1.bin'),'river.json'],
])test('actual complete '+kind+' bank and map identities',{skip:!existsSync(bank)},()=>{
 const bytes=readFileSync(bank),input=readFileSync(join(process.env.SOP_NATIVE_DATA??join(repo,'public/data/praha_now'),source));
 const id=standingTransitIdentity(kind,bytes,input);assert.equal(id.sha256,createHash('sha256').update(bytes).digest('hex'));assert(id.models>0&&id.lines>0);
 const corrupt=Buffer.from(bytes);corrupt[corrupt.length-1]^=1;assert.throws(()=>standingTransitIdentity(kind,corrupt,input),/canonical complete bank/);
 assert.throws(()=>standingTransitIdentity(kind,bytes,Buffer.from('{}')),/actual .* identity/);
 assert.throws(()=>standingTransitIdentity(kind,Buffer.alloc(4*1024*1024+1),input),/canonical complete bank/);
});


test('boat package requires both complete banks and authentic cruise crew',()=>{
 const valid=structuredClone(spec),l=valid.launchers[1];l.args.push('--police','--ferries','--boats');l.groups.push('police','boats');l.prepared.push('ferryService','boatService');validateSpec(valid);
 for(const name of['ferryService','boatService','nearTraffic']){const bad=structuredClone(valid);bad.launchers[1].prepared=bad.launchers[1].prepared.filter(n=>n!==name);assert.throws(()=>validateSpec(bad),/requires|require/);}
 const flag=structuredClone(valid);flag.launchers[1].args=flag.launchers[1].args.filter(f=>f!=='--ferries');assert.throws(()=>validateSpec(flag),/boats require ferries/);
 const crew=structuredClone(valid);crew.groups.boats.files=[];assert.throws(()=>validateSpec(crew),/complete crew asset closure/);
 assert(!spec.launchers.some(l=>l.args.includes('--boats')),'default preview acceptance remains unchanged');
});
const boatBank=process.env.SOP_NATIVE_BOAT_BANK??join(repo,'.codex-attachments/cache/river-boats-v1.bin');
test('actual complete boat bank authenticates shared map, river and cruise occupants',{skip:!existsSync(boatBank)},()=>{
 const bytes=readFileSync(boatBank),data=process.env.SOP_NATIVE_DATA??join(repo,'public/data/praha_now');
 const inputs=[readFileSync(join(data,'index.json')),readFileSync(join(data,'river.json')),readFileSync(join(repo,'public/cruiser-occupants.glb'))];
 const id=boatServiceIdentity(bytes,...inputs);assert.equal(id.boats,13);assert.equal(id.cruises,4);assert.equal(id.sha256,createHash('sha256').update(bytes).digest('hex'));
 for(let n=0;n<inputs.length;n++){const wrong=[...inputs];wrong[n]=Buffer.from('{}');assert.throws(()=>boatServiceIdentity(bytes,...wrong),/actual .* identity/);}
 const broken=Buffer.from(bytes);broken[broken.length-1]^=1;assert.throws(()=>boatServiceIdentity(broken,...inputs),/canonical complete bank/);
});


test('bus package uses the complete bank, inspector and package-relative departures',()=>{
 const valid=structuredClone(spec),l=valid.launchers[1];l.args.push('--police','--buses','--rapier-r1','--rapier-r2');l.groups.push('police','busService');l.prepared.push('busService');validateSpec(valid);
 const cmd=launcherText(l,'praha',[{flag:'--bus-model-cache',target:'assets/native/bus-service-v1.bin'}]);
 assert(cmd.includes('--bus-model-cache "assets\\native\\bus-service-v1.bin"'));
 assert(cmd.includes('--departures "public\\data\\praha"'));
 for(const name of ['busService','nearTraffic']){const bad=structuredClone(valid);bad.launchers[1].prepared=bad.launchers[1].prepared.filter(n=>n!==name);assert.throws(()=>validateSpec(bad),/requires|require/);}
 const absent=structuredClone(valid);absent.launchers[1].args=absent.launchers[1].args.filter(f=>f!=='--police');assert.throws(()=>validateSpec(absent),/buses require/);
 assert(!spec.launchers.some(l=>l.args.includes('--buses')),'existing preview profiles retain their recorded scope');
});
test('bus-enabled package refuses an omitted mandatory prepared bank before output',()=>{
 const f=fixture(),custom=structuredClone(spec),l=custom.launchers[1];l.args.push('--police','--buses');l.groups.push('police','busService');l.prepared.push('busService');
 const path=join(f.root,'bus-spec.json'),out=join(f.out,'missing-bus');writeFileSync(path,JSON.stringify(custom));
 assert.throws(()=>build({...f.opts,spec:path,out}),/requires supplied near-traffic preparation/);assert(!existsSync(out));
});
const busBank=process.env.SOP_NATIVE_BUS_BANK??join(repo,'.claude/worktrees/rust-bus-passenger/.codex-attachments/cache/bus-service-v1.bin');
test('actual whole bus packet authenticates driver, Praha catalogue and declared schedule closure',{skip:!existsSync(busBank)},()=>{
 const bytes=readFileSync(busBank),data=process.env.SOP_NATIVE_DATA??join(repo,'public/data/praha_now'),index=JSON.parse(readFileSync(join(data,'index.json'))),raw=readFileSync(join(data,'buses.json')),drivers=readFileSync(join(repo,'public/car-drivers.glb')),readShard=name=>readFileSync(join(data,name));
 const id=busServiceIdentity(bytes,index,raw,drivers,readShard);assert.equal(id.routes,602);assert.equal(id.models,2);assert.equal(id.caption_records,1523);assert.equal(id.sha256,createHash('sha256').update(bytes).digest('hex'));
 assert.deepEqual(id.shards.map(s=>s.file),[...new Set(JSON.parse(raw).timetables??[])].map(i=>'bus-timetable-'+i+'.json'));
 assert.throws(()=>busServiceIdentity(bytes,{...index,area:'ujezd'},raw,drivers,readShard),/actual Praha catalogue/);
 assert.throws(()=>busServiceIdentity(bytes,index,Buffer.from('{}'),drivers,readShard),/actual Praha catalogue/);
 assert.throws(()=>busServiceIdentity(bytes,index,raw,Buffer.from('other driver'),readShard),/actual commercial driver/);
 const broken=Buffer.from(bytes);broken[broken.length-1]^=1;assert.throws(()=>busServiceIdentity(broken,index,raw,drivers,readShard),/canonical complete bank/);
});

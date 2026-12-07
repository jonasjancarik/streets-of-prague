// Byte/ownership fixtures only. These are deliberately not executable game
// builds and provide no macOS/Linux runtime or clean-machine qualification.
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdirSync,mkdtempSync,writeFileSync,readFileSync,existsSync,chmodSync,lstatSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
import {gunzipSync,gzipSync} from 'node:zlib';
import {nativePlatform,UNIX_TARGETS,unixBinaryInfo,unixImportProblems,launcherFile,posixLauncher} from './rust-native-platforms.mjs';
import {hostLinkPolicy,macDeploymentTarget,nativeHostReleasePlan,verifyNativeHostReleaseArtifact} from './rust-native-host-release.mjs';
import {nativeReleaseFlags,nativeBuildRecord} from './rust-native-build-identity.mjs';
import {build,verify,archive,extractArchive} from './rust-package-windows.mjs';
const root=resolve(import.meta.dirname,'..');mkdirSync(join(root,'.codex-attachments'),{recursive:true});
const temp=mkdtempSync(join(root,'.codex-attachments/host-package-tests-'));
const linux='x86_64-unknown-linux-gnu',mac='aarch64-apple-darwin';
function elf(){
  const b=Buffer.alloc(4096);Buffer.from([127,69,76,70,2,1,1]).copy(b);b.writeUInt16LE(3,16);b.writeUInt16LE(62,18);b.writeUInt32LE(1,20);b.writeBigUInt64LE(64n,32);b.writeUInt16LE(64,52);b.writeUInt16LE(56,54);b.writeUInt16LE(3,56);
  const ph=(n,type,off,len)=>{const at=64+56*n;b.writeUInt32LE(type,at);b.writeBigUInt64LE(BigInt(off),at+8);b.writeBigUInt64LE(BigInt(0x400000+off),at+16);b.writeBigUInt64LE(BigInt(len),at+32);b.writeBigUInt64LE(BigInt(len),at+40);};
  ph(0,1,0,b.length);ph(1,2,512,80);ph(2,3,768,28);b.write('/lib64/ld-linux-x86-64.so.2\0',768);
  for(const [i,[tag,value]]of [[5,0x400400],[10,64],[1,1],[1,11],[0,0]].entries()){b.writeBigUInt64LE(BigInt(tag),512+16*i);b.writeBigUInt64LE(BigInt(value),520+16*i);}
  b.write('\0libc.so.6\0libm.so.6\0',1024);return b;
}
function macho(target=mac){
  const path='/usr/lib/libSystem.B.dylib',size=Math.ceil((24+path.length+1)/8)*8,b=Buffer.alloc(512);
  b.writeUInt32LE(0xfeedfacf);b.writeUInt32LE(target===mac?0x0100000c:0x01000007,4);b.writeUInt32LE(2,12);b.writeUInt32LE(2,16);b.writeUInt32LE(size+24,20);
  b.writeUInt32LE(0xc,32);b.writeUInt32LE(size,36);b.writeUInt32LE(24,40);b.write(path,56);const at=32+size;b.writeUInt32LE(0x32,at);b.writeUInt32LE(24,at+4);b.writeUInt32LE(1,at+8);b.writeUInt32LE(13<<16,at+12);b.writeUInt32LE(15<<16,at+16);return b;
}
test('finite Unix target adapters reject guessed/cross-platform aliases',()=>{
  assert.equal(UNIX_TARGETS.length,3);assert.equal(nativePlatform(linux).arch,'x64');assert.equal(nativePlatform(mac).arch,'arm64');
  for(const target of ['linux','macos','aarch64-unknown-linux-gnu','x86_64-unknown-linux-musl'])assert.throws(()=>nativePlatform(target),/unsupported/);
  assert.equal(launcherFile('play.cmd',linux),'play.sh');assert.equal(launcherFile('play.cmd',mac),'play.command');
});
test('ELF exact program/dynamic ranges identify actual system imports without execution',()=>{
  const b=elf(),info=unixBinaryInfo(b,linux);assert.deepEqual(info.needed,['libc.so.6','libm.so.6']);assert.deepEqual(unixImportProblems(info),[]);
  const bad=Buffer.from(b);bad.writeUInt16LE(183,18);assert.throws(()=>unixBinaryInfo(bad,linux),/x86_64/);
  bad.writeUInt16LE(62,18);bad.writeBigUInt64LE(999999n,64+56+32);assert.throws(()=>unixBinaryInfo(bad,linux),/extent/);
  assert(unixImportProblems({...info,needed:['private.so']}).length);assert(unixImportProblems({...info,rpaths:['/home/user/private']}).length);
  const note=Buffer.from(b);note.writeUInt16LE(4,56);const p=64+3*56;note.writeUInt32LE(4,p);note.writeBigUInt64LE(1280n,p+8);note.writeBigUInt64LE(0x400500n,p+16);note.writeBigUInt64LE(20n,p+32);
  note.writeUInt32LE(4,1280);note.writeUInt32LE(4,1284);note.writeUInt32LE(3,1288);note.write('GNU\0',1292);note.writeUInt32LE(0xefbeadde,1296);assert.deepEqual(unixBinaryInfo(note,linux).buildIds,['deadbeef']);
});
test('thin Mach-O target and real minimum OS are parsed, unsafe imports/rpaths refused',()=>{
  for(const target of [mac,'x86_64-apple-darwin']){const info=unixBinaryInfo(macho(target),target);assert.equal(info.minimumOS,'13.0.0');assert.equal(info.sdk,'15.0.0');assert.deepEqual(unixImportProblems(info),[]);}
  assert.throws(()=>unixBinaryInfo(macho(),linux),/ELF/);assert.throws(()=>unixBinaryInfo(macho(),'x86_64-apple-darwin'),/target/);
  const bad=macho();bad.writeUInt32LE(0xcafebabe);assert.throws(()=>unixBinaryInfo(bad,mac),/thin/);
  const info=unixBinaryInfo(macho(),mac);assert(unixImportProblems({...info,needed:['@rpath/libprivate.dylib']}).length);assert(unixImportProblems({...info,interpreter:'/tmp/dyld'}).length);
});
test('shared remaps keep Windows policy and explicit Unix linker policies separate',()=>{
  const roots=[['/build tree/source','/sop/source'],['/sdk','/sop/sdk']];
  assert(nativeReleaseFlags(roots).rust.includes('link-arg=-Wl,--no-insert-timestamp'));
  assert.deepEqual(hostLinkPolicy(linux),['--build-id=none']);assert.deepEqual(hostLinkPolicy(mac),['-no_uuid']);
  const flags=nativeReleaseFlags(roots,hostLinkPolicy(mac));assert(flags.rust.includes('link-arg=-Wl,-no_uuid'));assert(!flags.rust.some(s=>s.includes('no-insert-timestamp')));
  assert.throws(()=>hostLinkPolicy('x86_64-pc-windows-gnullvm'),/existing Windows/);
});
test('macOS deployment floor follows actual locked CPAL rather than an invented legacy minimum',()=>{
  const lock='name = "cpal"\nversion = "0.18.2"\n';assert.equal(macDeploymentTarget('14.2',lock),'14.2');assert.equal(macDeploymentTarget('15.0',lock),'15.0');
  assert.throws(()=>macDeploymentTarget('13.0',lock),/CoreAudio requires/);assert.throws(()=>macDeploymentTarget('14.2',''),/lock change/);
});
test('host release planning refuses a foreign actual host before tools/output and help never runs Cargo',()=>{
  const target=process.platform==='darwin'?linux:mac;assert.throws(()=>nativeHostReleasePlan({target}),/actual selected Unix host/);
  const r=spawnSync(process.execPath,[join(root,'scripts/rust-native-host-release.mjs'),'native-release-plan','--help'],{encoding:'utf8',timeout:30000});assert.equal(r.status,0,r.stderr);assert.match(r.stdout,/CLEAN_FULL_CHECKOUT/);
});
test('POSIX launcher quotes caller args and preserves the same writable profile/log contract',()=>{
  const text=posixLauncher({title:'Fixture'},['--assets','public','--save-dir','profile',"test's value"]);
  assert(text.startsWith('#!/bin/sh\n'));assert(text.includes('exec ./sop-native'));assert(text.includes("'test'\\''s value'"));assert(text.includes('"$@" >profile/last-run.log 2>&1'));assert(!text.includes('chmod'));
});
let serial=0;
function fixture(target){
  const home=join(temp,`case-${++serial}`);mkdirSync(home);const put=(name,data)=>{const path=join(home,name);mkdirSync(dirname(path),{recursive:true});writeFileSync(path,data);return path;};
  const binary=put('bin/sop-native',target===linux?elf():macho(target));const pub=join(home,'public'),data=join(pub,'data/ujezd_now');
  put('public/a.bin','asset');put('public/data/ujezd_now/index.json',JSON.stringify({format:2,area:'ujezd',built:'fixture',pipeline:'fixture',gzip:false,tiles:[[0,0,1,1]]}));put('public/data/ujezd_now/tiles/0_0.json','{"ipr":null}');put('public/data/ujezd_now/tiles/0_0.height.bin','height');put('notice.txt','Fixture licence');
  const spec={schema:'sop-native-runtime-assets/1',groups:{world:{files:['a.bin']},audio:{files:[]},ambience:{files:[]},tram:{files:[]}},dataRequired:{files:['index.json']},publicLicenceFiles:[],licenceFiles:[{from:'notice.txt',to:'LICENSE.txt'}],launchers:[{file:'play.cmd',title:'Fixture',args:['--stream','--mute'],groups:['world','audio','ambience','tram']}]};
  return {opts:{target,binary,public:pub,data,repo:home,spec:put('spec.json',JSON.stringify(spec)),out:join(home,'package')},home,binary};
}
test('Unix finite folder adapter reuses asset/map/notice validation and detects launcher/binary tamper',async()=>{
  for(const target of UNIX_TARGETS){const f=fixture(target),plan=build({...f.opts,dryRun:true});assert(!existsSync(f.opts.out));assert.equal(plan.target,target);assert(plan.files.some(r=>r.path===launcherFile('play.cmd',target)));
    const result=build(f.opts);assert.equal(result.ok,true);assert.equal(result.target,target);assert(verify(f.opts.out).ok);
    const launcher=join(f.opts.out,launcherFile('play.cmd',target)),text=readFileSync(launcher,'utf8');assert(text.includes("'public/data/ujezd_now'"));assert(!text.includes('public\\data'));assert(!existsSync(join(f.opts.out,'profile')));
    const packed=await archive(f.opts.out);assert(packed.tarGz.sha256.match(/^[a-f0-9]{64}$/));const raw=gunzipSync(readFileSync(packed.tarGz.path));let at=0,entries=[];while(raw.subarray(at,at+512).some(v=>v)){const h=raw.subarray(at,at+512),str=(a,n)=>h.subarray(a,a+n).toString().split('\0')[0],name=(str(345,155)?str(345,155)+'/':'')+str(0,100),mode=parseInt(str(100,8),8),size=parseInt(str(124,12),8);entries.push({name,mode,size,type:h[156]});at+=512+Math.ceil(size/512)*512;}assert(entries.some(e=>e.name==='package/sop-native'&&e.mode===0o755));assert(entries.some(e=>e.name==='package/'+launcherFile('play.cmd',target)&&e.mode===0o755));assert(entries.every(e=>e.type===53?e.mode===0o755:e.name==='package/sop-native'||e.name==='package/'+launcherFile('play.cmd',target)?e.mode===0o755:e.mode===0o644));assert(!entries.some(e=>e.name.includes('/profile')));const extracted=join(f.home,'extracted');const restored=await extractArchive(packed.tarGz.path,extracted);assert(restored.ok);assert(readFileSync(join(extracted,launcherFile('play.cmd',target)),'utf8')===text);if(process.platform!=='win32')assert.equal(lstatSync(join(extracted,'sop-native')).mode&0o777,0o755);await assert.rejects(()=>extractArchive(packed.tarGz.path,extracted),/already exists/);await assert.rejects(()=>archive(f.opts.out),/already exists/);writeFileSync(launcher,text+'# tampered\n');assert.throws(()=>verify(f.opts.out),/hash mismatch|launcher/);
  }
});
const actualLinuxNotices=process.env.SOP_LINUX_DEPENDENCY_NOTICES;
test('authenticated Linux supplements retain every declared legacy notice path',{skip:!actualLinuxNotices},()=>{
  const f=fixture(linux),spec=JSON.parse(readFileSync(f.opts.spec));
  spec.licenceFiles=JSON.parse(readFileSync(join(root,'scripts/rust-windows-full-runtime-assets.json'))).licenceFiles;
  writeFileSync(f.opts.spec,JSON.stringify(spec));
  const result=build({...f.opts,repo:root,dependencyNotices:actualLinuxNotices});
  assert(result.dependencyNotices.upstreamSupplements.length>0);
  for(const l of spec.licenceFiles)assert.deepEqual(readFileSync(join(f.opts.out,l.to)),readFileSync(join(root,l.from)),l.to);
  assert(verify(f.opts.out).ok);
});

test('Unix package cannot borrow Windows notices or create a misleading ZIP',()=>{
  const f=fixture(linux);assert.throws(()=>build({...f.opts,zip:true}),/Windows-only/);assert(!existsSync(f.opts.out));
  const dry=build({...f.opts,dryRun:true});assert(dry.gaps.some(s=>s.includes('runtime/device')));
});
test('Unix release artifact check reads real embedded identity and refuses dirty/wrong-minimum bytes',()=>{
  const f=fixture(mac),identity={format:'sop-native-build/1',product:'Streets of Prague Native',native:'0.1.0',game:'fixture',commit:'a'.repeat(40),dirty:false};
  writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord(identity)]));
  const plan={target:mac,source:{commit:identity.commit,native:identity.native,describe:identity.game},expectedExecutable:f.binary,remappings:[],sdk:{deploymentTarget:'13.0'}};
  const proof=verifyNativeHostReleaseArtifact(plan);assert.equal(proof.sourceCommitVerified,false);assert.equal(proof.reproducibleBuildVerified,false);
  // The actual Docker source mount may already use the public virtual namespace.
  const canonical=Buffer.concat([macho(),nativeBuildRecord(identity),Buffer.from('/sop/source/rust/input.rs')]);writeFileSync(f.binary,canonical);
  assert(verifyNativeHostReleaseArtifact({...plan,remappings:[{from:'/sop/source',to:'/sop/source'}]}));
  assert.throws(()=>verifyNativeHostReleaseArtifact({...plan,remappings:[{from:'/sop/source',to:'/sop/different'}]}),/physical remap roots/);
  writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord(identity),Buffer.from('/sop/custom/input.rs')]));
  assert.throws(()=>verifyNativeHostReleaseArtifact({...plan,remappings:[{from:'/sop/custom',to:'/sop/custom'}]}),/physical remap roots/);
  writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord(identity),Buffer.from('/private-build/source/input.rs')]));
  assert.throws(()=>verifyNativeHostReleaseArtifact({...plan,remappings:[{from:'/private-build/source',to:'/private-build/source'}]}),/physical remap roots/);
  writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord(identity)]));
  const uuid=macho(),at=32+uuid.readUInt32LE(20);uuid.writeUInt32LE(3,16);uuid.writeUInt32LE(uuid.readUInt32LE(20)+24,20);uuid.writeUInt32LE(0x1b,at);uuid.writeUInt32LE(24,at+4);uuid.fill(7,at+8,at+24);writeFileSync(f.binary,Buffer.concat([uuid,nativeBuildRecord(identity)]));
  assert.throws(()=>verifyNativeHostReleaseArtifact(plan),/UUID\/build-id/);writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord(identity)]));
  assert.throws(()=>verifyNativeHostReleaseArtifact({...plan,sdk:{deploymentTarget:'14.0'}}),/minimum OS/);
  writeFileSync(f.binary,Buffer.concat([macho(),nativeBuildRecord({...identity,dirty:true})]));assert.throws(()=>verifyNativeHostReleaseArtifact(plan),/identity/);
});
// Actual transport byte mutations: no executable game or platform run involved.
function rewriteHeader(bytes,at,edit){const b=Buffer.from(bytes),h=b.subarray(at,at+512);edit(h);h.fill(32,148,156);const sum=h.reduce((a,n)=>a+n,0);h.write(sum.toString(8).padStart(6,'0')+'\0 ',148,8);return b;}
function tarRows(raw){const result=[];for(let at=0;raw.subarray(at,at+512).some(v=>v);){const h=raw.subarray(at,at+512),size=parseInt(h.toString('ascii',124,135),8),span=512+Math.ceil(size/512)*512;result.push({at,size,span});at+=span;}return result;}
test('Unix archive rejects unsafe paths, links, duplicate/unlisted entries, modes, corruption and bounds',async()=>{
 const f=fixture(linux);build(f.opts);mkdirSync(join(f.opts.out,'profile'));writeFileSync(join(f.opts.out,'profile','private-save'),'never distribute');const packed=await archive(f.opts.out),raw=gunzipSync(readFileSync(packed.tarGz.path)),rows=tarRows(raw),file=rows.find((r,i)=>i>1&&raw[r.at+156]===48);assert(file);const changeName=(h,name)=>{h.fill(0,0,100);h.fill(0,345,500);h.write(name,0,100);};
 const bad=[['traversal',rewriteHeader(raw,file.at,h=>changeName(h,'package/../escape'))],['absolute',rewriteHeader(raw,file.at,h=>changeName(h,'/escape'))],['symlink',rewriteHeader(raw,file.at,h=>{h[156]=50;h.write('../../escape',157);})],['hardlink',rewriteHeader(raw,file.at,h=>{h[156]=49;h.write('package/sop-native',157);})],['unlisted',rewriteHeader(raw,file.at,h=>changeName(h,'package/undeclared'))],['setuid',rewriteHeader(raw,file.at,h=>h.write('0004755\0',100,8))],['size-bound',rewriteHeader(raw,rows[1].at,h=>h.write('77777777777\0',124,12))],['duplicate',Buffer.concat([raw.subarray(0,raw.length-1024),raw.subarray(file.at,file.at+file.span),Buffer.alloc(1024)])],['truncated',raw.subarray(0,raw.length-512)],['trailing',Buffer.concat([raw,Buffer.from('x')])]];
 const corrupt=Buffer.from(raw);corrupt[file.at+512]^=1;bad.push(['payload',corrupt]);const checksum=Buffer.from(raw);checksum[file.at]^=1;bad.push(['checksum',checksum]);for(const[name,bytes]of bad){const p=join(f.home,name+'.tar.gz');writeFileSync(p,gzipSync(bytes));await assert.rejects(()=>extractArchive(p,join(f.home,'refused-'+name)),undefined,name);assert(!existsSync(join(f.home,'escape')));}
 const damaged=readFileSync(packed.tarGz.path);damaged[damaged.length-5]^=1;const p=join(f.home,'bad-gzip.tar.gz');writeFileSync(p,damaged);await assert.rejects(()=>extractArchive(p,join(f.home,'bad-gzip')));
});
test('existing package CLI archives and extracts a Unix fixture end-to-end',()=>{
 const f=fixture(mac);build(f.opts);const cli=join(root,'scripts/rust-package.mjs'),a=spawnSync(process.execPath,[cli,'archive',f.opts.out],{encoding:'utf8',timeout:30000});assert.equal(a.status,0,a.stderr);const packed=JSON.parse(a.stdout);assert(packed.tarGz.path.endsWith('.tar.gz'));const out=join(f.home,'cli-extracted'),b=spawnSync(process.execPath,[cli,'extract',packed.tarGz.path,'--out',out],{encoding:'utf8',timeout:30000});assert.equal(b.status,0,b.stderr);assert(JSON.parse(b.stdout).ok);assert(verify(out).ok);
});

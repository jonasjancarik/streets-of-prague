// Fixture checks for scripts/rust-package-windows.mjs. CPU-only: nothing here runs
// the game; launcher checks substitute copies of Windows' whoami.exe and cmd.exe.
//   node --test scripts/rust-package-windows.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, symlinkSync,
  unlinkSync, writeFileSync,
} from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import {
  build, classifyDll, dataClosure, importProblems, launcherText, peInfo, safeRelative, sourcePathAudit, verify, walk,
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

#!/usr/bin/env node
// Portable Windows preview of the native game: an already-built sop-native.exe, the
// map directory and the public files it reads, launchers, licences and a SHA-256
// manifest, assembled into a fresh folder. It never builds, launches or downloads
// anything. See docs/rust-windows-portable.md.
//
//   node scripts/rust-package-windows.mjs build --binary <exe> --public <dir> --data <map dir> --out <new dir>
//        [--source-commit <sha>] [--zip]
//        [--strict-source-paths] (production hygiene; developer previews report it)
//   node scripts/rust-package-windows.mjs verify <package dir>
//   node scripts/rust-package-windows.mjs imports <exe>

import {
  closeSync, fstatSync, lstatSync, mkdirSync, openSync, opendirSync, readSync,
  realpathSync, writeFileSync,
} from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCHEMA = 'sop-windows-portable-preview/1';
const MANIFEST = 'package-manifest.json';
const RUNTIME_ASSETS = 'runtime-assets.json';
const BINARY = 'sop-native.exe';
const PROFILE = 'profile';
const LIMITS = {
  files: 20000, // per enumerated tree
  depth: 8,
  fileBytes: 512 * 1024 * 1024,
  totalBytes: 4 * 1024 * 1024 * 1024,
  manifestBytes: 32 * 1024 * 1024,
};
// Names that must never be shipped. A source tree containing one is refused rather
// than silently filtered, so the package is always the whole declared directory.
const FORBIDDEN = /^(\.git|node_modules|\.local-rust|target|evidence|screenshots|\.cache|cache|saves?|profiles?|\.env.*|credentials.*|.*\.(pem|key|pfx|p12)|.*settings\.local\.json)$/i;

export class PackageError extends Error {}
const fail = (message) => { throw new PackageError(message); };
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const same = (a, b) => (process.platform === 'win32' ? a.toLowerCase() === b.toLowerCase() : a === b);
const inside = (child, parent) => {
  const rel = relative(parent, child);
  return rel === '' || (rel !== '..' && !rel.startsWith(`..${sep}`) && !isAbsolute(rel)) || same(child, parent);
};

/** Bounded whole-file read; refuses links and anything but a regular file. */
function readRegular(path, limit = LIMITS.fileBytes) {
  if (!same(realpathSync.native(path),resolve(path))) fail(`refusing linked input: ${path}`);
  const st = lstatSync(path);
  if (st.isSymbolicLink()) fail(`refusing link: ${path}`);
  if (!st.isFile()) fail(`not a regular file: ${path}`);
  if (st.size > limit) fail(`file exceeds ${limit} bytes: ${path}`);
  const fd = openSync(path, 'r');
  try {
    const opened = fstatSync(fd);
    if (!opened.isFile() || opened.dev !== st.dev || opened.ino !== st.ino) fail(`file changed before read: ${path}`);
    const size = opened.size;
    if (size > limit) fail(`file exceeds ${limit} bytes: ${path}`);
    const bytes = Buffer.alloc(size);
    let at = 0;
    while (at < size) {
      const n = readSync(fd, bytes, at, size - at, at);
      if (n === 0) break;
      at += n;
    }
    if (at !== size) fail(`short read: ${path}`);
    const after = fstatSync(fd);
    if (after.size !== size || after.mtimeMs !== opened.mtimeMs) fail(`file changed while reading: ${path}`);
    return bytes;
  } finally {
    closeSync(fd);
  }
}

/** Finite walk of a directory tree: no links/junctions, bounded count, depth and bytes. */
export function walk(root, { skip = () => false, forbid = true, entryLimit = LIMITS.files } = {}) {
  if (!Number.isInteger(entryLimit)||entryLimit<1||entryLimit>LIMITS.files) fail('directory entry limit outside admitted bounds');
  const files = [];
  let bytes = 0, count = 0;
  const visit = (dir, rel, depth) => {
    if (depth > LIMITS.depth) fail(`directory deeper than ${LIMITS.depth}: ${dir}`);
    const directory = opendirSync(dir);
    try { for (let entry; (entry = directory.readSync()) !== null;) {
      if (++count > entryLimit) fail(`more than ${entryLimit} directory entries under ${root}`);
      const path = join(dir, entry.name);
      const r = rel ? `${rel}/${entry.name}` : entry.name;
      if (skip(r)) continue;
      if (forbid && FORBIDDEN.test(entry.name)) fail(`refusing to package ${r} (cache, profile, credential or toolchain name) from ${root}`);
      const st = lstatSync(path);
      if (st.isSymbolicLink() || entry.isSymbolicLink()) fail(`refusing link or junction: ${path}`);
      if (st.isDirectory()) visit(path, r, depth + 1);
      else if (st.isFile()) {
        if (files.length >= LIMITS.files) fail(`more than ${LIMITS.files} files under ${root}`);
        if (st.size > LIMITS.fileBytes) fail(`file exceeds ${LIMITS.fileBytes} bytes: ${path}`);
        bytes += st.size;
        if (bytes > LIMITS.totalBytes) fail(`more than ${LIMITS.totalBytes} bytes under ${root}`);
        files.push({ rel: r, path, bytes: st.size });
      } else fail(`refusing special file: ${path}`);
    } } finally { directory.closeSync(); }
  };
  visit(root, '', 0);
  return files.sort((a,b) => a.rel < b.rel ? -1 : a.rel > b.rel ? 1 : 0);
}

/** Relative path inside a package/source root: no traversal, absolute, drive or stream syntax. */
export function safeRelative(rel) {
  if (typeof rel !== 'string' || rel === '' || rel.length > 260) fail(`invalid relative path: ${rel}`);
  if (/[\\:*?"<>|\x00-\x1f]/.test(rel) || rel.startsWith('/')) fail(`invalid relative path: ${rel}`);
  for (const part of rel.split('/')) {
    if (part === '' || part === '.' || part === '..' || /[. ]$/.test(part)) fail(`invalid relative path: ${rel}`);
    if (/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(part)) fail(`invalid relative path: ${rel}`);
  }
  return rel;
}

/** No intermediate directory link may escape an approved input root. */
function within(root, rel) {
  safeRelative(rel);
  let path=root;
  for (const part of rel.split('/')) {
    path=join(path,part);
    if (lstatSync(path).isSymbolicLink()) fail(`refusing linked input ${rel}`);
  }
  if (!inside(realpathSync.native(path),root)) fail(`input escapes declared root: ${rel}`);
  return path;
}
function validateSpec(spec) {
  if (spec?.schema !== 'sop-native-runtime-assets/1') fail('unknown runtime asset manifest schema');
  const paths=(values) => {
    if (!Array.isArray(values)||values.length>1024) fail('runtime asset list budget');
    for (const value of values) safeRelative(value);
  };
  if (!spec.groups || Object.keys(spec.groups).length<1 || Object.keys(spec.groups).length>32) fail('runtime asset groups budget');
  for (const group of Object.values(spec.groups)) paths(group.files);
  paths(spec.dataRequired?.files);paths(spec.publicLicenceFiles);
  if (!Array.isArray(spec.licenceFiles)||spec.licenceFiles.length>128) fail('licence list budget');
  for (const licence of spec.licenceFiles) { safeRelative(licence.from);safeRelative(licence.to); }
  if (!Array.isArray(spec.launchers)||spec.launchers.length<1||spec.launchers.length>8) fail('launcher list budget');
  const names=new Set();
  for (const launcher of spec.launchers) {
    safeRelative(launcher.file);
    if (!/^[a-z0-9-]+\.cmd$/.test(launcher.file)||names.has(launcher.file.toLowerCase())) fail('invalid or duplicate launcher');
    names.add(launcher.file.toLowerCase());
    if (typeof launcher.title!=='string'||!/^[A-Za-z0-9 ,().+-]{1,120}$/.test(launcher.title)) fail('invalid launcher title');
    if (!Array.isArray(launcher.args)||launcher.args.length>16||launcher.args.some(a=>!/^--[a-z-]+$/.test(a))) fail('invalid launcher arguments');
    if (!Array.isArray(launcher.groups)||launcher.groups.length<1||launcher.groups.length>32||launcher.groups.some(g=>!Object.hasOwn(spec.groups,g))) fail('unknown launcher asset group');
    const required={ '--stream':['world','audio','ambience','tram'], '--source-atmosphere':['sky'], '--traffic':['world'], '--crowd':['crowd'], '--cycles':['crowd'], '--mute':[] };
    if (!launcher.args.includes('--stream')) fail('only streamed preview launchers are admitted');
    for (const flag of launcher.args) {
      if (!Object.hasOwn(required,flag)) fail(`unsupported preview launcher flag ${flag}`);
      if (required[flag].some(g=>!launcher.groups.includes(g))) fail(`launcher ${flag} lacks required asset group`);
    }
    if (launcher.args.includes('--crowd')&&!launcher.args.includes('--traffic')) fail('crowd requires traffic');
    if (launcher.args.includes('--cycles')&&(!launcher.args.includes('--crowd')||!launcher.args.includes('--source-atmosphere'))) fail('cycles require crowd and source atmosphere');
  }
  return spec;
}

/** Local preview diagnostic; strict builds may reject host source locations. No
 * matched private strings are emitted into the distributable manifest. */
export function sourcePathAudit(bytes) {
  let windowsUsers=0, unixHomes=0, localToolchain=0;
  for (const text of [bytes.toString('latin1'),bytes.toString('utf16le'),bytes.subarray(1).toString('utf16le')]) {
    windowsUsers += [...text.matchAll(/[A-Za-z]:[\\/]Users[\\/]/g)].length;
    unixHomes += [...text.matchAll(/\/(?:home|Users)\/[A-Za-z0-9_.-]+\//g)].length;
    localToolchain += [...text.matchAll(/\.local-rust[\\/]/g)].length;
  }
  return {windowsUsers,unixHomes,localToolchain,clean:windowsUsers+unixHomes+localToolchain===0};
}

// ---------------------------------------------------------------- PE imports

const SYSTEM_DLLS = new Set(`kernel32 kernelbase ntdll user32 gdi32 gdiplus advapi32 ole32 oleaut32
  shell32 shlwapi shcore ws2_32 mswsock bcrypt bcryptprimitives crypt32 secur32 sspicli ncrypt userenv
  winmm imm32 uxtheme dwmapi comctl32 comdlg32 setupapi cfgmgr32 propsys d3d12 d3d11 dxgi d3dcompiler_47
  opengl32 dcomp dwrite d2d1 avrt ksuser mmdevapi hid powrprof version winhttp wininet iphlpapi dnsapi
  normaliz rpcrt4 combase xinput1_4 xinput9_1_0 dbghelp psapi msvcrt ucrtbase oleacc msctf dinput8
  wtsapi32 netapi32 wldap32 nsi msimg32 synchronization winusb dsound mfplat mfreadwrite
  windows.storage`.split(/\s+/).filter(Boolean).map((n) => `${n}.dll`));
// Supplied by the GPU driver or optional diagnostics; never bundled.
const DRIVER_DLLS = new Set(['vulkan-1.dll', 'nvapi64.dll', 'atiadlxx.dll', 'amd_ags_x64.dll']);
const OPTIONAL_DLLS = new Set(['dxcompiler.dll', 'dxil.dll', 'libegl.dll', 'libglesv2.dll',
  'winpixgpucapturer.dll', 'renderdoc.dll', 'd3d12sdklayers.dll', 'd3d12core.dll']);
const VC_RUNTIME = /^(vcruntime140(_1)?|msvcp140(_\d+|_atomic_wait|_codecvt_ids)?|concrt140|vccorlib140)\.dll$/i;
const MINGW_RUNTIME = /^(libunwind|libc\+\+|libwinpthread-1|libgcc_s_seh-1|libstdc\+\+-6)\.dll$/i;

export function classifyDll(name) {
  const n = name.toLowerCase();
  if (/^(api|ext)-ms-win-/.test(n) || SYSTEM_DLLS.has(n)) return 'system';
  if (DRIVER_DLLS.has(n)) return 'driver';
  if (OPTIONAL_DLLS.has(n)) return 'optional';
  if (VC_RUNTIME.test(n)) return 'vc-runtime';
  if (MINGW_RUNTIME.test(n)) return 'mingw-runtime';
  return 'unclassified';
}

/** Static and delay-load imports from PE metadata, plus .dll names in string data. */
export function peInfo(bytes) {
  const u16 = (o) => bytes.readUInt16LE(o);
  const u32 = (o) => bytes.readUInt32LE(o);
  if (bytes.length < 0x40 || u16(0) !== 0x5a4d) fail('not a PE file (no MZ header)');
  const pe = u32(0x3c);
  if (pe + 24 > bytes.length || u32(pe) !== 0x4550) fail('not a PE file (no PE signature)');
  const machine = u16(pe + 4);
  const sections = u16(pe + 6);
  const timestamp = u32(pe + 8);
  const optSize = u16(pe + 20);
  const opt = pe + 24;
  if (optSize<2||opt+optSize>bytes.length) fail('PE optional header out of range');
  const magic = u16(opt);
  if (magic !== 0x20b && magic !== 0x10b) fail('unknown PE optional header');
  const minimum=magic===0x20b?112:96;
  if (optSize<minimum) fail('PE optional header is truncated');
  const subsystem = u16(opt + 68);
  const dirBase = opt + (magic === 0x20b ? 112 : 96);
  const dirCount = u32(opt + (magic === 0x20b ? 108 : 92));
  if (dirCount>16||minimum+dirCount*8>optSize) fail('PE directory table out of range');
  const table = opt + optSize;
  if (sections<1 || sections > 96 || table + sections * 40 > bytes.length) fail('PE section table out of range');
  const secs = [];
  for (let i = 0; i < sections; i++) {
    const s = table + i * 40;
    const section={ va: u32(s + 12), vsize: u32(s + 8), raw: u32(s + 20), rawSize: u32(s + 16) };
    if (section.raw+section.rawSize>bytes.length) fail('PE raw section out of range');
    secs.push(section);
  }
  const offset = (rva, length=1) => {
    for (const s of secs) {
      if (rva >= s.va && rva < s.va + Math.max(s.vsize, s.rawSize)) {
        const o = rva - s.va + s.raw;
        if (rva - s.va +length> s.rawSize || o+length>bytes.length) fail('PE RVA outside raw data');
        return o;
      }
    }
    fail(`PE RVA ${rva} outside sections`);
  };
  const cstring = (o) => {
    const end = bytes.indexOf(0, o);
    if (end < 0 || end - o > 255) fail('PE DLL name out of range');
    const name=bytes.toString('latin1', o, end);
    if (!/^[A-Za-z0-9_.+-]{1,251}\.dll$/i.test(name)) fail('invalid PE DLL name');
    return name;
  };
  const directory = (index) => (index < dirCount ? { rva: u32(dirBase + index * 8), size: u32(dirBase + index * 8 + 4) } : { rva: 0, size: 0 });
  const names = (index, stride, nameAt) => {
    const dir = directory(index);
    const out = [];
    if (!dir.rva) return out;
    if (dir.size<stride) fail('PE import directory size');
    for (let i = 0; i < 4096; i++) {
      if ((i+1)*stride>dir.size) fail('PE unterminated import directory');
      const o=offset(dir.rva+i*stride,stride);
      if (bytes.subarray(o, o + stride).every((b) => b === 0)) return out;
      let rva=u32(o+nameAt);
      if (index===13) {
        const attrs=u32(o);
        if (attrs!==0&&attrs!==1) fail('unsupported PE delay-import attributes');
        if (attrs===0) {
          const base=magic===0x20b?bytes.readBigUInt64LE(opt+24):BigInt(u32(opt+28));
          const delta=BigInt(rva)-base;
          if (delta<0n||delta>0xffffffffn) fail('unsupported PE delay-import VA');
          rva=Number(delta);
        }
      }
      out.push(cstring(offset(rva)));
    }
    fail('PE import table too long');
  };
  const imports = names(1, 20, 12);
  const delayImports = names(13, 32, 4);
  // LoadLibrary targets cannot be enumerated from metadata. Record .dll names found
  // in narrow or UTF-16 strings so a reviewer sees what the binary may load at run time.
  // Rust string literals are packed without separators, so a match such as
  // "darkmode_explorerntdll.dll" is reduced to the known DLL name it ends with.
  const known = [...SYSTEM_DLLS, ...DRIVER_DLLS, ...OPTIONAL_DLLS].sort((a, b) => b.length - a.length);
  const found = new Set();
  const narrow = /[A-Za-z0-9_+-]{1,60}\.dll(?![A-Za-z0-9])/gi;
  const texts = [bytes.toString('latin1'), bytes.toString('utf16le'), bytes.subarray(1).toString('utf16le')];
  for (const text of texts) {
    for (const m of text.matchAll(narrow)) {
      const name = m[0].toLowerCase();
      found.add(known.find((k) => name.endsWith(k)) ?? name);
    }
  }
  const loaded = new Set([...imports, ...delayImports].map((n) => n.toLowerCase()));
  const runtimeNames = [...found].filter((n) => !loaded.has(n)).sort();
  return {
    machine: machine === 0x8664 ? 'x64' : machine === 0xaa64 ? 'arm64' : machine === 0x14c ? 'x86' : `0x${machine.toString(16)}`,
    format: magic === 0x20b ? 'PE32+' : 'PE32',
    subsystem: subsystem === 2 ? 'windows' : subsystem === 3 ? 'console' : String(subsystem),
    linkTimestamp: timestamp,
    imports: imports.map((dll) => ({ dll, class: classifyDll(dll) })),
    delayImports: delayImports.map((dll) => ({ dll, class: classifyDll(dll) })),
    stringDllNames: runtimeNames.map((dll) => ({ dll, class: classifyDll(dll) })),
  };
}

/** Required imports must all be Windows system DLLs; nothing else is shipped. */
export function importProblems(info) {
  return [...info.imports, ...info.delayImports]
    .filter((i) => i.class !== 'system')
    .map((i) => `${i.dll} (${i.class}) is imported but this preview ships no DLLs; rebuild statically or extend the packager with an explicit, licensed local copy`);
}

// ------------------------------------------------------------- map closure

/** Every file the native readers request for each tile listed in index.json. */
export function dataClosure(index, readTile) {
  if (!index || index.format !== 2 || !Array.isArray(index.tiles)) fail('map index.json is not format 2 with a tile list');
  if (index.tiles.length === 0 || index.tiles.length > 4096) fail('map index tile count outside 1..4096');
  const suffix = index.gzip ? '.gz' : '';
  for (const list of [index.tin?.tiles??[],index.terrain?.structures??[]]) {
    if (!Array.isArray(list)||list.length>4096||list.some(id=>typeof id!=='string'||!/^\d{1,10}_\d{1,10}$/.test(id))) fail('map optional tile manifest budget/identity');
  }
  const tin = new Set(index.tin?.tiles ?? []);
  const levels = new Set(index.terrain?.structures ?? []);
  const required = [];
  const seen=new Set();
  for (const t of index.tiles) {
    if (!Array.isArray(t) || !Number.isInteger(t[0]) || !Number.isInteger(t[1]) || t[0] < 0 || t[1] < 0 ||t[0]>0xffffffff||t[1]>0xffffffff) fail('invalid tile entry in index.json');
    const id = `${t[0]}_${t[1]}`;
    if (seen.has(id)) fail('duplicate map tile identity');seen.add(id);
    const key = `tiles/${id}`;
    required.push(`${key}.json`, `${key}.height.bin${suffix}`);
    const tile = readTile(`${key}.json`);
    if (tile?.ipr != null) required.push(`${key}.ipr.bin${suffix}`);
    if (tin.has(id)) required.push(`${key}.tin.bin.gz`);
    if (levels.has(id)) required.push(`${key}.levels.bin${suffix}`);
  }
  return required;
}

// ---------------------------------------------------------------- launchers

/** Batch launcher: relative paths after pushd, so spaces, parentheses and & in the
 * folder name never reach a parenthesised block or an unquoted argument. */
export function launcherText(launcher, area) {
  const args = [...launcher.args, '--assets', '"public"', '--data', `"public\\data\\${area}"`, '--save-dir', `"${PROFILE}"`];
  for (const a of launcher.args) if (!/^--[a-z-]+$/.test(a)) fail(`launcher argument is not a plain flag: ${a}`);
  if (!/^[a-z0-9_-]+$/.test(area)) fail(`unsafe map directory name: ${area}`);
  return [
    '@echo off',
    'setlocal EnableExtensions DisableDelayedExpansion',
    `rem Streets of Prague native Windows PREVIEW: ${launcher.title}.`,
    'rem Generated by scripts/rust-package-windows.mjs. Not a finished release.',
    'pushd "%~dp0" || goto :nofolder',
    `if not exist "${PROFILE}\\" mkdir "${PROFILE}" || goto :noprofile`,
    'echo Starting Streets of Prague (native preview). Close the game window to exit.',
    `echo Log: ${PROFILE}\\last-run.log`,
    `"%~dp0${BINARY}" ${args.join(' ')} %* > "${PROFILE}\\last-run.log" 2>&1`,
    'set "SOP_EXIT=%ERRORLEVEL%"',
    'popd',
    'if "%SOP_EXIT%"=="0" exit /b 0',
    'echo.',
    `echo The game exited with code %SOP_EXIT%. See ${PROFILE}\\last-run.log in the package folder.`,
    'pause',
    'exit /b %SOP_EXIT%',
    ':nofolder',
    'echo Cannot open the package folder.',
    'pause',
    'exit /b 1',
    ':noprofile',
    `echo Cannot create the writable ${PROFILE} folder; extract the package somewhere writable.`,
    'popd',
    'pause',
    'exit /b 1',
    '',
  ].join('\r\n');
}

function readmeText(spec, index, launchers) {
  return [
    'Streets of Prague - native Windows PREVIEW',
    '==========================================',
    '',
    'An unfinished preview of the native (Rust/wgpu) port: third-person walking and',
    'Physical driving on the streamed Ujezd map. Not a release; many features of the',
    'browser game are not in it yet. It has not been validated on other machines.',
    '',
    'Run: extract the WHOLE folder somewhere writable, then double-click',
    ...launchers.map((l) => `  ${l.file.padEnd(20)} ${l.title}`),
      'No Rust, Node or server is needed. The map is local; optional live internet',
      'radio needs a connection. Windows 10/11 x64 and a',
    'GPU with Direct3D 12 or Vulkan drivers are expected. Sound is on; add --mute to',
    'the command line (e.g. play.cmd --mute) to play silently.',
    '',
    `Saves, settings and the last run's log go in the ${PROFILE}\\ folder created next`,
    'to the launchers. Delete it to start fresh. Resume the autosave with:',
    '  play.cmd --resume auto',
    '',
    'Controls: W/S or Up/Down walk, or accelerate/brake/reverse; A/D or Left/Right turn;',
    'Shift run; Space handbrake; E enter/exit a nearby stopped car; right mouse drag',
    'orbits the camera; C centres it; 1/2/3 third person/overhead/eye height; P pause;',
    'R tune radio while driving (Shift+R previous); Q horn; M sound; Esc opens the',
    'pause/save menu; F10 audio settings. Load saves through Saved Games in the menu.',
    '',
    `Map: ${index.area}, built ${index.built}${index.pipeline == null ? '' : ` (pipeline ${index.pipeline})`}.`,
    `Integrity: ${MANIFEST} lists the SHA-256 of every file. Check one in PowerShell with`,
    '  Get-FileHash sop-native.exe',
    '',
    'Licences and credits: licences\\ (code: AGPL-3.0; map data, sounds, avatars and',
    'models keep their own licences, listed in licences\\README-credits.md,',
    'public\\audio\\SOURCES.md and public\\rocketbox\\LICENSE.md).',
    '',
  ].join('\r\n');
}

// ------------------------------------------------------------------- build

function assertFreshOutput(out, rawOut) {
  if (rawOut.split(/[\\/]+/).includes('..')) fail('--out must not contain .. segments');
  const parent = dirname(out);
  let realParent;
  try {
    realParent = realpathSync.native(parent);
  } catch {
    fail(`output parent directory does not exist: ${parent}`);
  }
  if (!same(realParent, parent)) fail(`output parent resolves through a link or junction (${parent} -> ${realParent})`);
  try {
    lstatSync(out);
    fail(`output already exists; choose a fresh directory (nothing was deleted or merged): ${out}`);
  } catch (e) {
    if (e instanceof PackageError) throw e;
    if (e.code !== 'ENOENT') throw e;
  }
  return join(realParent, basename(out));
}

function realInput(path, kind) {
  let real;
  try {
    real = realpathSync.native(resolve(path));
  } catch {
    fail(`${kind} not found: ${path}`);
  }
  return real;
}

function git(repo, args) {
  try {
    return execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], timeout: 15000 }).trim();
  } catch {
    return null;
  }
}

export function build(opts) {
  if (opts.sourceCommit != null && !/^[0-9a-f]{40}$/i.test(opts.sourceCommit)) fail('--source-commit must be a full40-digit git hash');
  const repo = realInput(opts.repo ?? resolve(dirname(fileURLToPath(import.meta.url)), '..'), 'repository');
  const binary = realInput(opts.binary ?? fail('--binary <sop-native.exe> is required'), 'binary');
  const pub = realInput(opts.public ?? fail('--public <public dir> is required'), 'public directory');
  const data = realInput(opts.data ?? fail('--data <map dir> is required'), 'map data directory');
  const specPath = realInput(opts.spec ?? join(repo, 'scripts', 'rust-windows-runtime-assets.json'), 'runtime asset manifest');
  if (!opts.out) fail('--out <fresh directory> is required');
  const out = assertFreshOutput(resolve(opts.out), opts.out);
  safeRelative(basename(out));
  if (!lstatSync(pub).isDirectory() || !lstatSync(data).isDirectory()) fail('--public and --data must be directories');

  const spec = JSON.parse(readRegular(specPath, 1 << 20).toString('utf8'));
  validateSpec(spec);
  const licenceFiles = spec.licenceFiles.map((l) => ({ from: within(repo, l.from), to: l.to }));

  // Disjointness: the fresh output must not sit inside, or contain, any input.
  const sources = [['binary', binary], ['public', pub], ['data', data], ['spec', specPath], ...licenceFiles.map((l) => ['licence', l.from])];
  for (const [kind, path] of sources) {
    if (inside(out, path) || inside(path, out)) fail(`output ${out} overlaps ${kind} input ${path}`);
  }

  // Inputs, all read before anything is written.
  const exe = readRegular(binary);
  const pe = peInfo(exe);
  if (pe.machine !== 'x64') fail(`binary is ${pe.machine}, expected x64`);
  const peProblems = importProblems(pe);
  if (peProblems.length) fail(`binary has non-system DLL imports:\n  ${peProblems.join('\n  ')}`);
  const sourcePaths = sourcePathAudit(exe);
  if (opts.strictSourcePaths && !sourcePaths.clean) fail('binary contains host source paths; provide a remapped build (input unchanged)');

  const indexBytes = readRegular(join(data, 'index.json'), 64 << 20);
  const index = JSON.parse(indexBytes.toString('utf8'));
  const area = basename(data);
  if (!/^[a-z0-9_-]+$/.test(area)) fail(`unsafe map directory name: ${area}`);
  const dataFiles = walk(data);
  const dataSet = new Set(dataFiles.map((f) => f.rel));
  const readTile = (rel) => {
    if (!dataSet.has(rel)) return null;
    return JSON.parse(readRegular(join(data, rel), 64 << 20).toString('utf8'));
  };
  const missing = [];
  for (const rel of [...spec.dataRequired.files, ...dataClosure(index, readTile)]) {
    if (!dataSet.has(rel)) missing.push(`data/${rel}`);
  }

  const launchers = spec.launchers;
  const groups = new Set(launchers.flatMap((l) => l.groups));
  const publicFiles = new Set(spec.publicLicenceFiles.map(safeRelative));
  for (const g of groups) {
    const group = spec.groups[g] ?? fail(`launcher uses unknown asset group ${g}`);
    for (const f of group.files) publicFiles.add(safeRelative(f));
  }
  const publicList = [...publicFiles].sort();
  for (const rel of publicList) {
    try {
      const st = lstatSync(within(pub, rel));
      if (st.isSymbolicLink() || !st.isFile()) missing.push(`public/${rel} (not a regular file)`);
    } catch (error) {
      missing.push(`public/${rel}: ${error.message}`);
    }
  }
  if (missing.length) fail(`required runtime files are missing; no package written:\n  ${missing.join('\n  ')}`);

  // Preflight the complete output namespace/count/size before creating a folder.
  // Copying remains sequential; a late input mutation leaves a failed fresh
  // artifact for inspection, never a silently merged or overwritten package.
  const plan=[], names=new Set(), directories=new Set();let total=0;
  const add=(rel,role,path,bytes,source)=>{
    safeRelative(rel);
    if (/\.dll$/i.test(rel)) fail('this preview never redistributes DLLs');
    if (rel.split('/').some(part=>FORBIDDEN.test(part))) fail(`forbidden package path ${rel}`);
    if (names.has(rel.toLowerCase())) fail(`duplicate package path ${rel}`);
    if (directories.has(rel.toLowerCase())) fail(`file/directory package conflict ${rel}`);
    const parts=rel.toLowerCase().split('/');
    for (let n=1;n<parts.length;n++) {
      const directory=parts.slice(0,n).join('/');
      if (names.has(directory)) fail(`file/directory package conflict ${rel}`);
      directories.add(directory);
    }
    names.add(rel.toLowerCase());
    const st=bytes ? null : lstatSync(path);
    if (st && (!st.isFile()||st.isSymbolicLink())) fail(`not a regular source file: ${rel}`);
    const size=bytes ? bytes.length : st.size;
    if (size>LIMITS.fileBytes||plan.length>=LIMITS.files||(total+=size)>LIMITS.totalBytes) fail('complete package file/byte budget');
    plan.push({rel,role,path,bytes,source});
  };
  add(BINARY,'binary',null,exe);
  for (const rel of publicList) add(`public/${rel}`,'asset',within(pub,rel),null,`public/${rel}`);
  for (const f of dataFiles) add(`public/data/${area}/${f.rel}`,'data',f.path,null,`data/${f.rel}`);
  for (const l of licenceFiles) add(l.to,'licence',l.from);
  add(RUNTIME_ASSETS,'spec',null,readRegular(specPath));
  for (const l of launchers) add(l.file,'launcher',null,Buffer.from(launcherText(l,area)));
  add('README-PREVIEW.txt','readme',null,Buffer.from(readmeText(spec,index,launchers)));
  if (names.has(MANIFEST)) fail('reserved manifest filename');
  mkdirSync(out);
  const files = [];
  const put = (rel, bytes, role, source) => {
    safeRelative(rel);
    const to = join(out, ...rel.split('/'));
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, bytes, { flag: 'wx' });
    files.push({ path: rel, role, bytes: bytes.length, sha256: sha256(bytes), ...(source ? { source } : {}) });
  };
  for (const f of plan) put(f.rel,f.bytes??readRegular(f.path),f.role,f.source);

  const packagerCommit = git(repo, ['rev-parse', 'HEAD']);
  const packagerDirty = git(repo, ['status', '--porcelain', '--', 'scripts/rust-package-windows.mjs', 'scripts/rust-windows-runtime-assets.json']);
  const binaryFile = files.find((f) => f.path === BINARY);
  const manifest = {
    schema: SCHEMA,
    preview: true,
    notice: 'Native Windows preview. Not a release; not validated on other devices; incomplete compared with the browser game.',
    created: new Date().toISOString(),
    packager: { commit: packagerCommit, dirty: packagerDirty === null ? null : packagerDirty !== '', node: process.version,
      scriptSha256:sha256(readRegular(fileURLToPath(import.meta.url))),assetSpecSha256:sha256(readRegular(specPath)) },
    binary: {
      path: BINARY,
      sha256: binaryFile.sha256,
      bytes: binaryFile.bytes,
      sourceCommit: opts.sourceCommit ?? null,
      sourceCommitVerified: false,
      version: 'unversioned: sop-native has no --version; identify it by sha256',
      pe,
      sourcePaths,
    },
    data: {
      directory: `public/data/${area}`,
      area: index.area,
      format: index.format,
      built: index.built,
      pipeline: index.pipeline,
      tiles: index.tiles.length,
      indexSha256: sha256(indexBytes),
      files: dataFiles.length,
      bytes: dataFiles.reduce((n, f) => n + f.bytes, 0),
    },
    launchers: launchers.map((l) => ({ file: l.file, title: l.title, args: l.args, groups: l.groups })),
    profile: { directory: PROFILE, created: 'by the launcher on first run; excluded from verification' },
    gaps: [
      'Not launched or device-validated by the packager.',
      ...(!sourcePaths.clean ? ['Developer binary contains host source locations in diagnostic strings; use a remapped build for release.'] : []),
      'Third-party Rust crate licence aggregation remains release work.',
      'Corresponding source is not bundled; binary.sourceCommit is as supplied, not verified against the binary.',
      'GPU driver DLLs (Direct3D 12/Vulkan) come from the system; optional runtime-loaded DLLs are not shipped.',
    ],
    files: files.sort((a, b) => (a.path < b.path ? -1 : 1)),
  };
  writeFileSync(join(out, MANIFEST), JSON.stringify(manifest, null, 2) + '\n', { flag: 'wx' });
  const result = verify(out);
  if (opts.zip) result.zip = zip(out);
  return result;
}

function zip(out) {
  const target = `${out}.zip`;
  try {
    lstatSync(target);
    fail(`zip already exists: ${target}`);
  } catch (e) {
    if (e instanceof PackageError) throw e;
    if (e.code !== 'ENOENT') throw e;
  }
  const tar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe');
  execFileSync(tar, ['-a', '-c', '-f', target, '-C', dirname(out), '--', basename(out)], { stdio: 'inherit', timeout: 600000 });
  return { path: target, sha256: sha256(readRegular(target, 2 ** 31 - 1)) };
}

// ------------------------------------------------------------------ verify

/** Integrity and required-file check of a built package; never runs the game. */
export function verify(dir) {
  const root = realInput(dir, 'package directory');
  const problems = [];
  const manifestRaw=readRegular(join(root,MANIFEST),LIMITS.manifestBytes);
  const manifest = JSON.parse(manifestRaw.toString('utf8'));
  if (/\b[A-Za-z]:[\\/]/.test(manifestRaw.toString('utf8'))||!sourcePathAudit(manifestRaw).clean) fail('absolute host path in package manifest');
  if (manifest.schema !== SCHEMA) fail(`unknown package schema: ${manifest.schema}`);
  if (manifest.preview !== true) problems.push('manifest does not mark the package as a preview');
  if (!Array.isArray(manifest.files)||manifest.files.length<1||manifest.files.length>LIMITS.files) fail('manifest file-count budget');
  if (manifest.binary?.sourceCommit != null&&!/^[0-9a-f]{40}$/i.test(manifest.binary.sourceCommit)) fail('invalid claimed source commit');
  let total=0;
  const listed = new Map();
  for (const f of manifest.files ?? []) {
    try {
      safeRelative(f.path);
      if (!Number.isSafeInteger(f.bytes)||f.bytes<0||f.bytes>LIMITS.fileBytes||!/^([0-9a-f]{64})$/.test(f.sha256)) fail(`invalid manifest size/hash ${f.path}`);
      if (!['binary','asset','data','licence','spec','launcher','readme'].includes(f.role)) fail(`invalid manifest role ${f.path}`);
      if (f.source != null) safeRelative(f.source);
      if ((total+=f.bytes)>LIMITS.totalBytes) fail('complete manifest byte budget');
    } catch (e) {
      problems.push(e.message);
      continue;
    }
    if (listed.has(f.path.toLowerCase())) problems.push(`duplicate manifest entry ${f.path}`);
    listed.set(f.path.toLowerCase(), f);
  }
  try {
    const profile=lstatSync(join(root,PROFILE));
    if (!profile.isDirectory()||profile.isSymbolicLink()) fail('portable profile must be a real local directory');
  } catch(error) { if (error.code!=='ENOENT') throw error; }
  const present = walk(root, { skip: (r) => r === MANIFEST || r === PROFILE, forbid: true });
  const presentSet = new Set(present.map((f) => f.rel.toLowerCase()));
  for (const f of present) if (!listed.has(f.rel.toLowerCase())) problems.push(`unlisted file ${f.rel}`);
  for (const f of listed.values()) {
    if (!presentSet.has(f.path.toLowerCase())) {
      problems.push(`missing ${f.path}`);
      continue;
    }
    const bytes = readRegular(join(root, ...f.path.split('/')));
    if (bytes.length !== f.bytes || sha256(bytes) !== f.sha256) problems.push(`hash mismatch ${f.path}`);
  }

  const has = (rel) => listed.has(rel.toLowerCase()) && presentSet.has(rel.toLowerCase());
  const read = (rel) => readRegular(join(root, ...rel.split('/')), 64 << 20);
  if (!has(BINARY)) problems.push(`missing ${BINARY}`);
  else {
    const exe = readRegular(join(root, BINARY));
    if (sha256(exe) !== manifest.binary?.sha256) problems.push('binary identity differs from manifest');
    const pe = peInfo(exe);
    if (pe.machine!=='x64') problems.push('binary is not x64');
    if (manifest.binary?.bytes!==exe.length||manifest.binary.path!==BINARY) problems.push('binary metadata differs from actual file');
    if (JSON.stringify(pe)!==JSON.stringify(manifest.binary.pe)) problems.push('PE dependency report differs from actual file');
    if (manifest.binary.sourcePaths!=null&&JSON.stringify(sourcePathAudit(exe))!==JSON.stringify(manifest.binary.sourcePaths)) problems.push('binary source-path report differs');
    problems.push(...importProblems(pe));
  }
  if (!has(RUNTIME_ASSETS)) fail(`missing ${RUNTIME_ASSETS}`);
  const spec = validateSpec(JSON.parse(read(RUNTIME_ASSETS).toString('utf8')));
  if (manifest.packager?.assetSpecSha256!=null&&manifest.packager.assetSpecSha256!==sha256(read(RUNTIME_ASSETS))) problems.push('runtime asset specification identity differs');
  if (!has('README-PREVIEW.txt')) problems.push('missing README-PREVIEW.txt');
  if (JSON.stringify(spec.launchers.map(l=>({file:l.file,title:l.title,args:l.args,groups:l.groups})))!==JSON.stringify(manifest.launchers)) problems.push('launcher metadata differs from runtime spec');
  const dataDir = manifest.data?.directory ?? '';
  const area = dataDir.split('/').pop();
  if (!/^public\/data\/[a-z0-9_-]+$/.test(dataDir)) problems.push(`bad data directory ${dataDir}`);
  else {
    const indexRel = `${dataDir}/index.json`;
    if (!has(indexRel)) problems.push(`missing ${indexRel}`);
    else {
      const indexBytes = read(indexRel);
      if (sha256(indexBytes) !== manifest.data.indexSha256) problems.push('map index identity differs from manifest');
      const index = JSON.parse(indexBytes.toString('utf8'));
      if (index.area!==manifest.data.area||index.format!==manifest.data.format||index.built!==manifest.data.built||index.tiles.length!==manifest.data.tiles) problems.push('map metadata differs from actual index');
      const dataFiles=[...listed.values()].filter(f=>f.role==='data');
      if (dataFiles.some(f=>!f.path.startsWith(`${dataDir}/`))||dataFiles.length!==manifest.data.files||dataFiles.reduce((n,f)=>n+f.bytes,0)!==manifest.data.bytes) problems.push('map file totals differ from manifest');
      const tile = (rel) => (has(`${dataDir}/${rel}`) ? JSON.parse(read(`${dataDir}/${rel}`).toString('utf8')) : null);
      for (const rel of [...spec.dataRequired.files, ...dataClosure(index, tile)]) if (!has(`${dataDir}/${rel}`)) problems.push(`missing map file ${dataDir}/${rel}`);
    }
  }
  for (const l of spec.licenceFiles) if (!has(l.to)) problems.push(`missing licence ${l.to}`);
  for (const rel of spec.publicLicenceFiles) if (!has(`public/${rel}`)) problems.push(`missing licence public/${rel}`);
  for (const l of spec.launchers) {
    if (!has(l.file)) {
      problems.push(`missing launcher ${l.file}`);
      continue;
    }
    // Offered flags must match the shipped launcher text and have every asset group.
    if (read(l.file).toString('utf8') !== launcherText(l, area)) problems.push(`launcher ${l.file} differs from its declared arguments`);
    for (const g of l.groups) {
      for (const f of spec.groups[g]?.files ?? [`<unknown group ${g}>`]) if (!has(`public/${f}`)) problems.push(`launcher ${l.file} needs public/${f} (${g})`);
    }
  }
  if (problems.length) fail(`package verification failed (${problems.length}):\n  ${problems.join('\n  ')}`);
  return {
    ok: true,
    package: root,
    files: listed.size,
    bytes: [...listed.values()].reduce((n, f) => n + f.bytes, 0),
    binarySha256: manifest.binary.sha256,
    data: { area: manifest.data.area, built: manifest.data.built, tiles: manifest.data.tiles, indexSha256: manifest.data.indexSha256 },
    launchers: spec.launchers.map((l) => l.file),
    stringDllNames: manifest.binary.pe.stringDllNames,
    gaps: manifest.gaps,
  };
}

// --------------------------------------------------------------------- CLI

function parse(argv) {
  const [command, ...rest] = argv;
  const opts = { _: [] };
  const flags = { '--binary': 'binary', '--public': 'public', '--data': 'data', '--out': 'out', '--repo': 'repo', '--spec': 'spec', '--source-commit': 'sourceCommit' };
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (a === '--zip') opts.zip = true;
    else if (a === '--strict-source-paths') opts.strictSourcePaths = true;
    else if (flags[a]) {
      if (i + 1 >= rest.length) fail(`${a} needs a value`);
      opts[flags[a]] = rest[++i];
    } else if (a.startsWith('--')) fail(`unknown option ${a}`);
    else opts._.push(a);
  }
  return { command, opts };
}

const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    const { command, opts } = parse(process.argv.slice(2));
    let result;
    if (command === 'build') result = build(opts);
    else if (command === 'verify') result = verify(opts._[0] ?? fail('verify <package dir>'));
    else if (command === 'imports') result = peInfo(readRegular(realInput(opts._[0] ?? fail('imports <exe>'), 'binary')));
    else fail('usage: rust-package-windows.mjs build|verify|imports (see docs/rust-windows-portable.md)');
    console.log(JSON.stringify(result, null, 2));
  } catch (e) {
    console.error(e instanceof PackageError ? `rust-package-windows: ${e.message}` : e);
    process.exit(1);
  }
}

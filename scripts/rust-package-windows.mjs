#!/usr/bin/env node
// Portable Windows preview of the native game: an already-built sop-native.exe, the
// map directory and the public files it reads, launchers, licences and a SHA-256
// manifest, assembled into a fresh folder. It never builds, launches or downloads
// anything. See docs/rust-windows-portable.md.
//
//   node scripts/rust-package-windows.mjs build --binary <exe> --public <dir> --data <map dir> --out <new dir>
//        [--source-commit <sha>] [--zip] [--start=EAST,NORTH]
//        [--shop-textures <shop-textures-v1.bc3>]
//        [--facade-cache <dir of tiles/<i>_<j>.facades.bin>] [--near-traffic-cache <near-traffic-v1.bin>]
//        [--formed-sedan-cache <formed-sedan-v1.bin>] (requires near traffic; auto-discovered sibling)
//        [--formed-coupe-cache <formed-coupe-v1.bin>] (requires near traffic; auto-discovered sibling)
//        [--boat-model-cache <river-boats-v1.bin>] (explicit boat launcher also requires ferry bank)
//        [--dependency-notices <offline-generator-bundle>]
//        [--strict-source-paths] (production hygiene; developer previews report it)
//   node scripts/rust-package-windows.mjs verify <package dir>
//   node scripts/rust-package-windows.mjs archive <package dir> (fresh sibling ZIP on Windows, tar.gz for Unix; excludes writable profile)
//   node scripts/rust-package-windows.mjs extract <tar.gz> --out <fresh dir>
//   node scripts/rust-package-windows.mjs imports <exe>

import {
  closeSync, fstatSync, lstatSync, mkdirSync, openSync, opendirSync, readSync,
  realpathSync, writeFileSync, chmodSync,
} from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {nativeBuildIdentity,nativeBuildVersion} from './rust-native-build-identity.mjs';
import {nativePlatform,WINDOWS_TARGET,unixBinaryInfo,unixImportProblems,launcherFile,posixLauncher} from './rust-native-platforms.mjs';
import { fileURLToPath } from 'node:url';
import {archiveUnix,extractUnix} from './rust-unix-archive.mjs';
import { gunzipSync, inflateSync, crc32 } from 'node:zlib';
import { lockChecksums, checkedFeatureProof, collectionCommand, renderNoticeIndex } from './rust-windows-notices.mjs';
import {NAGA,NAGA_EVIDENCE,NAGA_LICENSES,NAGA_DIAGNOSTIC,nagaProvenance} from './rust-vendored-naga.mjs';
import {importSupplements,SUPPLEMENT_DIAGNOSTIC} from './rust-upstream-notices.mjs';

// /3 records optional map-local launch position; prior previews still verify.
const SCHEMA = 'sop-windows-portable-preview/3';
const UNIX_SCHEMA='sop-unix-portable-preview/1';
const SCHEMAS = new Set(['sop-windows-portable-preview/1','sop-windows-portable-preview/2', SCHEMA,UNIX_SCHEMA]);
const preparedSchema = schema => schema !== 'sop-windows-portable-preview/1' && SCHEMAS.has(schema);
const MANIFEST = 'package-manifest.json';
const RUNTIME_ASSETS = 'runtime-assets.json';
const BINARY = 'sop-native.exe';
// An optional companion to the binary. The same upload bytes serve every map.
const SHOP_TEXTURES = {
  path: 'shop-textures-v1.bc3', bytes: 47_523_024,
  sha256: '41e2983da5578119357a4d2f3012b4e10a93db04fdda1d9c550eb713f16c4875',
};
const PROFILE = 'profile';
const LIMITS = {
  // Surveyed Praha alone contains 64,849 files. The 165 public files,
  // 45 licences and 529 existing notice files already exceed 65,536
  // together. Include directories and the bounded notices allowance.
  files: 98304,
  depth: 8,
  fileBytes: 512 * 1024 * 1024,
  totalBytes: 4 * 1024 * 1024 * 1024,
  manifestBytes: 32 * 1024 * 1024,
};
// Names that must never be shipped. A source tree containing one is refused rather
// than silently filtered, so the package is always the whole declared directory.
const FORBIDDEN = /^(.*\.native-survey-input|\.git|node_modules|\.local-rust|target|evidence|screenshots|\.cache|cache|saves?|profiles?|\.env.*|credentials.*|.*\.(pem|key|pfx|p12)|.*settings\.local\.json)$/i;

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

/** Hash immutable input sequentially without retaining a map/archive-sized copy. */
export function fileIdentity(path, limit = LIMITS.fileBytes) {
  if (!same(realpathSync.native(path),resolve(path))) fail(`refusing linked input: ${path}`);
  const st=lstatSync(path);
  if(!st.isFile()||st.isSymbolicLink()||st.size>limit)fail(`regular input byte budget: ${path}`);
  const fd=openSync(path,'r');
  try {
    const before=fstatSync(fd), hash=createHash('sha256'), row=Buffer.alloc(1<<20);
    if(before.dev!==st.dev||before.ino!==st.ino||before.size!==st.size)fail(`input changed before hash: ${path}`);
    let at=0;
    while(at<before.size){const n=readSync(fd,row,0,Math.min(row.length,before.size-at),at);if(!n)fail(`short input hash: ${path}`);hash.update(row.subarray(0,n));at+=n;}
    const after=fstatSync(fd);
    if(after.size!==before.size||after.mtimeMs!==before.mtimeMs)fail(`input changed during hash: ${path}`);
    return {bytes:before.size,sha256:hash.digest('hex')};
  } finally {closeSync(fd);}
}

/** Local Source Terrarium cells are z12, 256 square. Authenticate all PNG chunks
 * and its compressed stream; Native remains the authoritative pixel decoder. */
export function elevationIdentity(name, bytes) {
  const m=/^12_(\d{1,4})_(\d{1,4})\.png$/.exec(name);
  if(!m||Number(m[1])>=4096||Number(m[2])>=4096||name!==`12_${Number(m[1])}_${Number(m[2])}.png`)fail('country elevation must use canonical Source z12 cell names');
  if(bytes.length>1<<20||!bytes.subarray(0,8).equals(Buffer.from('89504e470d0a1a0a','hex')))fail('country elevation PNG bound/signature');
  let at=8,header=false,end=false;const idat=[];
  while(at<bytes.length){
    if(at+12>bytes.length)fail('country elevation truncated PNG');
    const n=bytes.readUInt32BE(at),next=at+12+n;
    if(next>bytes.length)fail('country elevation PNG chunk range');
    const kind=bytes.toString('ascii',at+4,at+8),raw=bytes.subarray(at+4,at+8+n);
    if(crc32(raw)!==bytes.readUInt32BE(at+8+n))fail('country elevation PNG checksum');
    if(!header){if(kind!=='IHDR'||n!==13||bytes.readUInt32BE(at+8)!==256||bytes.readUInt32BE(at+12)!==256)fail('country elevation Source dimensions');header=true;}
    else if(kind==='IHDR')fail('country elevation duplicate header');
    if(kind==='IDAT')idat.push(bytes.subarray(at+8,at+8+n));
    if(kind==='IEND'){if(n!==0||next!==bytes.length)fail('country elevation PNG end');end=true;}
    at=next;
  }
  if(!end||!idat.length)fail('country elevation PNG incomplete');
  try {inflateSync(Buffer.concat(idat),{maxOutputLength:1<<20});}catch{fail('country elevation PNG compression');}
  return {z:12,x:Number(m[1]),y:Number(m[2]),bytes:bytes.length,sha256:sha256(bytes)};
}

function countryInputs(opts, repo, out, selectedProfile) {
  if(selectedProfile!=='country'){
    if(opts.countrysideArchive||opts.countrysideElevation)fail('country inputs require the explicit country profile');
    return null;
  }
  const archive=realInput(opts.countrysideArchive??fail('country profile requires --countryside-archive'),'country archive');
  const elevation=realInput(opts.countrysideElevation??fail('country profile requires --countryside-elevation'),'country elevation');
  for(const path of [archive,elevation])if(inside(out,path)||inside(path,out))fail('country output overlaps an input');
  const expected={version:1,bytes:296894324,sha256:'5e816b1c3d1f05313b53ba8d426e78bcd540b019c90fce3ded2becb8121af239'};
  const actual=fileIdentity(archive);
  if(expected.version!==1||actual.bytes!==expected.bytes||actual.sha256!==expected.sha256)fail('country archive differs from authenticated Source PMTiles');
  const cells=walk(elevation);
  if(!cells.length)fail('country profile needs explicitly supplied local elevation coverage');
  const coverage=cells.map(f=>elevationIdentity(f.rel,readRegular(f.path,1<<20)));
  return {files:[{rel:'assets/country/source.pmtiles',path:archive},...cells.map(f=>({rel:`assets/country/elevation/${f.rel}`,path:f.path}))],
    identity:{archive:'assets/country/source.pmtiles',elevation:'assets/country/elevation',archiveIdentity:actual,coverage,
      offline:'Only the supplied authenticated archive and listed checksummed local elevation cells; actual Source sampling may need neighbouring cells. Missing local elevation uses the canonical online Terrarium endpoint. No offline-anywhere claim.',
      missingInputs:'Runtime readiness/error remains explicit when required archive/height coverage is unavailable.'}};
}

/** Complete v2 stop range provenance/association and compressed-image integrity.
 * Native additionally rederives each descriptor from Routes and decodes RGBA. */
const COMBINED_STOP_METADATA = '662561d2a1ac1e42aeb9c65ca81161108e9c03c78eb287808d75f506ac0917dc';
// The older, bus-only bank remains readable for previews. A full Praha
// launch needs the tram descriptor tail too, even with no visible stops.
export function requireFullStopMetadata(digest) {
  if (digest !== COMBINED_STOP_METADATA) fail('full Praha requires the combined bus and tram stop bank');
}

export function stopBankIdentity(raw, readRange, catalog, index) {
  if(raw.length>8<<20)fail('stop bank metadata byte limit');
  const identity=sha256(raw), combined=identity===COMBINED_STOP_METADATA;
  if(!combined&&identity!=='7ad11ceaef6cf4ca139bc53e5c10f8575cb7e9375a8ef85356c2dab3cbd7fbcf')fail('stop bank canonical complete Source metadata identity');
  const m=JSON.parse(raw);
  const geometry='11f8ce1735645d99313f35874e02e614b1c9ec514b2607bb0f0ac72973c06c82';
  const generator='0cfbb986265f5cd82e3d47d92e93916c312efc771f1ed9a97c827f125dba1c44';
  const sources=['fc3fd144ad47b23c2eaabedb6e0fc1c1ca8db50be3f3244f50d745734775ef96','97750cd8dc2ea7afd25940066af2089af3b373dc5e7d4f28b7ff4e5a1bf03b6d','d2f2ea72c1340fe50b203ab53fc1406b5b51e1e1431d16052e50f4746cac487c'];
  if(index?.area!=='praha'||m.version!==2||m.map!=='praha_now'||m.three!=='187'||m.images_file!=='stop-images-v2.bin'||m.geometry_sha256!==geometry||m.generator_sha256!==generator)fail('stop bank actual map/Source version');
  if(!Buffer.isBuffer(catalog)||sha256(catalog)!=='7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d'||m.catalog_sha256!==sha256(catalog))fail('stop bank original Praha catalogue');
  if(!Array.isArray(m.sources)||m.sources.length!==3||m.sources.some((s,i)=>s.path!==['src/stopSign.ts','src/wear.ts','src/webgpu/wear.ts'][i]||s.sha256!==sources[i]))fail('stop bank Source provenance');
  if(!Array.isArray(m.signs)||m.signs.length!==(combined?3747:3127)||!Array.isArray(m.images)||m.images.length<4||m.images.length>6220||!Number.isSafeInteger(m.images_bytes)||m.images_bytes<1||m.images_bytes>256<<20)fail('stop bank complete range count');
  let at=0;
  for(const image of m.images){
    const dims={bus_icon:[64,64],bus_distant:[320,1024],label:[256,48],print:[320,1024]}[image.role];
    if(!dims||image.width!==dims[0]||image.height!==dims[1]||image.decoded_bytes!==dims[0]*dims[1]*4||image.offset!==at||!Number.isSafeInteger(image.bytes)||image.bytes<1||image.bytes>256<<10||!hex64(image.sha256)||!hex64(image.compressed_sha256))fail('stop bank bounded image record');
    at+=image.bytes;if(at>m.images_bytes)fail('stop bank image beyond EOF');
    const compressed=readRange(image.offset,image.bytes);
    if(compressed.length!==image.bytes||sha256(compressed)!==image.compressed_sha256)fail('stop bank compressed image checksum');
  }
  if(at!==m.images_bytes)fail('stop bank exact image coverage');
  for(const [key,s]of m.signs.entries())if(s.key!==key||!hex64(s.descriptor_sha256)||m.images[s.print]?.role!=='print'||m.images[s.label]?.role!=='label')fail('stop bank ordered descriptor/image association');
  if(m.images[m.icon]?.role!=='bus_icon'||m.images[m.distant]?.role!=='bus_distant')fail('stop bank shared images');
  if(combined&&(m.tram?.first!==3127||m.tram.catalog_sha256!=='a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd'||
    m.tram.generator_sha256!=='0cfbb986265f5cd82e3d47d92e93916c312efc771f1ed9a97c827f125dba1c44'||
    m.images[m.tram.icon]?.role!=='bus_icon'||m.images[m.tram.distant]?.role!=='bus_distant'))fail('stop bank tram Source identity');
  return {...(combined?{tramSigns:620,tramCatalogSha256:m.tram.catalog_sha256}:{}),metadata:{bytes:raw.length,sha256:identity},imagesBytes:m.images_bytes,signs:m.signs.length,images:m.images.length,catalogSha256:m.catalog_sha256,
    semantics:'Native still rederives Source descriptors and decodes/authenticates admitted RGBA; packaging checks ordered complete records and every compressed range.'};
}

function stopInput(path,index,catalog,out){
  if(!path)return null;
  const dir=realInput(path,'complete stop bank directory');
  if(inside(out,dir)||inside(dir,out))fail('stop bank overlaps output');
  const meta=within(dir,'stop-bank-v2.json'),images=within(dir,'stop-images-v2.bin');
  const imageIdentity=fileIdentity(images,256<<20),fd=openSync(images,'r');
  let identity;
  try {identity=stopBankIdentity(readRegular(meta,8<<20),(offset,n)=>{const b=Buffer.alloc(n);if(readSync(fd,b,0,n,offset)!==n)fail('stop bank short image range');return b;},catalog,index);}
  finally{closeSync(fd);}
  if(identity.imagesBytes!==imageIdentity.bytes||!sameJson(fileIdentity(images,256<<20),imageIdentity))fail('stop bank images changed');
  return {identity:{...identity,imageIdentity,directory:'assets/native/stop-bank-v2'},files:[{rel:'assets/native/stop-bank-v2/stop-bank-v2.json',path:meta},{rel:'assets/native/stop-bank-v2/stop-images-v2.bin',path:images}]};
}

/** Finite walk of a directory tree: no links/junctions, bounded count, depth and bytes. */
export function walk(root, { skip = () => false, forbid = true, entryLimit = LIMITS.files, onDirectory = () => {} } = {}) {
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
      if (st.isDirectory()) { onDirectory(r); visit(path, r, depth + 1); }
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
import {sourcePath} from './source-public.mjs';
function publicInput(root, rel) { return within(root,sourcePath(root,rel)); }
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

// ------------------------------------ optional offline dependency inventory
const NOTICES = 'third-party/rust';
const NOTICE_TARGET = 'x86_64-pc-windows-gnullvm';
const NOTICE_SCHEMA = 'sop-windows-dependency-notices/1';
const NOTICE_COLLECTION = `cargo metadata --format-version 1 --locked --offline --filter-platform ${NOTICE_TARGET}`;
const noticeName = /^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$/;
const noticePrivate = /(?<![a-z0-9])(?:[a-z]:[\\/]|\\\\)|\/(?:home|Users)\/[^\s/]+\/|file:\/\/\/|https?:\/\/[^\s/]*@/i;
function noticeText(bytes) {
  if (!sourcePathAudit(bytes).clean || noticePrivate.test(bytes.toString('utf8'))) fail('private path or credential URL in dependency notices');
}
function noticeKeys(value, keys) {
  if (!value || Array.isArray(value) || typeof value !== 'object' || Object.keys(value).sort().join('|') !== [...keys].sort().join('|')) fail('dependency notices object fields differ from schema');
}
function noticeString(value) {
  if (typeof value !== 'string' || value.length > 2048 || /[\x00-\x1f\x7f]/.test(value) || noticePrivate.test(value)) fail('invalid dependency notices text');
}
/** Derive the inventory from copied bytes, never from supplied package totals. */
export function dependencyNoticesIdentity(files, target=NOTICE_TARGET) {
  nativePlatform(target);
  if (!Array.isArray(files) || files.length > 8195) fail('dependency notices file cap');
  const map = new Map(), folded = new Set(); let total = 0;
  for (const f of files) {
    safeRelative(f.rel);
    if (f.rel.split('/').some(p => FORBIDDEN.test(p))) fail(`forbidden dependency notice path ${f.rel}`);
    const cap = ['notices-manifest.json','INDEX.txt','Cargo.lock'].includes(f.rel) ? 4 << 20 : 1 << 20;
    if (!Buffer.isBuffer(f.bytes) || f.bytes.length > cap || (total += f.bytes.length) > 44 << 20) fail('dependency notices byte cap');
    if (folded.has(f.rel.toLowerCase())) fail('duplicate dependency notice path');
    folded.add(f.rel.toLowerCase()); map.set(f.rel, f.bytes); noticeText(f.bytes);
  }
  const raw = map.get('notices-manifest.json'), index = map.get('INDEX.txt'), lock = map.get('Cargo.lock');
  if (!raw || !index || !lock) fail('dependency notices require manifest, INDEX.txt and captured Cargo.lock');
  const m = JSON.parse(raw.toString('utf8'));
  const host=m.schema==='sop-native-dependency-notices/5';
  const supplemented=m.schema==='sop-windows-dependency-notices/4'||host;
  if(host===(target===WINDOWS_TARGET))fail('dependency notices schema does not match package target');
  const vendoredFormat=m.schema==='sop-windows-dependency-notices/3'||supplemented;
  const featured=m.schema==='sop-windows-dependency-notices/2'||vendoredFormat&&Object.hasOwn(m,'feature_proof');
  noticeKeys(m, ['schema','target','root_package','collection','cargo_lock_sha256','metadata_sha256','third_party_crates','workspace_packages','missing_licenses','totals','release_gaps',...(featured?['feature_proof']:[]),...(supplemented?['missing_installed_texts','upstream_supplements']:[])]);
  const selection=featured?checkedFeatureProof(m.feature_proof):null;
  if ((!featured&&!vendoredFormat&&m.schema !== NOTICE_SCHEMA) || m.target !== target || m.root_package !== 'sop-native'
    || m.collection !== (featured?collectionCommand(selection,target):target===NOTICE_TARGET?NOTICE_COLLECTION:collectionCommand(null,target))) fail('dependency notices target/collection provenance differs');
  if (!hex64(m.metadata_sha256) || m.cargo_lock_sha256 !== sha256(lock)) fail('dependency notices Cargo.lock provenance differs');
  const locked = lockChecksums(lock), seen = new Set(), expected = new Set(['notices-manifest.json','INDEX.txt','Cargo.lock']);
  const emptyHost=host&&Array.isArray(m.upstream_supplements)&&m.upstream_supplements.length===0;
  const upstream=supplemented&&!emptyHost?importSupplements(m.upstream_supplements,map,locked):{byPackage:new Map(),files:[]};
  if (!Array.isArray(m.third_party_crates) || m.third_party_crates.length > 1024 || !Array.isArray(m.workspace_packages) || m.workspace_packages.length > 1024) fail('dependency notices package cap');
  const roles = a => {
    if (!Array.isArray(a) || a.length < 1 || a.length > 2 || new Set(a).size !== a.length || a.some(x => !['runtime','build'].includes(x))) fail('invalid dependency notice roles');
  };
  const identity = c => {
    if (typeof c.name!=='string' || typeof c.version!=='string' || !noticeName.test(c.name) || !noticeName.test(c.version) || seen.has(`${c.name}@${c.version}`)) fail('invalid/duplicate dependency identity');
    seen.add(`${c.name}@${c.version}`); roles(c.roles); if (c.declared_license !== null) noticeString(c.declared_license);
  };
  let count = 0, bytes = 0;
  for (const c of m.third_party_crates) {
    const vendor=c.source==='vendored';
    noticeKeys(c, ['name','version','roles','declared_license','source','archive_url','lock_checksum_sha256','texts','diagnostics',...(vendor?['provenance']:[]),...(Object.hasOwn(c,'upstream_supplement')?['upstream_supplement']:[])]); identity(c);
    if(Object.hasOwn(c,'upstream_supplement')&&(!supplemented||vendor||upstream.byPackage.get(`${c.name}@${c.version}`)!==c.upstream_supplement))fail('Dependency upstream supplement does not own exact crate/version');
    if(vendor){
      if(!vendoredFormat||c.name!==NAGA.name||c.version!==NAGA.version||c.declared_license!==NAGA.license
        ||c.archive_url!==NAGA.archiveUrl||c.lock_checksum_sha256!==null)fail('unauthenticated vendored dependency identity');
      noticeKeys(c.provenance,['vendor_path','upstream_archive_sha256','normalization','verified_source_files','source_tree_sha256_lf','modified_files','evidence']);
      const {evidence,...claims}=c.provenance;
      const prefix='crates/naga-30.0.2/';
      const actual=new Map([...NAGA_EVIDENCE,...NAGA_LICENSES].map(n=>[n,map.get(prefix+n)]));
      if(!sameJson(claims,nagaProvenance(actual,lock)))fail('vendored Naga provenance differs from copied evidence');
      if(!sameJson(c.texts.map(t=>t.path),NAGA_LICENSES.map(n=>prefix+n))
        ||!Array.isArray(evidence)||!sameJson(evidence.map(t=>t.path),NAGA_EVIDENCE.map(n=>prefix+n)))fail('vendored Naga evidence/notice paths differ');
    }else if(c.source!=='crates.io'||c.archive_url!==`https://crates.io/api/v1/crates/${c.name}/${c.version}/download`
      ||c.lock_checksum_sha256!==locked.get(`${c.name}@${c.version}`))fail('dependency crate source/checksum differs from captured lock');
    if (!Array.isArray(c.texts) || c.texts.length > 8192) fail('dependency text count cap');
    for (const text of [...c.texts,...(vendor?c.provenance.evidence:[])]) {
      noticeKeys(text, ['path','bytes','sha256']); safeRelative(text.path);
      if (!text.path.startsWith(`crates/${c.name}-${c.version}/`) || expected.has(text.path)) fail('dependency notice outside its crate/duplicate');
      expected.add(text.path); const actual = map.get(text.path);
      if (!actual || !hex64(text.sha256) || text.bytes !== actual.length || text.sha256 !== sha256(actual)) fail(`dependency notice size/hash mismatch ${text.path}`);
      count++; bytes += actual.length;
    }
    const diagnostics = [...(!c.texts.length ? ['No selected licence/notice text found in installed crate'] : []), ...(!c.declared_license ? ['No declared licence expression'] : []),...(vendor?[NAGA_DIAGNOSTIC]:[]),...(!c.texts.length&&c.upstream_supplement?[SUPPLEMENT_DIAGNOSTIC]:[])];
    if (!sameJson(diagnostics,c.diagnostics)) fail('dependency notice diagnostics differ');
  }
  for(const f of upstream.files){if(expected.has(f.path))fail('Duplicate upstream notice path');expected.add(f.path);count++;bytes+=f.bytes;}
  if(supplemented&&m.upstream_supplements.some(s=>!m.third_party_crates.some(c=>c.upstream_supplement===s.id)))fail('Unreferenced upstream supplement');
  for (const c of m.workspace_packages) { noticeKeys(c,['name','version','roles','declared_license']); identity(c); }
  if (!m.workspace_packages.some(c=>c.name==='sop-native')) fail('dependency inventory lacks native workspace root');
  const registry=m.third_party_crates.filter(c=>c.source==='crates.io').length,vendored=m.third_party_crates.length-registry;
  if(m.schema==='sop-windows-dependency-notices/3'&&vendored!==1||supplemented&&vendored>1)fail('vendored notice format permits only authenticated Naga');
  noticeKeys(m.totals,['registry_crates','workspace_packages','scanned_entries','copied_files','copied_bytes',...(vendoredFormat?['vendored_crates']:[])]);
  if (count>8192 || bytes>32<<20 || m.totals.registry_crates!==registry || vendoredFormat&&m.totals.vendored_crates!==vendored || m.totals.workspace_packages!==m.workspace_packages.length
    || m.totals.copied_files!==count || m.totals.copied_bytes!==bytes || !Number.isSafeInteger(m.totals.scanned_entries) || m.totals.scanned_entries<0 || m.totals.scanned_entries>262144) fail('dependency notices totals differ/cap');
  const installedMissing=m.third_party_crates.filter(c=>!c.texts.length).map(c=>`${c.name}@${c.version}`);
  if(supplemented&&!sameJson(installedMissing,m.missing_installed_texts))fail('Dependency installed-text gap list differs');
  const missing = m.third_party_crates.filter(c=>!c.texts.length&&!c.upstream_supplement).map(c=>`${c.name}@${c.version}`);
  if (!sameJson(missing,m.missing_licenses)) fail('dependency missing-license list differs');
  if (!Array.isArray(m.release_gaps) || m.release_gaps.length<1 || m.release_gaps.length>16) fail('dependency release-gap cap');
  for (const gap of m.release_gaps) noticeString(gap);
  const rendered=renderNoticeIndex(m)+"\n";
  if (index.toString('utf8')!==rendered) fail('dependency INDEX.txt differs from inventory');
  if (map.size!==expected.size || [...map.keys()].some(path=>!expected.has(path))) fail('extra/missing dependency notice entry');
  if(featured&&!m.workspace_packages.some(c=>c.name==='sop-native'&&c.version===m.feature_proof.package.version)) fail('feature proof workspace root differs');
  return {directory:NOTICES,schema:m.schema,target,rootPackage:'sop-native',
    ...(featured?{featureProof:m.feature_proof}:{}),
    manifestSha256:sha256(raw),indexSha256:sha256(index),cargoLockSha256:sha256(lock),metadataSha256:m.metadata_sha256,
    files:map.size,registryCrates:registry,...(vendoredFormat?{vendoredCrates:vendored,vendoredSources:m.third_party_crates.filter(c=>c.source==='vendored').map(c=>({name:c.name,version:c.version,provenance:c.provenance}))}:{}),workspacePackages:m.workspace_packages.length,
    ...(supplemented?{upstreamSupplements:m.upstream_supplements,missingInstalledTexts:installedMissing}:{}),
    copiedFiles:count,copiedBytes:bytes,missingLicenses:missing,releaseGaps:m.release_gaps};
}
function dependencyGaps(n) {
  return ['Included Rust crate notice inventory is not a compliance, archive-authentication or linked-binary proof.',
    ...n.missingLicenses.map(id=>`Missing installed Rust crate licence text: ${id}.`),
    ...n.releaseGaps.map(g=>`Dependency inventory: ${g}`)];
}
function readDependencyNotices(input, repo, target=NOTICE_TARGET) {
  const absolute=resolve(input), directory=realInput(input,'dependency notices');
  if (!same(absolute,directory) || lstatSync(absolute).isSymbolicLink() || !lstatSync(directory).isDirectory()) fail('dependency notices must be a real, unlinked directory');
  const dirs=[], rows=walk(directory,{onDirectory:r=>dirs.push(r)});
  if (rows.length>8194 || rows.reduce((sum,f)=>sum+f.bytes,0)>(40<<20)) fail('dependency notices file/byte cap');
  const files=rows.map(f=>({rel:f.rel,bytes:readRegular(f.path,['notices-manifest.json','INDEX.txt'].includes(f.rel)?4<<20:1<<20)}));
  noticeDirectories(dirs,files);
  if (files.some(f=>f.rel==='Cargo.lock')) fail('input dependency notices must not supply an extra Cargo.lock');
  const manifest=files.find(f=>f.rel==='notices-manifest.json')??fail('missing dependency notices manifest');
  const claimed=JSON.parse(manifest.bytes.toString('utf8')).cargo_lock_sha256;
  const current=readRegular(within(repo,'rust/Cargo.lock'),4<<20), lf=current.toString('utf8').replaceAll('\r\n','\n');
  // Root and worktrees can use different Git line endings. Only an exact byte
  // candidate whose hash matches the original bundle may supply provenance.
  const lock=[current,Buffer.from(lf),Buffer.from(lf.replaceAll('\n','\r\n'))].find(b=>sha256(b)===claimed)
    ??fail('dependency notices do not match this checkout Cargo.lock');
  files.push({rel:'Cargo.lock',bytes:lock});
  return {directory,files,identity:dependencyNoticesIdentity(files,target)};
}
function noticeDirectories(dirs,files) {
  const expected=new Set();
  for (const f of files) { const parts=f.rel.split('/'); for(let n=1;n<parts.length;n++) expected.add(parts.slice(0,n).join('/')); }
  if (dirs.some(r=>!expected.has(r))) fail('extra empty dependency notice directory');
}
// Optional prepared inputs: the native option each kind feeds, and the launcher
// arguments that option needs before the game reads it (clap requires/main.rs).
const PREPARATION_KINDS = {
  'facade-tiles': { flag: '--facade-cache', needs: ['--stream', '--source-atmosphere'] },
  'near-traffic': { flag: '--near-traffic-cache', needs: ['--traffic'] },
  'tram-service': {flag:'--tram-model-cache',needs:['--trams','--police']},
  'bus-service': {flag:'--bus-model-cache',needs:['--buses','--police','--source-atmosphere']},
  'funicular-service': {flag:'--funicular-model-cache',needs:['--funiculars','--police','--source-atmosphere']},
  'ferry-service': {flag:'--ferry-model-cache',needs:['--ferries','--police','--source-atmosphere']},
  'boat-service': {flag:'--boat-model-cache',needs:['--boats','--ferries','--police','--source-atmosphere']},
  'formed-sedan': { flag: null, needs: ['--traffic'] },
  'formed-coupe': { flag: null, needs: ['--traffic'] },
};
// Full-city and country share one product entry point across Windows and
// the two Unix hosts. Preview dependencies alone cannot tell whether a
// feature was silently omitted, or a supplied bank is unused by play.
const FULL_PLAY_FLAGS = [
  '--stream', '--source-atmosphere', '--traffic', '--crowd', '--cycles',
  '--police', '--rapier-r1', '--rapier-r2', '--trams', '--buses',
  '--funiculars', '--ferries', '--boats', '--ambulances', '--fire-brigade',
  '--refuse', '--player-helicopters', '--stop-waiting',
];
function requireFullPlayer(spec) {
  const play = spec.launchers.find(l => l.file === 'play.cmd');
  if (!play) fail('full profile lacks the play launcher');
  for (const flag of FULL_PLAY_FLAGS) {
    if (!play.args.includes(flag)) fail('full play launcher missing ' + flag);
  }
  if (play.args.includes('--mute')) fail('full play launcher must enable audio');
  for (const name of spec.requiredPreparations) {
    if (!play.prepared?.includes(name)) fail('full play launcher missing preparation ' + name);
  }
  const available = new Set([...spec.publicLicenceFiles, ...play.groups.flatMap(g => spec.groups[g].files)]);
  for (const path of Object.keys(spec.assetIdentity)) {
    if (!available.has(path)) fail('full play launcher missing public/' + path);
  }
}

export function validateSpec(spec) {
  if (spec?.schema !== 'sop-native-runtime-assets/1') fail('unknown runtime asset manifest schema');
  const paths=(values) => {
    if (!Array.isArray(values)||values.length>1024) fail('runtime asset list budget');
    for (const value of values) safeRelative(value);
  };
  if (!spec.groups || Object.keys(spec.groups).length<1 || Object.keys(spec.groups).length>32) fail('runtime asset groups budget');
  for (const group of Object.values(spec.groups)) paths(group.files);
  const preparations=spec.preparations??{};
  if (typeof preparations!=='object'||Array.isArray(preparations)||Object.keys(preparations).length>9) fail('preparation list budget');
  const kinds=new Set(),targets=new Set();
  for (const [name,p] of Object.entries(preparations)) {
    if (!/^[A-Za-z][A-Za-z0-9]{0,31}$/.test(name)) fail(`invalid preparation name ${name}`);
    if (!Object.hasOwn(PREPARATION_KINDS,p?.kind)||kinds.has(p.kind)) fail(`unknown or duplicate preparation kind for ${name}`);
    kinds.add(p.kind);
    if (typeof p.target!=='string'||!/^assets\/native\/[a-z0-9][a-z0-9.-]{0,63}$/.test(p.target)||targets.has(p.target)) fail(`preparation ${name} target must be a distinct assets/native/<name>`);
    safeRelative(p.target);targets.add(p.target);
    if (!Array.isArray(p.groups)||p.groups.length>8||p.groups.some(g=>!Object.hasOwn(spec.groups,g))) fail(`preparation ${name} has unknown asset groups`);
  }
  paths(spec.dataRequired?.files);paths(spec.publicLicenceFiles);
  if (!Array.isArray(spec.licenceFiles)||spec.licenceFiles.length>128) fail('licence list budget');
  for (const licence of spec.licenceFiles) { safeRelative(licence.from);safeRelative(licence.to); }
  if (!Array.isArray(spec.launchers)||spec.launchers.length<1||spec.launchers.length>8) fail('launcher list budget');
  const names=new Set();
  const formed = Object.entries(preparations).find(([,p])=>p.kind==='formed-sedan');
  const coupe = Object.entries(preparations).find(([,p])=>p.kind==='formed-coupe');
  const near = Object.entries(preparations).find(([,p])=>p.kind==='near-traffic');
  if (formed && (!near || formed[1].target !== 'assets/native/formed-sedan-v1.bin' || near[1].target !== 'assets/native/near-traffic-v1.bin')) fail('formed Sedan requires the exact near-traffic sibling targets');
  if (formed && ['cars.glb','sedan-street.glb','sedan-upholstery.webp'].some(file=>!formed[1].groups.some(g=>spec.groups[g].files.includes(file)))) fail('formed Sedan preparation lacks complete public asset closure');
  if (coupe && (!near || coupe[1].target!=='assets/native/formed-coupe-v1.bin' || near[1].target!=='assets/native/near-traffic-v1.bin')) fail('formed Coupe requires the exact near-traffic sibling targets');
  if (coupe && ['cars.glb','coupe-street.glb'].some(file=>!coupe[1].groups.some(g=>spec.groups[g].files.includes(file)))) fail('formed Coupe preparation lacks complete public asset closure');
  for (const launcher of spec.launchers) {
    safeRelative(launcher.file);
    if (!/^[a-z0-9-]+\.cmd$/.test(launcher.file)||names.has(launcher.file.toLowerCase())) fail('invalid or duplicate launcher');
    names.add(launcher.file.toLowerCase());
    if (typeof launcher.title!=='string'||!/^[A-Za-z0-9 ,().+-]{1,120}$/.test(launcher.title)) fail('invalid launcher title');
    if (!Array.isArray(launcher.args)||launcher.args.length>24||new Set(launcher.args).size!==launcher.args.length||launcher.args.some(a=>!/^--[a-z][a-z0-9-]*$/.test(a))) fail('invalid launcher arguments');
    if (!Array.isArray(launcher.groups)||launcher.groups.length<1||launcher.groups.length>32||launcher.groups.some(g=>!Object.hasOwn(spec.groups,g))) fail('unknown launcher asset group');
    const required={ '--stream':['world','audio','ambience','tram'], '--source-atmosphere':['sky'], '--traffic':['world'], '--crowd':['crowd'], '--cycles':['crowd'], '--police':['police'], '--trams':['tramService'], '--buses':['busService'], '--funiculars':[], '--ferries':[], '--boats':['boats'], '--rapier-r1':[], '--rapier-r2':[], '--mute':[], '--ambulances':['medical'], '--fire-brigade':['fire'], '--refuse':['refuse'], '--player-helicopters':['air'], '--stop-waiting':['crowd'] };
    if (!launcher.args.includes('--stream')) fail('only streamed preview launchers are admitted');
    for (const flag of launcher.args) {
      if (!Object.hasOwn(required,flag)) fail(`unsupported preview launcher flag ${flag}`);
      if (required[flag].some(g=>!launcher.groups.includes(g))) fail(`launcher ${flag} lacks required asset group`);
    }
    if (launcher.args.includes('--crowd')&&!launcher.args.includes('--traffic')) fail('crowd requires traffic');
    if (launcher.args.includes('--rapier-r1')&&!launcher.args.includes('--source-atmosphere')) fail('Rapier R1 requires source atmosphere');
    if (launcher.args.includes('--rapier-r2')&&!launcher.args.includes('--rapier-r1')) fail('Rapier R2 requires R1');
    if (launcher.args.includes('--cycles')&&(!launcher.args.includes('--crowd')||!launcher.args.includes('--source-atmosphere'))) fail('cycles require crowd and source atmosphere');
    for (const [flag,kind] of [['--funiculars','funicular-service'],['--ferries','ferry-service'],['--boats','boat-service']]) {
      if (launcher.args.includes(flag) && (!launcher.args.includes('--police') || !launcher.args.includes('--source-atmosphere') || !launcher.prepared?.some(n=>preparations[n]?.kind===kind))) fail(`${flag} requires police, source atmosphere and its complete prepared bank`);
    }
    if(launcher.args.includes('--boats')&&(!launcher.args.includes('--ferries')||!launcher.groups.some(g=>spec.groups[g].files.includes('cruiser-occupants.glb'))))fail('boats require ferries and complete crew asset closure');
    if(launcher.args.includes('--buses')&&(!launcher.args.includes('--police')||!launcher.args.includes('--source-atmosphere')||!launcher.prepared?.some(n=>preparations[n]?.kind==='bus-service')))fail('buses require police, source atmosphere and complete bus service preparation');
    if(launcher.args.includes('--trams')&&(!launcher.args.includes('--police')||!launcher.prepared?.some(n=>preparations[n]?.kind==='tram-service')))fail('trams require police inspector and complete tram service preparation');
    if (launcher.args.includes('--police')&&(!launcher.args.includes('--cycles')||!launcher.prepared?.some(n=>preparations[n]?.kind==='near-traffic'))) fail('police requires cycles and prepared near traffic');
    for (const flag of ['--ambulances','--fire-brigade','--refuse']) if(launcher.args.includes(flag)&&(!launcher.args.includes('--police')||!launcher.args.includes('--rapier-r2'))) fail(`${flag} requires police and R2`);
    if(launcher.args.includes('--player-helicopters')&&(!launcher.args.includes('--rapier-r2')||!launcher.args.includes('--cycles')||!launcher.prepared?.some(n=>preparations[n]?.kind==='near-traffic')))fail('player helicopters require R2, cycles and near traffic');
    if(launcher.args.includes('--stop-waiting')&&(!launcher.args.includes('--crowd')||!launcher.args.includes('--police')))fail('stop waiting requires crowd and police');
    if (launcher.args.includes('--police')) {
      const files = new Set(launcher.groups.flatMap(name => spec.groups[name].files));
      const requiredPolice = ['cars.glb', 'rocketbox/clips.bin', 'rocketbox/actions.bin',
        'rocketbox/male-adult-10.glb', 'rocketbox/police-male-adult-10.ktx2',
        'rocketbox/female-adult-05.glb', 'rocketbox/police-female-adult-05.ktx2'];
      if (requiredPolice.some(file => !files.has(file))) fail('police launcher lacks complete two-role asset closure');
    }
    if (launcher.prepared!=null) {
      if (!Array.isArray(launcher.prepared)||launcher.prepared.length>9||new Set(launcher.prepared).size!==launcher.prepared.length) fail('invalid launcher preparation list');
      for (const name of launcher.prepared) {
        const p=Object.hasOwn(preparations,name) ? preparations[name] : fail(`launcher uses unknown preparation ${name}`);
        const missing=PREPARATION_KINDS[p.kind].needs.filter(f=>!launcher.args.includes(f));
        if (missing.length) fail(`launcher ${launcher.file} preparation ${name} needs ${missing.join(' ')}`);
      }
      if (formed && launcher.prepared.includes(formed[0]) && !launcher.prepared.includes(near[0])) fail('formed Sedan launcher must also use near traffic');
      if (coupe && launcher.prepared.includes(coupe[0]) && !launcher.prepared.includes(near[0])) fail('formed Coupe launcher must also use near traffic');
    }
  }
  if(spec.profile!=null){
    if(spec.profile!=='full-city'||!Array.isArray(spec.requiredPreparations)||new Set(spec.requiredPreparations).size!==8||spec.requiredPreparations.length!==8||spec.requiredPreparations.some(n=>!Object.hasOwn(preparations,n)||preparations[n].kind==='facade-tiles'))fail('full profile complete preparation catalogue');
    if(!spec.assetIdentity||typeof spec.assetIdentity!=='object'||Array.isArray(spec.assetIdentity)||Object.keys(spec.assetIdentity).length>1024)fail('full profile public identity catalogue');
    for(const [rel,identity]of Object.entries(spec.assetIdentity)){
      safeRelative(rel);
      if(!Number.isSafeInteger(identity.bytes)||identity.bytes<1||identity.bytes>LIMITS.fileBytes||!hex64(identity.sha256))fail(`invalid full public identity ${rel}`);
    }
    requireFullPlayer(spec);
    const files=new Set([...spec.publicLicenceFiles,...spec.launchers.flatMap(l=>l.groups.flatMap(g=>spec.groups[g].files))]);
    if(files.size!==Object.keys(spec.assetIdentity).length||[...files].some(f=>!Object.hasOwn(spec.assetIdentity,f)))fail('full profile exact public identity closure');
  }
  return spec;
}

/** Launcher row recorded in the manifest; `prepared` lists only what was packaged. */
function describeLauncher(launcher, included) {
  return { file: launcher.file, title: launcher.title, args: launcher.args, groups: launcher.groups,
    ...(launcher.prepared ? { prepared: launcher.prepared.filter((n) => included.has(n)) } : {}) };
}
export function launcherPrepared(spec, launcher, included) {
  return (launcher.prepared ?? []).filter((n) => included.has(n))
    .filter((n) => PREPARATION_KINDS[spec.preparations[n].kind].flag !== null)
    .map((n) => ({ flag: PREPARATION_KINDS[spec.preparations[n].kind].flag, target: spec.preparations[n].target }));
}

// ---------------------------------------------------- prepared runtime inputs

const hex64 = (value) => typeof value === 'string' && /^[0-9a-f]{64}$/i.test(value);
const sameJson = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const NEAR_CLASSES = ['hatch', 'sedan', 'suv', 'van', 'coupe', 'estate', 'taxi', 'pickup', 'mini', 'mpv', 'smallvan', 'classic'];
const NEAR_SOURCES = ['src/car.ts', 'src/streetWheels.ts', 'src/passengerCabin.ts', 'src/registrationPlates.ts', 'src/sedanFinish.ts'];
const FORMED_HASH = 'd47a9eb0c62fe3631fb9e66471263a8ea5260c0c0871bc31ef7407bdd4b44c24';
const FORMED_ASSETS = {
  cars: '5d39b730f7bb7c61008d1d69f02ad2c9d9c32a43e915c1891e43a8827a8f9461',
  sedan: 'f648c3af2ccacb815a35190413f284ce245de176c7b60a3dd5ea9b37f86d5aff',
  upholstery: 'fc66e4b7b4d69fd614fc06fce9faf4d610aecf23a38580a84455803ea0528125',
};
/** Narrow audited complete SOPFORM1 profile; source/runtime decoder still owns
 * meshopt, instruments and GPU readiness. Never accepts the Phong near-car bank. */
export function formedSedanIdentity(cache, cars, sedan, upholstery) {
  if (cache.length < 64 || cache.length > 16 << 20 || cache.toString('latin1',0,8)!=='SOPFORM1') fail('formed Sedan cache header/byte budget');
  const u32=(o)=>cache.readUInt32LE(o);
  const metadata=u32(12), vertices=u32(16), indices=u32(20), stride=u32(24), payload=u32(28);
  if (u32(8)!==1 || metadata>256*1024 || vertices!==58883 || indices!==243354 || stride!==52) fail('formed Sedan complete source counts/layout');
  if (payload!==vertices*stride+indices*4 || 64+metadata+payload!==cache.length) fail('formed Sedan complete cache length');
  if (sha256(cache.subarray(64))!==cache.toString('hex',32,64)) fail('formed Sedan whole cache checksum');
  if (sha256(cache)!==FORMED_HASH) fail('formed Sedan is not the audited complete runtime cache');
  const p=metadataJson(cache,64,metadata,'formed Sedan');
  if (p.format!=='sop-formed-sedan-v1' || p.source_stage!=='bodyGeometry-sedan-coachwork-complete' || p.three_revision!=='187') fail('formed Sedan source stage/version');
  for (const [name,bytes,cap] of [['cars',cars,4<<20],['sedan',sedan,4<<20],['upholstery',upholstery,512<<10]]) {
    if (!Buffer.isBuffer(bytes) || bytes.length>cap || sha256(bytes)!==FORMED_ASSETS[name]) fail(`formed Sedan requires the canonical public ${name} asset`);
  }
  if (p.cars_sha256!==FORMED_ASSETS.cars || p.sedan_sha256!==FORMED_ASSETS.sedan || p.upholstery_sha256!==FORMED_ASSETS.upholstery) fail('formed Sedan asset provenance');
  const sources=[...NEAR_SOURCES,'src/webgpu/vehicles.ts'];
  if (!p.source_hashes || !sameJson(Object.keys(p.source_hashes).sort(),sources.sort()) || !Object.values(p.source_hashes).every(hex64) || !hex64(p.generator_sha256)) fail('formed Sedan source provenance');
  const payloadHash=sha256(cache.subarray(64+metadata));
  if (payloadHash!=='0c4f3077bbe031cd92617ff489d60d8b2191150c99ed89d1a0a39d50c8d79852' || p.payload_sha256!==payloadHash || p.decoded_views_sha256!=='b3d00566cf1b38d647f22aa80da091f69d0e605ec776a4f421e5e8a7a8824383') fail('formed Sedan canonical geometry identity');
  return {sha256:FORMED_HASH,bytes:cache.length,vertices,indices,stride,sourceStage:p.source_stage,threeRevision:p.three_revision,
    carsSha256:p.cars_sha256,sedanSha256:p.sedan_sha256,upholsterySha256:p.upholstery_sha256,payloadSha256:payloadHash,
    decodedViewsSha256:p.decoded_views_sha256,sourceHashes:p.source_hashes,generatorSha256:p.generator_sha256,
    instruments:'binary-embedded; runtime attachment/readiness remains a separate qualification'};
}
const COUPE_HASH='c34ed6b575d59dcb4bfe5700289c86ebeead66acb4edb66b53cb69a8126b8b64';
const COUPE_ASSET='1d6682109b1b9ed524bf7c98a52d6fa29a0fcdd18342a86e6e1f7a9e2553bc4e';
const COUPE_GAP='Optional formed Coupe is authenticated on CPU only; its sibling loader/source material family must be present in and device-qualified for the supplied executable.';
/** Separate complete SOPCOUP1 source shell/trim profile. Authentication is CPU
 * asset closure, not Meshopt/material/GPU or supplied-executable qualification. */
export function formedCoupeIdentity(cache,cars,coupe){
  if (!Buffer.isBuffer(cache)||cache.length<64||cache.length>16<<20||cache.toString('latin1',0,8)!=='SOPCOUP1') fail('formed Coupe cache header/byte budget');
  const u32=o=>cache.readUInt32LE(o),metadata=u32(12),vertices=u32(16),indices=u32(20),stride=u32(24),payload=u32(28);
  if(u32(8)!==1||metadata>256*1024||vertices!==33693||indices!==147540||stride!==52) fail('formed Coupe complete source counts/layout');
  if(payload!==2342196||payload!==vertices*stride+indices*4||64+metadata+payload!==cache.length) fail('formed Coupe complete cache length');
  if(sha256(cache.subarray(64))!==cache.toString('hex',32,64)) fail('formed Coupe whole cache checksum');
  const p=metadataJson(cache,64,metadata,'formed Coupe');
  if(p.format!=='sop-formed-coupe-v1'||p.source_stage!=='bodyGeometry-coupe-shell-trim-complete'||p.three_revision!=='187') fail('formed Coupe source stage/version');
  for(const[name,bytes,expected]of[['cars',cars,FORMED_ASSETS.cars],['coupe',coupe,COUPE_ASSET]]){
    if(!Buffer.isBuffer(bytes)||bytes.length>4<<20||sha256(bytes)!==expected) fail(`formed Coupe requires the canonical public ${name} asset`);
  }
  if(p.cars_sha256!==FORMED_ASSETS.cars||p.coupe_sha256!==COUPE_ASSET) fail('formed Coupe asset provenance');
  const groups=[{"start":0,"count":138516,"material":0},{"start":138516,"count":9024,"material":1}];
  if(!sameJson(p.groups,groups)||!sameJson(p.finish_counts,[13278,9375,910,0,8125,890,0,540,575])||!sameJson(p.hinge_counts,[17279,1654,1654,0,0,8,8,8,8,8,8,8,0,3194])||!sameJson(p.wheel_marker_counts,[9744,112])) fail('formed Coupe complete groups/attribute inventory');
  const sources=[...NEAR_SOURCES,'src/webgpu/vehicles.ts','src/wear.ts','src/webgpu/wear.ts'];
  if(!p.source_hashes||!sameJson(Object.keys(p.source_hashes).sort(),sources.sort())||!Object.values(p.source_hashes).every(hex64)||!hex64(p.generator_sha256)) fail('formed Coupe source provenance');
  const payloadHash=sha256(cache.subarray(64+metadata));
  if(payloadHash!=='ee825c27f47ab190b2cbedec3b4bab175b0cc9b6816a5064b973418c20e94595'||p.payload_sha256!==payloadHash||p.decoded_views_sha256!=='8b41e0934fd2ea2c579513952f921a7b9ab978797efb6b306b74b32ea70bbdb2') fail('formed Coupe canonical geometry identity');
  if(sha256(cache)!==COUPE_HASH) fail('formed Coupe is not the audited complete runtime cache');
  return{sha256:COUPE_HASH,bytes:cache.length,vertices,indices,stride,sourceStage:p.source_stage,threeRevision:p.three_revision,carsSha256:p.cars_sha256,coupeSha256:p.coupe_sha256,payloadSha256:payloadHash,
    decodedViewsSha256:p.decoded_views_sha256,groups:p.groups,finishCounts:p.finish_counts,hingeCounts:p.hinge_counts,wheelMarkerCounts:p.wheel_marker_counts,sourceHashes:p.source_hashes,generatorSha256:p.generator_sha256,
    runtime:'complete source Coupe shell/trim and original three surface groups; qualified executable/decoder/material/GPU admission remains separate'};
}
function metadataJson(bytes, start, length, what) {
  const text = bytes.toString('utf8', start, start + length);
  if (/\b[A-Za-z]:[\\/]/.test(text) || !sourcePathAudit(Buffer.from(text)).clean) fail(`${what} metadata contains a host path`);
  try { return JSON.parse(text); } catch { fail(`${what} metadata is not JSON`); }
}

/** The header, checksum, catalogue and source identity checks of
 * sop-world models::near_traffic::decode; the game still decodes the geometry. */
export function nearTrafficIdentity(cache, carsGlb) {
  if (cache.length < 64 || cache.length > 16 << 20 || cache.toString('latin1', 0, 8) !== 'SOPNEAR1') fail('near traffic cache header/byte budget');
  const u32 = (o) => cache.readUInt32LE(o);
  if (u32(8) !== 1 || u32(20) !== NEAR_CLASSES.length || cache.subarray(24, 32).some((b) => b !== 0)) fail('unsupported near traffic cache version');
  const json = u32(12), payload = u32(16);
  if (json > 256 * 1024 || 64 + json + payload !== cache.length) fail('near traffic metadata/payload size mismatch');
  if (sha256(cache.subarray(64)) !== cache.toString('hex', 32, 64)) fail('near traffic whole cache checksum mismatch');
  const p = metadataJson(cache, 64, json, 'near traffic');
  const keys = ['bodies', 'cars_sha256', 'format', 'generator_sha256', 'payload_sha256', 'source_hashes', 'source_stage', 'three_revision'];
  if (!p || typeof p !== 'object' || !sameJson(Object.keys(p).sort(), keys)) fail('near traffic metadata fields');
  if (p.format !== 'sop-near-traffic-v1' || p.source_stage !== 'source-street-wheels-pre-formed' || p.three_revision !== '187'
    || !Array.isArray(p.bodies) || p.bodies.length !== NEAR_CLASSES.length) fail('unsupported near traffic source stage/catalogue');
  if (!hex64(p.cars_sha256) || p.cars_sha256.toLowerCase() !== sha256(carsGlb)) fail('near traffic cache was prepared from a different public cars.glb');
  const data = cache.subarray(64 + json);
  if (!hex64(p.payload_sha256) || p.payload_sha256.toLowerCase() !== sha256(data)) fail('near traffic geometry checksum mismatch');
  if (!hex64(p.generator_sha256)) fail('near traffic invalid generator hash');
  const sources = p.source_hashes;
  if (!sources || typeof sources !== 'object' || Object.keys(sources).length !== NEAR_SOURCES.length || NEAR_SOURCES.some((n) => !hex64(sources[n]))) fail('near traffic source provenance incomplete');
  let cursor = 0;
  p.bodies.forEach((b, i) => {
    const count = (n, max) => Number.isSafeInteger(n) && n > 0 && n <= max;
    if (b?.class !== NEAR_CLASSES[i] || !count(b.vertex_count, 131072) || !count(b.index_count, 524288) || b.index_count % 3) fail('near traffic class/geometry count budget');
    if (b.vertex_offset !== cursor) fail('near traffic vertex span order');
    cursor += b.vertex_count * 52;
    if (b.index_offset !== cursor) fail('near traffic index span order');
    cursor += b.index_count * 4;
    if (cursor > data.length) fail('near traffic geometry range');
  });
  return { format: p.format, sha256: sha256(cache), bytes: cache.length, classes: p.bodies.map((b) => b.class),
    carsSha256: p.cars_sha256.toLowerCase(), payloadSha256: p.payload_sha256.toLowerCase(), generatorSha256: p.generator_sha256.toLowerCase() };
}

/** One `tiles/<i>_<j>.facades.bin` checked like sop-world facade_route::prepare
 * plus tile_job's source-input hashes, against the map that is packaged with it.
 * `readData(rel)` returns that map's file bytes or null. */
export function facadeTileIdentity(rel, bytes, index, readData) {
  const m = /^tiles\/(\d{1,10})_(\d{1,10})\.facades\.bin$/.exec(rel);
  if (!m) fail(`unexpected facade cache entry ${rel}; only tiles/<i>_<j>.facades.bin is admitted`);
  const i = Number(m[1]), j = Number(m[2]), id = `${i}_${j}`;
  if (!index.tiles.some((t) => t[0] === i && t[1] === j)) fail(`facade tile ${id} is not in the map index`);
  const u32 = (o) => { if (o + 4 > bytes.length) fail(`short facade cache ${id}`); return bytes.readUInt32LE(o); };
  if (bytes.length < 64 || bytes.length > 64 << 20 || bytes.toString('latin1', 0, 8) !== 'SOPFACA1') fail(`facade ${id} magic/byte budget`);
  if (u32(8) !== 1 || u32(24) !== bytes.length - 64 || u32(28) !== 0) fail(`facade ${id} version/length/reserved`);
  if (sha256(bytes.subarray(64)) !== bytes.toString('hex', 32, 64)) fail(`facade ${id} payload SHA-256 mismatch`);
  const metaLen = u32(12);
  if (metaLen > 65536 || metaLen > bytes.length - 64) fail(`facade ${id} metadata budget`);
  const p = metadataJson(bytes, 64, metaLen, `facade ${id}`);
  const tileBytes = readData(`tiles/${id}.json`) ?? fail(`facade ${id} has no packaged tile metadata`);
  const tile = JSON.parse(tileBytes.toString('utf8'));
  if (p?.version !== 1 || p.area !== index.area || p.built !== index.built || !sameJson(p.size, index.size) || !sameJson(p.origin, index.origin)
    || !sameJson(p.bbox ?? null, index.bbox_wgs84 ?? null) || p.reference !== (index.iprRef ?? 180)
    || !sameJson(p.tile, [i, j]) || !sameJson(p.box, tile.box)) fail(`facade ${id} map/tile identity differs from the packaged map`);
  const triangles = u32(20);
  if (p.ipr_triangles !== triangles || triangles > 1_000_000 || tile.ipr?.triangles !== triangles) fail(`facade ${id} IPR parent identity`);
  const suffix = index.gzip ? '.gz' : '';
  const own = ['index.json', `tiles/${id}.json`, `tiles/${id}.height.bin${suffix}`, `tiles/${id}.ipr.bin${suffix}`];
  const inputs = p.input_hashes, sources = p.source_hashes;
  if (!inputs || typeof inputs !== 'object' || !sources || typeof sources !== 'object' || Object.keys(sources).length < 1
    || Object.keys(inputs).length > 64 || Object.values(sources).some((h) => !hex64(h))) fail(`facade ${id} provenance`);
  for (const path of own) if (!Object.hasOwn(inputs, path)) fail(`facade ${id} provenance lacks ${path}`);
  // Every recorded source-map input, including neighbours, must be the packaged byte.
  for (const [path, hash] of Object.entries(inputs)) {
    safeRelative(path);
    const actual = readData(path);
    if (!hex64(hash) || actual == null || sha256(actual) !== hash.toLowerCase()) fail(`facade ${id} was prepared from a different ${path}`);
  }
  const iprEncoded = readData(`tiles/${id}.ipr.bin${suffix}`);
  const ipr = iprEncoded[0] === 0x1f && iprEncoded[1] === 0x8b ? gunzipSync(iprEncoded, { maxOutputLength: 256 << 20 }) : iprEncoded;
  if (ipr.length < 4 || ipr.readUInt32LE(0) !== triangles || !hex64(p.ipr_sha256) || sha256(ipr) !== p.ipr_sha256.toLowerCase()) fail(`facade ${id} IPR parent identity`);
  // Complete record closure: every group's parents and fields end exactly at EOF.
  if (p.groups !== u32(16) || !Number.isSafeInteger(p.groups) || p.groups < 1 || p.groups > 4096) fail(`facade ${id} provenance/groups`);
  let cursor = 64 + Math.ceil(metaLen / 4) * 4;
  if (cursor > bytes.length || bytes.subarray(64 + metaLen, cursor).some((b) => b !== 0)) fail(`facade ${id} metadata padding`);
  const seen = new Uint8Array(triangles);
  for (let g = 0; g < p.groups; g++) {
    if (bytes.length - cursor < 64) fail(`short facade ${id} group`);
    const parents = u32(cursor);
    const lengths = Array.from({ length: 12 }, (_, k) => u32(cursor + 4 + k * 4));
    if (bytes.subarray(cursor + 52, cursor + 64).some((b) => b !== 0)) fail(`facade ${id} group reserved`);
    cursor += 64;
    if (parents < 1 || parents > triangles || cursor + parents * 4 > bytes.length) fail(`facade ${id} parent count`);
    let last = -1;
    for (let k = 0; k < parents; k++, cursor += 4) {
      const parent = u32(cursor);
      if (parent >= triangles || seen[parent] || parent <= last) fail(`facade ${id} duplicate/out-of-range parent`);
      seen[parent] = 1; last = parent;
    }
    for (const n of lengths) { cursor += n * 4; if (cursor > bytes.length) fail(`short facade ${id} field`); }
  }
  if (cursor !== bytes.length) fail(`facade ${id} trailing payload`);
  return { tile: id, sha256: sha256(bytes), bytes: bytes.length, groups: p.groups, iprTriangles: triangles, inputs: Object.keys(inputs).length };
}

/** Complete canonical native packet, never an arbitrary rendered proxy bank. */
export function tramServiceIdentity(b,lines,tram,drivers){
  if(!Buffer.isBuffer(b)||b.length<64||b.length>64*1024*1024||b.subarray(0,8).toString()!=='SOPTRAM1'||b.readUInt32LE(8)!==1)fail('tram complete bank header');
  const n=b.readUInt32LE(12),p=b.readUInt32LE(24);if(n>256*1024||b.readUInt32LE(16)!==484365||b.readUInt32LE(20)!==60||p<484365*60||b.length!==64+n+p)fail('tram complete bank dimensions');
  if(sha256(b.subarray(64))!==b.subarray(32,64).toString('hex'))fail('tram whole bank fingerprint');
  const m=JSON.parse(b.subarray(64,64+n)),payload=sha256(b.subarray(64+n));
  if(m.payload_sha256!==payload||!tram||sha256(tram)!==m.tram_sha256||!drivers||sha256(drivers)!==m.drivers_sha256||!lines||sha256(lines)!==m.label_source.lines_sha256)fail('tram actual geometry/assets/line identity');
  const canonical=['kinds','draws','driver_draws','materials','roof_draw','textures'].map(k=>JSON.stringify(m[k])).join('\n');
  const legacy=m.format==='sop-tram-service-v1'&&payload==='e7a4ae0125edaf5b9bd31d8aad5675b3d819fe6f31db09d0c6c7dccc16784e95'&&sha256(Buffer.from(canonical))==='4d5c90130c0ffa7f0aa8bf1d81aeb66fa04d84817cd40514d3d7c7977cb3b327';
  const known=[['74ac41ce06c6fd09ac30ac0aa9739ceb33a4cd9cbc675c5a2dd5947030a0ba69','ef7e6f13f80d9c17cb90da970102c624b854369257649949b05480fd17b3fd43','278bf1b6d80d2d0e9b7a8c8497cfc8c0148f9d37909505f74bfecf5363bac742']];
  const all=m.format==='sop-tram-service-v2'&&known.some(([p,c,l])=>p===payload&&c===sha256(Buffer.from(canonical))&&l===sha256(Buffer.from(JSON.stringify({labels:m.labels,fleet:m.fleet}))));
  if(!legacy&&!all)fail('tram actual Source layout/materials');
  return{bytes:b.length,sha256:sha256(b),format:m.format,vertices:484365,draws:m.draws.length,kinds:m.kinds.map(k=>({name:k.name,parts:k.sections.length})),routes:all?m.labels.length:1,label_layers:m.textures.length,line_sha256:sha256(lines),required_gaps:[...(all?[]:['other_36_lines']),'F_driving','ambient_stop_queues','rapier_tram_proxies']};
}

/** Same complete Source model/caption bank and raw timetable closure as Native.
 * Whole-file authentication establishes bank identity; Native still decodes the
 * schedule semantics. No caption re-render, timetable rewrite or map filtering. */
export function busServiceIdentity(bytes,index,raw,drivers,readShard) {
  const canonical='93f6852c9413e2e707d4100f8edf1d68424ac7bb07c76e41d954869229ca3c76';
  const source='7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d';
  if(!Buffer.isBuffer(bytes)||bytes.length<64||bytes.length>16*1024*1024||sha256(bytes)!==canonical)fail('bus canonical complete bank identity');
  const ml=bytes.readUInt32LE(12),pl=bytes.readUInt32LE(16);
  if(bytes.subarray(0,8).toString()!=='SOPBUS01'||bytes.readUInt32LE(8)!==1||bytes.readUInt32LE(20)!==2||ml>2*1024*1024||64+ml+pl!==bytes.length||sha256(bytes.subarray(64))!==bytes.subarray(32,64).toString('hex'))fail('bus complete bank dimensions/authentication');
  const m=JSON.parse(bytes.subarray(64,64+ml));
  if(index?.area!=='praha'||!Buffer.isBuffer(raw)||raw.length>2*1024*1024||sha256(raw)!==source||m.captions.lines_sha256!==source)fail('bus actual Praha catalogue identity');
  if(!Buffer.isBuffer(drivers)||drivers.length>1024*1024||sha256(drivers)!==m.drivers_sha256)fail('bus actual commercial driver identity');
  if(m.format!=='sop-bus-service-v1'||sha256(bytes.subarray(64+ml))!==m.payload_sha256||m.captions.routes.length!==698||m.captions.records.length!==1834||m.captions.raw_bytes!==212946944)fail('bus complete Source model/caption layout');
  const catalog=JSON.parse(raw),ids=[...new Set(Array.isArray(catalog.timetables)?catalog.timetables:[])];
  if(ids.length>64||ids.some(i=>!Number.isInteger(i)||i<0||i>=64))fail('bus declared timetable shard list');
  const shards=ids.map(id=>{const file='bus-timetable-'+id+'.json',b=readShard(file);if(!Buffer.isBuffer(b)||b.length>4*1024*1024)fail('bus required timetable shard '+file);try{JSON.parse(b);}catch{fail('bus invalid timetable JSON '+file);}return{file,bytes:b.length,sha256:sha256(b)};});
  return{bytes:bytes.length,sha256:canonical,format:m.format,models:2,routes:698,caption_records:1834,source_sha256:source,drivers_sha256:m.drivers_sha256,shards,timetable_semantics:'Native decode and ordinary runtime acceptance remain separate'};
}

/** Exact canonical banks consumed by the native standing-transit readers. */
export function standingTransitIdentity(kind, bytes, source) {
  const ferry = kind === 'ferry-service';
  if (!ferry && kind !== 'funicular-service') fail('unknown standing transit kind');
  const expected = ferry ? 'd7c0638682efb1cef9133baf8082fda9701bd1bd91eae92b411934bcdedd551d' : 'be734c4be9c13237c723e99fbf5e4c95449e7b1e3d081266f5970d94d44c9c73';
  const input = ferry ? '6f16aa5b4bf3c8db4db4978696334ca41963340b35abc6674647640df0135a18' : '0e376a0c2d5b423c4cfd1daa77f8d04eebf9453732e680e4ddde3eda83d445d6';
  if (!Buffer.isBuffer(bytes) || bytes.length < 64 || bytes.length > 4*1024*1024 || sha256(bytes) !== expected) fail(kind+' canonical complete bank identity');
  if (!Buffer.isBuffer(source) || sha256(source) !== input) fail(kind+' actual '+(ferry?'river':'index')+' identity');
  const offset = ferry ? 64 : 12;
  const size = bytes.readUInt32LE(ferry ? 12 : 8);
  if (size > (ferry ? 1024*1024 : 128*1024) || offset+size > bytes.length) fail(kind+' bounded metadata');
  const metadata = JSON.parse(bytes.subarray(offset,offset+size));
  return {bytes:bytes.length,sha256:expected,format:metadata.format,source_sha256:input,
    models:ferry?metadata.models.length:metadata.cars.length,lines:metadata.lines.length};
}
/** Complete canonical boat packet plus the actual shared river/map/crew inputs. */
export function boatServiceIdentity(bytes,index,river,crew) {
  const expected='213c6e9f68e188a19bc83448445135d6597dcd1e12215e5dc1fe4d95f197e2f5';
  if(!Buffer.isBuffer(bytes)||bytes.length<64||bytes.length>4*1024*1024||sha256(bytes)!==expected)fail('boat canonical complete bank identity');
  const size=bytes.readUInt32LE(12),payload=bytes.readUInt32LE(16),count=bytes.readUInt32LE(20);
  if(bytes.subarray(0,8).toString()!=='SOPBOAT1'||bytes.readUInt32LE(8)!==1||size>256*1024||64+size+payload!==bytes.length||sha256(bytes.subarray(64))!==bytes.subarray(32,64).toString('hex'))fail('boat bank dimensions/authentication');
  const metadata=JSON.parse(bytes.subarray(64,64+size));
  for(const [name,input]of [['index',index],['river',river],['occupants',crew]])if(!Buffer.isBuffer(input)||sha256(input)!==metadata[name+'_sha256'])fail('boat actual '+name+' identity');
  if(metadata.format!=='SourceRiverBoatsV1'||metadata.models.length!==count||metadata.boats.length!==13||metadata.boats.filter(b=>b.kind==='cruise').length!==4||metadata.occupants>=count)fail('boat complete Source layout');
  return{bytes:bytes.length,sha256:expected,format:metadata.format,models:count,boats:13,cruises:4,index_sha256:metadata.index_sha256,river_sha256:metadata.river_sha256,crew_sha256:metadata.occupants_sha256};
}
function requireTransitPreparations(spec,included) {
  for (const launcher of spec.launchers) for (const [flag,kind] of [['--police','near-traffic'],['--trams','tram-service'],['--buses','bus-service'],['--funiculars','funicular-service'],['--ferries','ferry-service'],['--boats','boat-service']]) {
    if (launcher.args.includes(flag) && ![...included].some(n=>spec.preparations[n]?.kind===kind)) fail(launcher.file+' requires supplied '+kind+' preparation');
  }
}

/** Identity of one supplied/packaged preparation; refuses anything incomplete. */
function preparationIdentity(name, kind, files, index, readData, carsGlb, readPublic = () => null) {
  if(kind==='bus-service'){if(files.length!==1||files[0].rel!=='')fail(name+' must be exactly one complete bus bank');return{name,kind,...busServiceIdentity(files[0].bytes,index,readData('buses.json'),readPublic('car-drivers.glb'),readData)};}
  if(kind==='boat-service'){if(files.length!==1||files[0].rel!=='')fail(`${name} must be exactly one complete boat bank`);return{name,kind,...boatServiceIdentity(files[0].bytes,readData('index.json'),readData('river.json'),readPublic('cruiser-occupants.glb'))};}
  if(kind==='funicular-service'||kind==='ferry-service'){
    if(files.length!==1||files[0].rel!=='')fail(`${name} must be exactly one complete bank`);
    return{name,kind,...standingTransitIdentity(kind,files[0].bytes,readData(kind==='ferry-service'?'river.json':'index.json'))};
  }
  if(kind==='tram-service'){if(files.length!==1||files[0].rel!=='')fail(`${name} must be exactly one tram bank`);return{name,kind,...tramServiceIdentity(files[0].bytes,readData('lines.json'),readPublic('trams.glb'),readPublic('car-drivers.glb'))};}
  if (kind === 'formed-coupe') {
    if (files.length !== 1 || files[0].rel !== '') fail(`${name} must be exactly one file`);
    return {name,kind,...formedCoupeIdentity(files[0].bytes,carsGlb,readPublic('coupe-street.glb'))};
  }
  if (kind === 'formed-sedan') {
    if (files.length !== 1 || files[0].rel !== '') fail(`${name} must be exactly one file`);
    return {name,kind,...formedSedanIdentity(files[0].bytes,carsGlb,readPublic('sedan-street.glb'),readPublic('sedan-upholstery.webp'))};
  }
  if (kind === 'near-traffic') {
    if (files.length !== 1 || files[0].rel !== '') fail(`${name} must be exactly one file`);
    return { name, kind, ...nearTrafficIdentity(files[0].bytes, carsGlb) };
  }
  if (files.length < 1 || files.length > index.tiles.length) fail(`${name} must hold 1..${index.tiles.length} facade tiles`);
  const tiles = files.map((f) => facadeTileIdentity(f.rel, f.bytes, index, readData));
  return { name, kind, tiles, bytes: tiles.reduce((n, t) => n + t.bytes, 0) };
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

const SYSTEM_DLLS = new Set(`kernel32 kernelbase ntdll uiautomationcore user32 gdi32 gdiplus advapi32 ole32 oleaut32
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

function surveyReader(read) {
  return (rel) => {
    const bytes=read(rel);
    if(!bytes)return null;
    if(!rel.endsWith('.passages.json.gz'))return JSON.parse(bytes.toString('utf8'));
    if(bytes.length>4<<20)fail('passage header exceeds encoded budget '+rel);
    const bank=JSON.parse(gunzipSync(bytes,{maxOutputLength:16<<20}));
    if(bank.packed){
      const name=rel.replace('.json.gz','.bin.gz'),payload=read(name);
      if(!payload||payload.length>40<<20||payload.length!==bank.packed.bytes||sha256(payload)!==bank.packed.digest)
        fail('missing or mismatched passage companion '+name);
    }
    return bank;
  };
}

/** Every file the native readers request for each tile listed in index.json. */
export function dataClosure(index, readTile) {
  if (!index || index.format !== 2 || !Array.isArray(index.tiles)) fail('map index.json is not format 2 with a tile list');
  if (index.tiles.length === 0 || index.tiles.length > 16384) fail('map index tile count outside 1..16384');
  const suffix = index.gzip ? '.gz' : '';
  for (const list of [index.tin?.tiles??[],index.terrain?.structures??[]]) {
    if (!Array.isArray(list)||list.length>16384||list.some(id=>typeof id!=='string'||!/^\d{1,10}_\d{1,10}$/.test(id))) fail('map optional tile manifest budget/identity');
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
    // Earlier preview maps can contain raw centre lines alone. Native
    // surveys must include the complete derived geometry for each one.
    if(tile?.nativePaint && tile.passages?.length){
      const header=key+'.passages.json.gz';
      required.push(header);
      if(readTile(header)?.packed)required.push(key+'.passages.bin.gz');
    }
    if (tin.has(id)) required.push(`${key}.tin.bin.gz`);
    if (levels.has(id)) required.push(`${key}.levels.bin${suffix}`);
  }
  return required;
}

// ---------------------------------------------------------------- launchers

/** Same map-local coverage convention as native Coverage::at. This proves only
 * indexed coverage, not collision/placement readiness, which the game owns. */
export function launchStart(index,value) {
  const at=typeof value==='string'?value.split(',').map(n=>{
    if(!/^-?(?:0|[1-9][0-9]{0,7})(?:\.[0-9]{1,16})?$/.test(n))fail('invalid --start coordinate');return Number(n);
  }):value;
  if(!Array.isArray(at)||at.length!==2||at.some(n=>typeof n!=='number'||!Number.isFinite(n)||Math.abs(n)>1e7))fail('invalid --start coordinate pair');
  if(!Array.isArray(index.origin)||!Array.isArray(index.size)||index.origin.length!==2||index.size.length!==2
    ||[...index.origin,...index.size,index.tile].some(n=>typeof n!=='number'||!Number.isFinite(n))
    ||index.tile<=0||index.size.some(n=>n<=0))fail('map lacks finite start coverage');
  if(at.some((n,a)=>n < -index.origin[a]||n >= index.size[a]-index.origin[a]))fail('start outside map extent');
  const tile=at.map((n,a)=>Math.floor((n+index.origin[a])/index.tile));
  if(!index.tiles.some(t=>t[0]===tile[0]&&t[1]===tile[1]))fail('start has no indexed map tile');
  return {at:[...at],tile};
}

/** Batch launcher: relative paths after pushd, so spaces, parentheses and & in the
 * folder name never reach a parenthesised block or an unquoted argument. */
export function launcherArguments(launcher, area, prepared = [], start = null, inputs = {}) {
  const flags = new Set(Object.values(PREPARATION_KINDS).map((k) => k.flag).filter(Boolean));
  for (const p of prepared) {
    if (!flags.has(p.flag) || !/^assets\/native\/[a-z0-9][a-z0-9.-]{0,63}$/.test(p.target)) fail(`unsafe prepared launcher input ${p.flag} ${p.target}`);
  }
  const args = [...launcher.args, ...prepared.flatMap((p) => [p.flag, `"${p.target.replaceAll('/', '\\')}"`]),
    '--assets', '"public"', '--data', `"public\\data\\${area}"`, '--save-dir', `"${PROFILE}"`];
  if(launcher.args.includes('--buses')||inputs.stopBank)args.push('--departures',`"${safeRelative(inputs.departures??`public/data/${area}`).replaceAll('/','\\')}"`);
  if(inputs.stopBank)args.push('--stop-bank-cache',`"${safeRelative(inputs.stopBank).replaceAll('/','\\')}"`);
  if(inputs.country){
    args.push('--dynamic-countryside','--countryside-archive',`"${safeRelative(inputs.country.archive).replaceAll('/','\\')}"`,'--countryside-elevation',`"${safeRelative(inputs.country.elevation).replaceAll('/','\\')}"`);
  }
  if(start!==null){
    if(!Array.isArray(start)||start.length!==2||start.some(n=>typeof n!=='number'||!Number.isFinite(n)||Math.abs(n)>1e7))fail('invalid launcher start');
    args.push(`--at=${start.join(',')}`);
  }
  for (const a of launcher.args) if (!/^--[a-z][a-z0-9-]*$/.test(a)) fail(`launcher argument is not a plain flag: ${a}`);
  if (!/^[a-z0-9_-]+$/.test(area)) fail(`unsafe map directory name: ${area}`);
  return args;
}
export function launcherText(launcher,area,prepared=[],start=null,inputs={}){
  const args=launcherArguments(launcher,area,prepared,start,inputs);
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

function platformLauncher(launcher,area,prepared,start,inputs,target){
  if(target===WINDOWS_TARGET)return launcherText(launcher,area,prepared,start,inputs);
  const args=launcherArguments(launcher,area,prepared,start,inputs).map(a=>a[0]==='"'?a.slice(1,-1).replaceAll('\\','/'):a);
  return posixLauncher(launcher,args);
}
function packageLaunchers(spec,included,target){return spec.launchers.map(l=>({...describeLauncher(l,included),file:launcherFile(l.file,target)}));}
function readmeText(spec, index, launchers, preparations, dependency = null, inputs = {}) {
  if(spec.profile==='full-city')return [
    'Streets of Prague - Native Windows portable candidate',
    '',
    'Extract the WHOLE folder somewhere writable, then double-click play.cmd.',
    'Windows x64 with supported Direct3D 12/Vulkan drivers is required. No Rust,',
    'Node, local server or install is needed. This package has not been tested on',
    'a clean machine or other operating systems by the packager.',
    '',
    `Map: ${index.area}, built ${index.built}. All supplied indexed city data is local.`,
    'The finite full-city asset catalogue and complete supplied service/model banks',
    'are checked before packaging. Native still owns decode, resource admission,',
    'readiness and runtime errors. Full input closure does not certify every',
    'gameplay, graphics or platform feature; remaining port gates stay required.',
    ...(inputs.departures?[`Transport data: ${inputs.departures}. Its original catalogue/timetables`,
      'are separate from the playable map; no schedules are generated or rewritten.']:[]),
    ...(inputs.country?['Country: the actual Source PMTiles archive and listed z12 local Terrarium',
      'cells are supplied. Offline coverage is ONLY those real inputs, including',
      'all cells each Source query needs. Missing local heights use the canonical',
      'online endpoint; unavailable required data holds/refuses at runtime.',
      'No offline-anywhere or untested country/platform completion is claimed.']:
      ['Country/anywhere inputs require the separate country packaging profile.',
       'That remains required runtime scope; this package claims city inputs only.']),
    '',
    'Optional live weather and internet radio require a connection. Local playback',
    'and the supplied city data do not require a web server.',
    `Saves, settings and last-run.log are written only to ${PROFILE}\\ next to play.cmd.`,
    'Existing user profiles are never bundled. Extract into a writable directory.',
    'Keep public\\data and assets\\native with the executable; package-relative',
    'paths work when launched from another working directory.',
    '',
    'WASD/arrows move or drive; E enters/exits; Space jumps/handbrakes; Shift runs.',
    '1/2/3 select third-person/overhead/eye; right mouse orbits; C centres camera.',
    'Esc opens pause/saved games/help/settings; F11 graphics; F10 audio; H horn.',
    'Use the ordinary start/character and saved-game UI. Physical is the only mode.',
    'Append --mute to play.cmd for silent playback. Errors are in profile\\last-run.log.',
    '',
    'Integrity: package-manifest.json records the exact supplied executable SHA-256,',
    'its embedded self-reported build record, PE imports and every packaged file.',
    'The packager never rebuilds or runs it; no reproducible-build claim is made.',
    'Licences/credits: licences\\README-credits.md, licences\\assets-SOURCES.md,',
    'public\\audio\\SOURCES.md, public\\rocketbox\\LICENSE.md and',
    'third-party\\rust\\INDEX.txt. All source/data/recording licences still apply.',
    '',
  ].join('\r\n');
  const facades = preparations.find((p) => p.kind === 'facade-tiles');
  const near = preparations.find((p) => p.kind === 'near-traffic');
  const formed = preparations.find((p) => p.kind === 'formed-sedan');
  const coupe = preparations.find((p) => p.kind === 'formed-coupe');
  const users = (name) => launchers.filter((l) => l.prepared?.includes(name)).map((l) => l.file).join(' and ');
  const prepared = preparations.length === 0
    ? ['Base preview: no prepared facades or near-car bank are included, so buildings',
      'stay coarse and nearby traffic keeps its simpler far bodies.']
    : ['Prepared inputs in assets\\native\\ (used automatically by the launchers):',
      ...(facades ? [`  facades for ${facades.tiles.length} of ${index.tiles.length} map tiles (${facades.tiles.map((t) => t.tile).join(', ')}), ${users(facades.name)};`,
        '  every other tile keeps coarse buildings.'] : ['  no prepared facades: buildings stay coarse.']),
      ...(near ? [`  the near-car bank (${near.classes.length} source car classes), ${users(near.name)}.`]
        : ['  no near-car bank: nearby traffic keeps its simpler far bodies.']),
      ...(formed ? [`  the complete formed Sedan sibling and source textures, ${users(formed.name)};`,
        '  runtime instrument/GPU readiness still requires a qualified executable.'] : [coupe?'  no formed Sedan cache: Sedans keep the pre-formed near body.':'  no formed Sedan cache: the near bank, if supplied, stays pre-formed.']),
      ...(coupe?[`  the complete formed Coupe sibling and source shell/trim, ${users(coupe.name)};`,
        '  the executable must actually support its sibling loader and source GPU family.']:[])];
  return [
    'Streets of Prague - native Windows PREVIEW',
    '==========================================',
    '',
    'An unfinished preview of the native (Rust/wgpu) port: third-person walking and',
    `Physical driving on the streamed ${index.area} map. Not a release; many features of the`,
    'browser game are not in it yet. It has not been validated on other machines.',
    '',
    'Run: extract the WHOLE folder somewhere writable, then double-click',
    ...launchers.map((l) => `  ${l.file.padEnd(20)} ${l.title}`),
      'No Rust, Node or server is needed. The map is local; optional live internet',
      'radio needs a connection. Windows 10/11 x64 and a',
    'GPU with Direct3D 12 or Vulkan drivers are expected. Sound is on; add --mute to',
    'the command line (e.g. play.cmd --mute) to play silently.',
    '',
    ...prepared,
    '',
    `Saves, settings and the last run's log go in the ${PROFILE}\\ folder created next`,
    'to the launchers on first run; none is shipped. Delete it to start fresh.',
    'Resume the autosave with:',
    '  play.cmd --resume auto',
    '',
    'Controls: W/S or Up/Down walk, or accelerate/brake/reverse; A/D or Left/Right turn;',
    'Shift run; Space jump on foot, handbrake while driving; E enter/exit a nearby',
    'stopped car; right mouse drag orbits the camera; C centres it; 1/2/3 third',
    'person/overhead/eye height; P pause; R tune radio while driving (Shift+R',
    'previous); Q horn; M sound; F5 save; Esc opens the pause/save menu; F10 audio',
    'settings. Physical is the only handling mode. Load saves through Saved Games.',
    '',
    `Map: ${index.area}, built ${index.built}${index.pipeline == null ? '' : ` (pipeline ${index.pipeline})`}.`,
    `Integrity: ${MANIFEST} lists the SHA-256 of every file. Check one in PowerShell with`,
    '  Get-FileHash sop-native.exe',
    '',
    'Licences and credits: licences\\ (code: AGPL-3.0; map data, sounds, avatars and',
    'models keep their own licences, listed in licences\\README-credits.md,',
    'public\\audio\\SOURCES.md and public\\rocketbox\\LICENSE.md).',
    ...(dependency ? ['Rust dependency inventory: third-party\\rust\\INDEX.txt.',
      'Missing licence texts and release requirements remain in package-manifest.json.'] : []),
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
  const platform=nativePlatform(opts.target??WINDOWS_TARGET),BINARY=platform.binary;
  if(platform.os!=='win32'&&opts.zip)fail('Unix folder packages require a mode-preserving archive workflow; --zip remains Windows-only');
  const selectedProfile=opts.profile??'preview';
  if(!['preview','full-city','country'].includes(selectedProfile))fail('profile must be preview, full-city or country');
  if(opts.dryRun&&opts.zip)fail('--dry-run cannot create an archive');
  if (opts.formedCoupeCache != null && opts.nearTrafficCache == null) fail('--formed-coupe-cache requires --near-traffic-cache');
  if (opts.formedSedanCache != null && opts.nearTrafficCache == null) fail('--formed-sedan-cache requires --near-traffic-cache');
  if (opts.sourceCommit != null && !/^[0-9a-f]{40}$/i.test(opts.sourceCommit)) fail('--source-commit must be a full40-digit git hash');
  const repo = realInput(opts.repo ?? resolve(dirname(fileURLToPath(import.meta.url)), '..'), 'repository');
  const binary = realInput(opts.binary ?? fail('--binary <sop-native.exe> is required'), 'binary');
  const shop = opts.shopTextures == null ? null : realInput(opts.shopTextures, 'shop textures');
  const pub = realInput(opts.public ?? fail('--public <public dir> is required'), 'public directory');
  const data = realInput(opts.data ?? fail('--data <map dir> is required'), 'map data directory');
  const specPath = realInput(opts.spec ?? join(repo, 'scripts', selectedProfile==='preview'?'rust-windows-runtime-assets.json':'rust-windows-full-runtime-assets.json'), 'runtime asset manifest');
  if (!opts.out) fail('--out <fresh directory> is required');
  const out = assertFreshOutput(resolve(opts.out), opts.out);
  safeRelative(basename(out));
  if (!lstatSync(pub).isDirectory() || !lstatSync(data).isDirectory()) fail('--public and --data must be directories');

  const spec = JSON.parse(readRegular(specPath, 1 << 20).toString('utf8'));
  validateSpec(spec);
  if(selectedProfile!=='preview'&&spec.profile!=='full-city')fail('full profile requires the audited full-city asset specification');
  const licenceFiles = spec.licenceFiles.map((l) => ({ from: within(repo, l.from), to: l.to, source:l.from }));
  const dependency = opts.dependencyNotices == null ? null : readDependencyNotices(opts.dependencyNotices,repo,platform.target);
  // The runtime spec and verifier both require these explicit legacy paths.
  // Authenticated upstream supplements remain additional notice provenance;
  // retain the small original copies rather than invalidate the built package.
  if(selectedProfile!=='preview'&&(!dependency||dependency.identity.missingLicenses.length))fail('full profile requires a complete dependency-notices inventory');
  const country=countryInputs(opts,repo,out,selectedProfile);

  // Optional prepared inputs, each mapped to the one declared preparation of its kind.
  const supplied = [['facade-tiles', opts.facadeCache, 'facade cache directory'], ['near-traffic', opts.nearTrafficCache, 'near traffic cache'], ['formed-sedan', opts.formedSedanCache, 'formed Sedan cache'], ['formed-coupe', opts.formedCoupeCache, 'formed Coupe cache'],['tram-service',opts.tramModelCache,'tram service cache'],['funicular-service',opts.funicularModelCache,'funicular service cache'],['ferry-service',opts.ferryModelCache,'ferry service cache'],['boat-service',opts.boatModelCache,'boat service cache'],['bus-service',opts.busModelCache,'bus service cache']]
    .filter(([, path]) => path != null)
    .map(([kind, path, label]) => {
      const name = Object.keys(spec.preparations ?? {}).find((n) => spec.preparations[n].kind === kind) ?? fail(`runtime spec declares no ${kind} preparation`);
      if (!spec.launchers.some((l) => l.prepared?.includes(name))) fail(`no launcher uses preparation ${name}`);
      const real = realInput(path, label);
      const st = lstatSync(real);
      if (kind === 'facade-tiles' ? !st.isDirectory() : !st.isFile()) fail(`${label} must be a ${kind === 'facade-tiles' ? 'directory' : 'regular file'}: ${path}`);
      return { name, kind, path: real, ...spec.preparations[name] };
    });

  // Disjointness: the fresh output must not sit inside, or contain, any input.
  const sources = [['binary', binary], ['public', pub], ['data', data], ['spec', specPath], ...licenceFiles.map((l) => ['licence', l.from]),
    ...supplied.map((p) => [p.name, p.path]), ...(dependency ? [['dependency notices',dependency.directory],['notice lock',join(repo,'rust/Cargo.lock')]] : [])];
  if (shop) sources.push(['shop textures', shop]);
  for (const [kind, path] of sources) {
    if (inside(out, path) || inside(path, out)) fail(`output ${out} overlaps ${kind} input ${path}`);
  }

  // Inputs, all read before anything is written.
  const exe = readRegular(binary);
  const buildIdentity=nativeBuildIdentity(exe);
  if(selectedProfile!=='preview'&&!buildIdentity?.commit)fail('full profile requires the exact executable embedded Source build identity');
  if(opts.sourceCommit&&buildIdentity?.commit&&opts.sourceCommit.toLowerCase()!==buildIdentity.commit)fail('claimed source commit differs from supplied executable build record');
  const pe = platform.os==='win32'?peInfo(exe):unixBinaryInfo(exe,platform.target);
  if (pe.machine !== platform.arch) fail(`binary is ${pe.machine}, expected ${platform.arch}`);
  const peProblems = platform.os==='win32'?importProblems(pe):unixImportProblems(pe);
  if (peProblems.length) fail(`binary has non-system DLL imports:\n  ${peProblems.join('\n  ')}`);
  const sourcePaths = sourcePathAudit(exe);
  if (opts.strictSourcePaths && !sourcePaths.clean) fail('binary contains host source paths; provide a remapped build (input unchanged)');

  const indexBytes = readRegular(join(data, 'index.json'), 64 << 20);
  const index = JSON.parse(indexBytes.toString('utf8'));
  const area = basename(data);
  if (!/^[a-z0-9_-]+$/.test(area)) fail(`unsafe map directory name: ${area}`);
  const dataFiles = walk(data);
  // Timetables are a separate real Source dataset; never rewrite them to the map.
  const departures=opts.departures==null?null:realInput(opts.departures,'departures directory');
  const departuresFiles=departures?walk(departures):[];
  const departuresIndex=departures?JSON.parse(readRegular(join(departures,'index.json'),64<<20)):index;
  const departuresArea=departures?basename(departures):area;
  if(!/^[a-z0-9_-]+$/.test(departuresArea))fail('unsafe departures directory name');
  if(departures&&!same(departures,data)&&departuresArea===area)fail('distinct map/departures inputs cannot share a packaged directory');
  if(departures&&(inside(out,departures)||inside(departures,out)))fail('output overlaps departures input');
  const launcherInputs=departures?{departures:`public/data/${departuresArea}`} : {};
  if(country)launcherInputs.country=country.identity;
  const dataSet = new Set(dataFiles.map((f) => f.rel));
  const readTile = surveyReader(rel=>dataSet.has(rel)?readRegular(join(data,rel),64<<20):null);
  const missing = [];
  for (const rel of [...spec.dataRequired.files, ...dataClosure(index, readTile)]) {
    if (!dataSet.has(rel)) missing.push(`data/${rel}`);
  }
  const start=opts.start==null?null:launchStart(index,opts.start);
  if(index.area!=='ujezd'&&!start)fail('non-Ujezd maps require explicit --start=EAST,NORTH; no guessed initial position');

  // Prepared inputs are read whole and checked against the map/public files
  // that are packaged with them, before any output exists.
  const dataPaths = new Map(dataFiles.map((f) => [f.rel, f.path]));
  const readData = (rel) => (dataPaths.has(rel) ? readRegular(dataPaths.get(rel), 64 << 20) : null);
  const stop=stopInput(opts.stopBankCache,index,readData('buses.json'),out);
  if(selectedProfile!=='preview'&&index.area==='praha'&&!stop)fail('full Praha profile requires --stop-bank-cache for the complete actual stop catalogue');
  if(selectedProfile!=='preview'&&index.area==='praha')requireFullStopMetadata(stop.identity.metadata.sha256);
  if(stop&&spec.launchers.some(l=>!l.args.includes('--source-atmosphere')))fail('stop bank launcher requires Source atmosphere');
  if(stop)launcherInputs.stopBank=stop.identity.directory;
  const preparedFiles = [], preparations = [];
  for (const p of supplied) {
    const files = p.kind !== 'facade-tiles'
      ? [{ rel: '', bytes: readRegular(p.path, p.kind==='tram-service'?64<<20:16 << 20) }]
      : walk(p.path, { entryLimit: 4096 }).map((f) => ({ rel: f.rel, bytes: readRegular(f.path, 64 << 20) }));
    for (const f of files) if (!sourcePathAudit(f.bytes).clean) fail(`${p.name} input contains host paths`);
    const carsGlb = p.kind !== 'facade-tiles' ? readRegular(publicInput(pub, 'cars.glb'),p.kind==='formed-coupe'?4<<20:LIMITS.fileBytes) : null;
    const readPublic = (rel) => readRegular(publicInput(pub,rel),4<<20);
    const serviceIndex=p.kind==='bus-service'?departuresIndex:index;
    const serviceRead=p.kind==='bus-service'&&departures?rel=>readRegular(within(departures,rel),64<<20):readData;
    preparations.push({ ...preparationIdentity(p.name, p.kind, files, serviceIndex, serviceRead, carsGlb,readPublic), target: p.target, flag: PREPARATION_KINDS[p.kind].flag });
    for (const f of files) preparedFiles.push({ rel: f.rel ? `${p.target}/${f.rel}` : p.target, bytes: f.bytes, source: f.rel ? `prepared/${p.name}/${f.rel}` : `prepared/${p.name}` });
  }
  const included = new Set(preparations.map((p) => p.name));
  if(selectedProfile!=='preview')for(const name of spec.requiredPreparations??[])if(!included.has(name))fail(`full profile requires supplied preparation ${name}`);
  if(selectedProfile!=='preview'&&preparations.some(p=>p.kind==='tram-service'&&p.format!=='sop-tram-service-v2'))fail('full profile requires the complete Source tram route bank, not the legacy one-route bank');

  requireTransitPreparations(spec,included);
  const launchers = spec.launchers;
  const groups = new Set([...launchers.flatMap((l) => l.groups), ...supplied.flatMap((p) => p.groups)]);
  const publicFiles = new Set(spec.publicLicenceFiles.map(safeRelative));
  for (const g of groups) {
    const group = spec.groups[g] ?? fail(`launcher uses unknown asset group ${g}`);
    for (const f of group.files) publicFiles.add(safeRelative(f));
  }
  const publicList = [...publicFiles].sort();
  for (const rel of publicList) {
    try {
      const st = lstatSync(publicInput(pub, rel));
      if (st.isSymbolicLink() || !st.isFile()) missing.push(`public/${rel} (not a regular file)`);
    } catch (error) {
      missing.push(`public/${rel}: ${error.message}`);
    }
  }
  if (missing.length) fail(`required runtime files are missing; no package written:\n  ${missing.join('\n  ')}`);
  if(selectedProfile!=='preview')for(const rel of publicList){
    const expected=spec.assetIdentity?.[rel]??fail(`full catalogue lacks authenticated public/${rel}`);
    if(!sameJson(fileIdentity(publicInput(pub,rel)),expected))fail(`full catalogue identity differs: public/${rel}`);
  }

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
  if (shop) {
    const bytes = readRegular(shop, SHOP_TEXTURES.bytes);
    if (bytes.length !== SHOP_TEXTURES.bytes || sha256(bytes) !== SHOP_TEXTURES.sha256) fail('shop texture revision mismatch');
    add(SHOP_TEXTURES.path, 'asset', null, bytes);
  }
  for (const rel of publicList) add(`public/${rel}`,'asset',publicInput(pub,rel),null,`public/${rel}`);
  for (const f of dataFiles) add(`public/data/${area}/${f.rel}`,'data',f.path,null,`data/${f.rel}`);
  if(departures&&!same(departures,data))for(const f of departuresFiles)add(`public/data/${departuresArea}/${f.rel}`,'asset',f.path,null,`departures/${f.rel}`);
  for(const f of country?.files??[])add(f.rel,'asset',f.path,null,f.rel);
  for(const f of stop?.files??[])add(f.rel,'asset',f.path,null,f.rel);
  for (const f of preparedFiles) add(f.rel,'prepared',null,f.bytes,f.source);
  for (const l of licenceFiles) add(l.to,'licence',l.from);
  for (const f of dependency?.files??[]) add(`${NOTICES}/${f.rel}`,'dependency-notice',null,f.bytes,f.rel==='Cargo.lock'?'rust/Cargo.lock':`dependency-notices/${f.rel}`);
  add(RUNTIME_ASSETS,'spec',null,readRegular(specPath));
  for (const l of launchers) add(launcherFile(l.file,platform.target),'launcher',null,Buffer.from(platformLauncher(l,area,launcherPrepared(spec,l,included),start?.at??null,launcherInputs,platform.target)));
  add('README-PREVIEW.txt','readme',null,Buffer.from(platform.os==='win32'?readmeText(spec,index,launchers,preparations,dependency,launcherInputs):unixReadme(platform,dependency)));
  if (names.has(MANIFEST)) fail('reserved manifest filename');
  // This is the complete, validated plan boundary. Dry runs never mkdir/copy,
  // write a manifest, execute an input, launch the game, or create an archive.
  if(opts.dryRun)return {ok:true,dryRun:true,packageProfile:selectedProfile,outputCreated:false,
    binary:{...fileIdentity(binary),buildIdentity,pe,sourcePaths},
    data:{area:index.area,built:index.built,indexSha256:sha256(indexBytes),files:dataFiles.length},
    inputs:launcherInputs,...(stop?{stopBank:stop.identity}:{}),preparations,launchers:packageLaunchers(spec,included,platform.target),target:platform.target,
    files:plan.map(f=>({path:f.rel,role:f.role,...(f.bytes?{bytes:f.bytes.length,sha256:sha256(f.bytes)}:fileIdentity(f.path))})),
    bytes:total,gaps:['Input closure only; runtime/device/clean-machine and other-platform gates remain unqualified.',
      ...(country?[country.identity.offline]:['Country/anywhere inputs are a separate required profile/runtime gate.'])]};
  mkdirSync(out);
  const files = [];
  const put = (rel, bytes, role, source) => {
    safeRelative(rel);
    const to = join(out, ...rel.split('/'));
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, bytes, { flag: 'wx' });
    if(platform.os!=='win32'&&(role==='binary'||role==='launcher'))chmodSync(to,0o755);
    files.push({ path: rel, role, bytes: bytes.length, sha256: sha256(bytes), ...(source ? { source } : {}) });
  };
  for (const f of plan) put(f.rel,f.bytes??readRegular(f.path),f.role,f.source);

  const packagerCommit = git(repo, ['rev-parse', 'HEAD']);
  const packagerDirty = git(repo, ['status', '--porcelain', '--', 'scripts/rust-package-windows.mjs', 'scripts/rust-windows-runtime-assets.json']);
  const binaryFile = files.find((f) => f.path === BINARY);
  const manifest = {
    schema: platform.schema,
    ...(platform.os==='win32'?{}:{target:platform.target}),
    preview: true,
    packageProfile:selectedProfile,
    inputs:launcherInputs,
    ...(stop?{stopBank:stop.identity}:{}),
    ...(departures?{departures:{directory:`public/data/${departuresArea}`,indexSha256:sha256(readRegular(join(departures,'index.json'),64<<20)),area:departuresIndex.area,built:departuresIndex.built}}:{}),
    notice: platform.os==='win32'?'Native Windows preview. Not a release; not validated on other devices; incomplete compared with the browser game.':`Native ${platform.os} preview. Not a release; not validated on other devices; incomplete compared with the browser game.`,
    created: new Date().toISOString(),
    packager: { commit: packagerCommit, dirty: packagerDirty === null ? null : packagerDirty !== '', node: process.version,
      scriptSha256:sha256(readRegular(fileURLToPath(import.meta.url))),assetSpecSha256:sha256(readRegular(specPath)) },
    binary: {
      path: BINARY,
      sha256: binaryFile.sha256,
      bytes: binaryFile.bytes,
      sourceCommit: opts.sourceCommit?.toLowerCase() ?? buildIdentity?.commit ?? null,
      sourceCommitVerified: false,
      buildIdentity,
      version: nativeBuildVersion(buildIdentity),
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
      ...(start?{start}:{}),
    },
    preparations,
    ...(dependency ? {dependencyNotices:dependency.identity} : {}),
    launchers: packageLaunchers(spec,included,platform.target),
    profile: { directory: PROFILE, created: 'by the launcher on first run; excluded from verification' },
    gaps: [
      'Not launched or device-validated by the packager.',
      ...(selectedProfile==='preview'?[]:['Full-city describes admitted input closure, not full port/platform/gameplay qualification. AA and all remaining runtime gates remain required.',
        ...(country?[country.identity.offline]:['Country/anywhere is a separate required profile/runtime gate; no offline-country coverage is claimed.'])]),
      ...(preparations.length === 0
        ? ['Base preview: no prepared facade or near-traffic inputs were supplied; buildings stay coarse and nearby traffic keeps far bodies.']
        : ['Prepared inputs are checked for format, checksums and public map/model identity on CPU only; their GPU decoding and presentation are not validated by the packager.']),
      ...preparations.filter((p) => p.kind === 'facade-tiles').map((p) => `Prepared facades cover ${p.tiles.length} of ${index.tiles.length} map tiles; the others keep coarse buildings.`),
      ...(preparations.some(p=>p.kind==='formed-coupe')?[COUPE_GAP]:[]),
      ...(!sourcePaths.clean ? ['Developer binary contains host source locations in diagnostic strings; use a remapped build for release.'] : []),
      ...(dependency ? dependencyGaps(dependency.identity) : ['Third-party Rust crate licence aggregation remains release work.']),
      'Corresponding source is not bundled; embedded build identity is self-reported, not reproducible-build verification.',
      ...(platform.os==='win32'?['GPU driver DLLs (Direct3D 12/Vulkan) come from the system; optional runtime-loaded DLLs are not shipped.']:unixGaps(platform)),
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
  // Every shipped input named profile/profiles is already forbidden. Exclude
  // the writable local profile even when archiving a previously exercised build.
  execFileSync(tar, ['-a', '-c', '-f', target, '-C', dirname(out), '--exclude', PROFILE, '--', basename(out)], { stdio: 'inherit', timeout: 600000 });
  return { path: target, sha256: sha256(readRegular(target, 2 ** 31 - 1)) };
}

export function archive(input){
  const manifest=JSON.parse(readRegular(join(realInput(input,'package directory'),MANIFEST),LIMITS.manifestBytes));
  if(manifest.schema===UNIX_SCHEMA)return archiveUnix(input,{verifyPackage:verify,safeRelative,limits:LIMITS});
  const out=realInput(input,'package directory');
  const checked=verify(out);
  return{...checked,zip:zip(out)};
}

export function extractArchive(input,out){return extractUnix(input,out,{verifyPackage:verify,safeRelative,limits:LIMITS});}

// ------------------------------------------------------------------ verify

/** Integrity and required-file check of a built package; never runs the game. */
export function verify(dir) {
  const root = realInput(dir, 'package directory');
  const problems = [];
  const manifestRaw=readRegular(join(root,MANIFEST),LIMITS.manifestBytes);
  const manifest = JSON.parse(manifestRaw.toString('utf8'));
  if (/\b[A-Za-z]:[\\/]/.test(manifestRaw.toString('utf8'))||!sourcePathAudit(manifestRaw).clean) fail('absolute host path in package manifest');
  if (!SCHEMAS.has(manifest.schema)) fail(`unknown package schema: ${manifest.schema}`);
  const platform=nativePlatform(manifest.schema===UNIX_SCHEMA?manifest.target:WINDOWS_TARGET),BINARY=platform.binary;
  if(manifest.schema===UNIX_SCHEMA&&platform.os==='win32'||manifest.schema!==UNIX_SCHEMA&&manifest.target!=null)fail('package schema/target mismatch');
  if (manifest.preparations != null && (!preparedSchema(manifest.schema) || !Array.isArray(manifest.preparations) || manifest.preparations.length > 9)) fail('invalid manifest preparation list');
  if(manifest.data?.start!=null&&manifest.schema!==SCHEMA&&manifest.schema!==UNIX_SCHEMA)fail('start position requires package schema3');
  if (manifest.preview !== true) problems.push('manifest does not mark the package as a preview');
  if (!Array.isArray(manifest.files)||manifest.files.length<1||manifest.files.length>LIMITS.files) fail('manifest file-count budget');
  if (manifest.binary?.sourceCommit != null&&!/^[0-9a-f]{40}$/i.test(manifest.binary.sourceCommit)) fail('invalid claimed source commit');
  let total=0;
  const listed = new Map();
  for (const f of manifest.files ?? []) {
    try {
      safeRelative(f.path);
      if (!Number.isSafeInteger(f.bytes)||f.bytes<0||f.bytes>LIMITS.fileBytes||!/^([0-9a-f]{64})$/.test(f.sha256)) fail(`invalid manifest size/hash ${f.path}`);
      if (!['binary','asset','data','prepared','licence','dependency-notice','spec','launcher','readme'].includes(f.role)) fail(`invalid manifest role ${f.path}`);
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
    const actual = fileIdentity(join(root, ...f.path.split('/')));
    if (actual.bytes !== f.bytes || actual.sha256 !== f.sha256) problems.push(`hash mismatch ${f.path}`);
  }

  const has = (rel) => listed.has(rel.toLowerCase()) && presentSet.has(rel.toLowerCase());
  const shop = listed.get(SHOP_TEXTURES.path);
  if (shop && (shop.role !== 'asset' || shop.path !== SHOP_TEXTURES.path ||
      shop.bytes !== SHOP_TEXTURES.bytes || shop.sha256 !== SHOP_TEXTURES.sha256)) {
    problems.push('shop texture revision mismatch');
  }
  const read = (rel) => readRegular(join(root, ...rel.split('/')), 64 << 20);
  const noticeRows=[...listed.values()].filter(f=>f.role==='dependency-notice'||f.path.startsWith(`${NOTICES}/`));
  if (manifest.dependencyNotices != null) {
    if (!preparedSchema(manifest.schema) || manifest.dependencyNotices.directory!==NOTICES) fail('invalid dependency notice manifest directory/schema');
    const dirs=[], actualRows=walk(join(root,NOTICES),{onDirectory:r=>dirs.push(r)});
    if (actualRows.length>8195 || actualRows.reduce((n,f)=>n+f.bytes,0)>(44<<20)) fail('packaged dependency notice cap');
    const files=actualRows.map(f=>({rel:f.rel,bytes:readRegular(f.path,['notices-manifest.json','INDEX.txt','Cargo.lock'].includes(f.rel)?4<<20:1<<20)}));
    noticeDirectories(dirs,files);
    const actual=dependencyNoticesIdentity(files,platform.target);
    if (!sameJson(actual,manifest.dependencyNotices)) problems.push('dependency notice identity differs from packaged files');
    if (noticeRows.length!==files.length || noticeRows.some(f=>f.role!=='dependency-notice'||!f.path.startsWith(`${NOTICES}/`))) problems.push('dependency notice file roles/namespace differ');
    for (const gap of dependencyGaps(actual)) if (!manifest.gaps?.includes(gap)) problems.push(`missing dependency review gap: ${gap}`);
  } else if (noticeRows.length) problems.push('undeclared dependency notices');
  if (!has(BINARY)) problems.push(`missing ${BINARY}`);
  else {
    const exe = readRegular(join(root, BINARY));
    const identity=nativeBuildIdentity(exe);
    if(identity||Object.hasOwn(manifest.binary,'buildIdentity')){
      if(!sameJson(identity,manifest.binary.buildIdentity))problems.push('embedded build identity differs from supplied executable');
      if(identity?.commit&&identity.commit!==manifest.binary.sourceCommit)problems.push('source commit differs from embedded self-reported build identity');
      if(manifest.binary.version!==nativeBuildVersion(identity))problems.push('version label differs from executable build identity');
    }
    if(manifest.binary.sourceCommitVerified===true)problems.push('source commit has no reproducible-build verification');
    if (sha256(exe) !== manifest.binary?.sha256) problems.push('binary identity differs from manifest');
    const pe = platform.os==='win32'?peInfo(exe):unixBinaryInfo(exe,platform.target);
    if (pe.machine!==platform.arch) problems.push('binary architecture differs from target');
    if (manifest.binary?.bytes!==exe.length||manifest.binary.path!==BINARY) problems.push('binary metadata differs from actual file');
    if (JSON.stringify(pe)!==JSON.stringify(manifest.binary.pe)) problems.push('PE dependency report differs from actual file');
    if (manifest.binary.sourcePaths!=null&&JSON.stringify(sourcePathAudit(exe))!==JSON.stringify(manifest.binary.sourcePaths)) problems.push('binary source-path report differs');
    problems.push(...(platform.os==='win32'?importProblems(pe):unixImportProblems(pe)));
    if(platform.os!=='win32'&&process.platform!=='win32'&&(lstatSync(join(root,BINARY)).mode&0o111)===0)problems.push('binary lacks executable mode');
  }
  if (!has(RUNTIME_ASSETS)) fail(`missing ${RUNTIME_ASSETS}`);
  const spec = validateSpec(JSON.parse(read(RUNTIME_ASSETS).toString('utf8')));
  if (manifest.packager?.assetSpecSha256!=null&&manifest.packager.assetSpecSha256!==sha256(read(RUNTIME_ASSETS))) problems.push('runtime asset specification identity differs');
  const packageProfile=manifest.packageProfile??'preview';
  if(!['preview','full-city','country'].includes(packageProfile))fail('unknown package profile');
  const inputs=manifest.inputs??{};
  if(!inputs||typeof inputs!=='object'||Array.isArray(inputs)||Object.keys(inputs).some(k=>!['departures','country','stopBank'].includes(k)))fail('invalid launcher inputs');
  if(packageProfile!=='preview'){
    if(spec.profile!=='full-city'||!manifest.binary.buildIdentity?.commit||!Array.isArray(manifest.dependencyNotices?.missingLicenses)||manifest.dependencyNotices.missingLicenses.length)fail('full profile specification/build identity/notices incomplete');
    for(const rel of new Set(spec.launchers.flatMap(l=>l.groups.flatMap(g=>spec.groups[g].files)).concat(spec.publicLicenceFiles))){
      const expected=spec.assetIdentity?.[rel],actual=listed.get(`public/${rel}`.toLowerCase());
      if(!expected||!actual||expected.bytes!==actual.bytes||expected.sha256!==actual.sha256)problems.push(`full catalogue identity differs: public/${rel}`);
    }
  }
  let transportIndex=null,transportRead=null;
  if(manifest.departures){
    const d=manifest.departures;
    if(!/^public\/data\/[a-z0-9_-]+$/.test(d.directory)||inputs.departures!==d.directory||!has(`${d.directory}/index.json`))fail('departures path/identity missing');
    const raw=read(`${d.directory}/index.json`);transportIndex=JSON.parse(raw);
    if(sha256(raw)!==d.indexSha256||transportIndex.area!==d.area||transportIndex.built!==d.built)fail('departures original index identity differs');
    transportRead=rel=>has(`${d.directory}/${safeRelative(rel)}`)?read(`${d.directory}/${rel}`):null;
  }else if(inputs.departures)fail('launcher departures lack identity');
  if(packageProfile==='country'){
    const c=inputs.country;
    if(c?.archive!=='assets/country/source.pmtiles'||c?.elevation!=='assets/country/elevation')fail('country packaged paths');
    const actual=fileIdentity(join(root,c.archive));
    if(actual.bytes!==296894324||actual.sha256!=='5e816b1c3d1f05313b53ba8d426e78bcd540b019c90fce3ded2becb8121af239'||!sameJson(actual,c.archiveIdentity))fail('country archive identity differs');
    const cells=[...listed.values()].filter(f=>f.path.startsWith(`${c.elevation}/`)).sort((a,b)=>a.path < b.path ? -1 : a.path > b.path ? 1 : 0);
    const actualCoverage=cells.map(f=>elevationIdentity(f.path.slice(c.elevation.length+1),read(f.path)));
    if(!cells.length||!sameJson(actualCoverage,c.coverage))fail('country local elevation coverage differs');
  }else if(inputs.country)fail('country inputs need the country profile');
  if(inputs.stopBank){
    if(inputs.stopBank!=='assets/native/stop-bank-v2'||manifest.stopBank?.directory!==inputs.stopBank)fail('stop bank packaged path');
    const dataDir=manifest.data?.directory;
    if(!/^public\/data\/[a-z0-9_-]+$/.test(dataDir))fail('stop bank map path');
    const currentIndex=JSON.parse(read(`${dataDir}/index.json`));
    const actual=stopInput(join(root,inputs.stopBank),currentIndex,read(`${dataDir}/buses.json`),join(root,'not-an-output'));
    if(packageProfile!=='preview'&&currentIndex.area==='praha')requireFullStopMetadata(actual.identity.metadata.sha256);
    if(!sameJson(actual.identity,manifest.stopBank))fail('stop bank packaged identity differs');
  }else if(manifest.stopBank)fail('stop bank identity lacks launcher input');
  if(packageProfile!=='preview'&&manifest.data?.area==='praha'&&!inputs.stopBank)fail('full Praha profile lacks complete stop bank');
  if (!has('README-PREVIEW.txt')) problems.push('missing README-PREVIEW.txt');
  const preparations = manifest.preparations ?? [];
  const included = new Set();
  for (const p of preparations) {
    const declared = Object.hasOwn(spec.preparations ?? {}, p?.name) ? spec.preparations[p.name] : null;
    if (!declared || declared.kind !== p.kind || declared.target !== p.target || PREPARATION_KINDS[p.kind].flag !== p.flag || included.has(p.name)) fail(`undeclared or duplicate packaged preparation ${p?.name}`);
    included.add(p.name);
  }
  requireTransitPreparations(spec,included);
  if(packageProfile!=='preview')for(const name of spec.requiredPreparations??[])if(!included.has(name))fail(`full profile lacks preparation ${name}`);
  if(packageProfile!=='preview'&&preparations.some(p=>p.kind==='tram-service'&&p.format!=='sop-tram-service-v2'))fail('full profile has a legacy incomplete tram route bank');
  if (preparations.some(p=>p.kind==='formed-sedan') && !preparations.some(p=>p.kind==='near-traffic')) fail('formed Sedan preparation requires near traffic');
  if (preparations.some(p=>p.kind==='formed-coupe') && !preparations.some(p=>p.kind==='near-traffic')) fail('formed Coupe preparation requires near traffic');
  if (preparations.some(p=>p.kind==='formed-coupe') && !manifest.gaps?.includes(COUPE_GAP)) fail('missing formed Coupe runtime qualification gap');
  if (!sameJson(packageLaunchers(spec,included,platform.target), manifest.launchers)) problems.push('launcher metadata differs from runtime spec');
  // Every prepared file lies under exactly one packaged preparation target.
  const preparedListed = [...listed.values()].filter((f) => f.role === 'prepared');
  for (const f of preparedListed) {
    if (!preparations.some((p) => f.path === p.target || f.path.startsWith(`${p.target}/`))) problems.push(`prepared file outside declared targets ${f.path}`);
  }
  const dataDir = manifest.data?.directory ?? '';
  const area = dataDir.split('/').pop();
  if (!/^public\/data\/[a-z0-9_-]+$/.test(dataDir)) problems.push(`bad data directory ${dataDir}`);
  else {
    const indexRel = `${dataDir}/index.json`;
    if (!has(indexRel)) problems.push(`missing ${indexRel}`);
    else {
      const indexBytes = read(indexRel);
      if(manifest.data.start!=null){
        const checked=launchStart(JSON.parse(indexBytes),manifest.data.start.at);
        if(!sameJson(checked,manifest.data.start))fail('start tile/coordinates differ from indexed map');
      }
      if (sha256(indexBytes) !== manifest.data.indexSha256) problems.push('map index identity differs from manifest');
      const index = JSON.parse(indexBytes.toString('utf8'));
      // Re-derive each preparation's identity from the packaged files themselves.
      const readData = (rel) => (has(`${dataDir}/${rel}`) ? read(`${dataDir}/${rel}`) : null);
      for (const p of preparations) {
        try {
          const files = preparedListed.filter((f) => f.path === p.target || f.path.startsWith(`${p.target}/`))
            .map((f) => ({ rel: f.path === p.target ? '' : f.path.slice(p.target.length + 1), bytes: readRegular(join(root, ...f.path.split('/'))) }));
          const cars = p.kind !== 'facade-tiles' && has('public/cars.glb') ? readRegular(join(root, 'public', 'cars.glb')) : Buffer.alloc(0);
          const readPublic = (rel) => has(`public/${rel}`) ? readRegular(join(root,'public',rel),4<<20) : null;
          const actual = { ...preparationIdentity(p.name, p.kind, files, p.kind==='bus-service'?(transportIndex??index):index, p.kind==='bus-service'?(transportRead??readData):readData, cars,readPublic), target: p.target, flag: p.flag };
          if (!sameJson(actual, p)) problems.push(`preparation ${p.name} identity differs from manifest`);
          for (const g of spec.preparations[p.name].groups) for (const f of spec.groups[g].files) if (!has(`public/${f}`)) problems.push(`preparation ${p.name} needs public/${f} (${g})`);
        } catch (e) {
          if (!(e instanceof PackageError)) throw e;
          problems.push(`preparation ${p.name}: ${e.message}`);
        }
      }
      if (index.area!==manifest.data.area||index.format!==manifest.data.format||index.built!==manifest.data.built||index.tiles.length!==manifest.data.tiles) problems.push('map metadata differs from actual index');
      const dataFiles=[...listed.values()].filter(f=>f.role==='data');
      if (dataFiles.some(f=>!f.path.startsWith(`${dataDir}/`))||dataFiles.length!==manifest.data.files||dataFiles.reduce((n,f)=>n+f.bytes,0)!==manifest.data.bytes) problems.push('map file totals differ from manifest');
      const tile = surveyReader(rel=>has(dataDir+'/'+rel)?read(dataDir+'/'+rel):null);
      for (const rel of [...spec.dataRequired.files, ...dataClosure(index, tile)]) if (!has(`${dataDir}/${rel}`)) problems.push(`missing map file ${dataDir}/${rel}`);
    }
  }
  for (const l of spec.licenceFiles) if (!has(l.to)) problems.push(`missing licence ${l.to}`);
  for (const rel of spec.publicLicenceFiles) if (!has(`public/${rel}`)) problems.push(`missing licence public/${rel}`);
  for (const original of spec.launchers) {
    const l={...original,file:launcherFile(original.file,platform.target)};
    if (!has(l.file)) {
      problems.push(`missing launcher ${l.file}`);
      continue;
    }
    if(platform.os!=='win32'&&process.platform!=='win32'&&(lstatSync(join(root,l.file)).mode&0o111)===0)problems.push('launcher lacks executable mode');
    // Offered flags must match the shipped launcher text and have every asset group.
    if (read(l.file).toString('utf8') !== platformLauncher(l, area, launcherPrepared(spec, l, included),manifest.data.start?.at??null,inputs,platform.target)) problems.push(`launcher ${l.file} differs from its declared arguments`);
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
    ...(Object.hasOwn(manifest.binary,'buildIdentity')?{binaryBuildIdentity:manifest.binary.buildIdentity}:{}),
    data: { area: manifest.data.area, built: manifest.data.built, tiles: manifest.data.tiles, indexSha256: manifest.data.indexSha256 },
    launchers: spec.launchers.map((l) => launcherFile(l.file,platform.target)),
    target:platform.target,
    preparations: preparations.map((p) => ({ name: p.name, target: p.target, ...(p.tiles ? { tiles: p.tiles.map((t) => t.tile) } : { sha256: p.sha256 }) })),
    ...(manifest.dependencyNotices ? {dependencyNotices:manifest.dependencyNotices} : {}),
    ...(platform.os==='win32'?{stringDllNames:manifest.binary.pe.stringDllNames}:{systemDependencies:manifest.binary.pe.needed}),
    gaps: manifest.gaps,
  };
}

// --------------------------------------------------------------------- CLI

function parse(argv) {
  const [command, ...rest] = argv;
  const opts = { _: [] };
  const flags = { '--binary': 'binary', '--public': 'public', '--data': 'data', '--out': 'out', '--repo': 'repo', '--spec': 'spec', '--source-commit': 'sourceCommit',
    '--shop-textures': 'shopTextures',
    '--facade-cache': 'facadeCache', '--near-traffic-cache': 'nearTrafficCache', '--formed-sedan-cache': 'formedSedanCache', '--formed-coupe-cache':'formedCoupeCache', '--tram-model-cache':'tramModelCache', '--funicular-model-cache':'funicularModelCache', '--ferry-model-cache':'ferryModelCache', '--boat-model-cache':'boatModelCache', '--bus-model-cache':'busModelCache', '--dependency-notices':'dependencyNotices',
    '--target':'target','--profile':'profile','--departures':'departures','--countryside-archive':'countrysideArchive','--countryside-elevation':'countrysideElevation','--stop-bank-cache':'stopBankCache' };
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (a === '--zip') opts.zip = true;
    else if (a.startsWith('--start=')) { if(opts.start!=null)fail('duplicate --start');opts.start=a.slice('--start='.length);if(!opts.start)fail('--start needs a value'); }
    else if (a.startsWith('--dependency-notices=')) { opts.dependencyNotices=a.slice('--dependency-notices='.length); if(!opts.dependencyNotices)fail('--dependency-notices needs a value'); }
    else if (a.startsWith('--formed-coupe-cache=')) { opts.formedCoupeCache=a.slice('--formed-coupe-cache='.length); if(!opts.formedCoupeCache)fail('--formed-coupe-cache needs a value'); }
    else if (a === '--strict-source-paths') opts.strictSourcePaths = true;
    else if (a === '--dry-run') opts.dryRun = true;
    else if (flags[a]) {
      if (i + 1 >= rest.length) fail(`${a} needs a value`);
      opts[flags[a]] = rest[++i];
    } else if (a.startsWith('--')) fail(`unknown option ${a}`);
    else opts._.push(a);
  }
  return { command, opts };
}

export async function packageCli(argv) {
  try {
    const { command, opts } = parse(argv);
    let result;
    if (command === 'build') result = build(opts);
    else if (command === 'verify') result = verify(opts._[0] ?? fail('verify <package dir>'));
    else if (command === 'source') {
      const {sourceCompanion} = await import('./rust-native-source.mjs');
      result = await sourceCompanion(opts, {verifyPackage:verify, safeRelative});
    }
    else if (command === 'archive') result = await archive(opts._[0] ?? fail('archive <package dir>'));
    else if (command === 'extract') result = await extractArchive(opts._[0] ?? fail('extract <tar.gz> --out <fresh dir>'),opts.out ?? fail('extract requires --out'));
    else if (command === 'imports') result = (opts.target&&opts.target!==WINDOWS_TARGET?bytes=>unixBinaryInfo(bytes,opts.target):peInfo)(readRegular(realInput(opts._[0] ?? fail('imports <binary>'), 'binary')));
    else fail('usage: rust-package-windows.mjs build|verify|source|archive|extract|imports (see docs/rust-windows-portable.md)');
    console.log(JSON.stringify(result, null, 2));
  } catch (e) {
    console.error(e instanceof PackageError ? `rust-package-windows: ${e.message}` : e);
    process.exit(1);
  }
}
const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) await packageCli(process.argv.slice(2));

function unixGaps(platform){return [
  'System shared libraries, GPU drivers, audio devices and optional dlopen dependencies are not redistributed or qualified by this byte inspector.',
  ...(platform.os==='darwin'?['Unsigned/unnotarized folder preview; Apple SDK, signing, notarization, quarantine and actual minimum-OS/device gates remain open.']:['ELF baseline/glibc symbol versions, display server, ALSA/libudev and clean-machine device gates remain open.']),
  'Export dialogs, clipboard and optional speech require desktop helpers and real-device verification. See docs/rust-native-unix-readiness.md in the project source.'
];}
function unixReadme(platform,dependency){return ['Streets of Prague Native '+platform.target+' PREVIEW','',
  'Not a release or a tested platform/device package. Extract the whole folder somewhere writable.',
  'Run ./'+launcherFile('play.cmd',platform.target)+' from a terminal. The executable and launchers must retain executable permissions.',
  'Saves/settings/logs use ./profile on first run; no existing user profile is included.',
  'All declared map, assets, prepared banks and notices are shared with the Windows input validator.',
  ...unixGaps(platform),...(dependency?dependencyGaps(dependency.identity):['Complete target-specific dependency notices remain required for a full profile.']),
  'Use --mute for silent playback. Do not remove platform security controls to qualify this preview.',''].join('\n');}

#!/usr/bin/env node
// Offline inventory, not a licence/compliance decision or a binary-link inventory.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, lstatSync, mkdirSync, opendirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseFeatureSelection, confirmFeatureSelection } from './cargo-feature-selection.mjs';
import {authenticatedNaga,NAGA,NAGA_EVIDENCE,NAGA_DIAGNOSTIC} from './rust-vendored-naga.mjs';
import {collectSupplements,SUPPLEMENT_DIAGNOSTIC,SUPPLEMENT_GAP} from './rust-upstream-notices.mjs';

export const TARGET = 'x86_64-pc-windows-gnullvm';
import {nativePlatform,WINDOWS_TARGET} from './rust-native-platforms.mjs';
const REGISTRY = 'registry+https://github.com/rust-lang/crates.io-index';
export const LIMITS = Object.freeze({ metadata: 32 << 20, lock: 4 << 20, packages: 1024,
  edges: 32768, entries: 32768, totalEntries: 262144, depth: 16,
  files: 8192, file: 1 << 20, bytes: 32 << 20 });
const LEGAL = /^(?:licen[cs]e|unlicen[cs]e|copying|notice|copyright|authors)(?:$|[-_. ])/i;
const LEGAL_DIR = /^(?:licen[cs]es?|legal|copying|notices?)$/i;
const SAFE = /^[a-zA-Z0-9][a-zA-Z0-9._+-]{0,127}$/;
const HASH = /^[a-f0-9]{64}$/;
const PRIVATE_PATH = /(?<![a-z0-9])(?:[a-z]:[\\/]|\\\\)|(?:\/(?:home|Users)\/[^\s/]+\/)|(?:file:\/\/\/)/i;
const PRIVATE_FILE = /(?:^|\/)(?:\.env(?:\..*)?|\.ssh|\.aws|\.cargo|credentials?(?:\..*)?|secrets?(?:\..*)?|profiles?|caches?)(?:\/|$)/i;
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const check = (condition, message) => { if (!condition) throw new Error(message); };
const inside = (root, path) => { const r = relative(root, path); return r === '' || (!isAbsolute(r) && r !== '..' && !r.startsWith(`..${sep}`)); };
const publicText = text => typeof text === 'string' && text.length <= 2048
  && !/[\x00-\x1f\x7f]|(?:[a-z]:[\\/])|(?:file:\/\/)|(?:\\\\)/i.test(text);

function regular(path, cap) {
  const stat = lstatSync(path);
  check(!stat.isSymbolicLink() && stat.isFile() && stat.size <= cap, 'Input is not a bounded regular file');
  const bytes = readFileSync(path);
  check(bytes.length === stat.size && bytes.length <= cap, 'Input changed or exceeds byte cap');
  return bytes;
}

// Only the generated Cargo.lock package scalar fields are needed. Do not copy
// the lock file or export source URLs: other registries may contain credentials.
export function lockChecksums(bytes) {
  check(bytes.length <= LIMITS.lock, 'Cargo.lock byte cap');
  const result = new Map();
  for (const section of bytes.toString('utf8').split(/^\[\[package\]\]\s*$/m).slice(1)) {
    const field = name => section.match(new RegExp(`^${name} = "([^"\\r\\n]*)"$`, 'm'))?.[1];
    const name = field('name'), version = field('version'), source = field('source'), checksum = field('checksum');
    if (source !== REGISTRY) continue;
    check(SAFE.test(name) && SAFE.test(version) && HASH.test(checksum), 'Invalid locked registry identity');
    const key = `${name}@${version}`;
    check(!result.has(key), 'Duplicate locked registry identity');
    result.set(key, checksum);
  }
  return result;
}

// Metadata is already target-filtered by Cargo. Preserve build/proc-macro context
// through normal edges; dev-only edges are deliberately not followed.
export function closure(metadata) {
  check(metadata.packages?.length <= LIMITS.packages && metadata.resolve?.nodes?.length <= LIMITS.packages, 'Metadata package cap');
  const packages = new Map(metadata.packages.map(p => [p.id, p]));
  const nodes = new Map(metadata.resolve.nodes.map(n => [n.id, n]));
  const roots = metadata.packages.filter(p => p.name === 'sop-native' && metadata.workspace_members.includes(p.id));
  check(roots.length === 1, 'Expected one workspace sop-native root');
  let edges = 0;
  for (const node of nodes.values()) {
    check(Array.isArray(node.deps), 'Missing resolved dependency edges');
    edges += node.deps.length;
    check(edges <= LIMITS.edges, 'Metadata edge cap');
  }
  const roles = new Map(), pending = [[roots[0].id, 'runtime']];
  while (pending.length) {
    const [id, requested] = pending.pop();
    const pkg = packages.get(id), node = nodes.get(id);
    check(pkg && node, 'Missing dependency node');
    const role = pkg.targets.some(t => t.kind.includes('proc-macro')) ? 'build' : requested;
    if (!roles.has(id)) roles.set(id, new Set());
    if (roles.get(id).has(role)) continue;
    roles.get(id).add(role);
    for (const dep of node.deps) for (const kind of dep.dep_kinds) {
      check(kind.kind === null || kind.kind === 'build' || kind.kind === 'dev', 'Unknown dependency kind');
      if (kind.kind !== 'dev') pending.push([dep.pkg, kind.kind === 'build' ? 'build' : role]);
    }
  }
  return [...roles].map(([id, roles]) => ({ pkg: packages.get(id), roles: [...roles].sort() }))
    .sort((a, b) => `${a.pkg.name}@${a.pkg.version}`.localeCompare(`${b.pkg.name}@${b.pkg.version}`, 'en'));
}

function legalFiles(pkg, meter) {
  // Resolve the explicit Cargo cache root once: .local-rust itself can be an
  // authorized junction. Links below the individual crate root are never followed.
  const root = realpathSync(dirname(pkg.manifest_path)), found = new Set();
  let entries = 0;
  const visit = (dir, depth, all) => {
    check(depth <= LIMITS.depth, 'Legal directory depth cap');
    const handle = opendirSync(dir);
    try { for (;;) {
      const entry = handle.readSync(); if (!entry) break;
      check(++entries <= LIMITS.entries && ++meter.entries <= LIMITS.totalEntries, 'Crate legal scan entry cap');
      const selected = all || LEGAL.test(entry.name) || LEGAL_DIR.test(entry.name);
      check(!/[<>:"|?*\x00-\x1f]/.test(entry.name) && !/[. ]$/.test(entry.name)
        && !/^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(entry.name), 'Unsafe legal filename');
      const path = join(dir, entry.name), stat = lstatSync(path);
      check(!stat.isSymbolicLink(), 'Legal file/directory link refused');
      if (stat.isDirectory()) visit(path, depth + 1, all || LEGAL_DIR.test(entry.name));
      else if (selected) { check(stat.isFile(), 'Nonregular legal input'); found.add(path); }
    } } finally { handle.closeSync(); }
  };
  visit(root, 0, false);
  if (pkg.license_file) {
    const declared = resolve(root, pkg.license_file);
    check(inside(root, declared), 'Declared licence escapes crate');
    let path = root;
    for (const part of relative(root, declared).split(sep)) {
      path = join(path, part);
      check(!lstatSync(path).isSymbolicLink(), 'Declared licence link refused');
    }
    found.add(declared);
  }
  return [...found].sort().map(path => ({ path, relative: relative(root, path).split(sep).join('/') }));
}

const GAPS = [
  'Inventory only: declared licence expressions are not interpreted or certified.',
  'Cargo metadata uses workspace feature resolution; the reachable normal/build closure is conservative, not proof of linked binary contents.',
  'Cached notice bytes are hashed here; Cargo.lock checksums identify published archives but do not authenticate each extracted notice file.',
  'Missing text requires review. A licence expression or download URL is not replacement licence text.',
  'Project AGPL obligations, corresponding source and build/install information are separate release work; source archives are not included.',
  'Keep existing project, asset, audio/DSP, Chromium, Skia, V8 and Three notices. This bundle neither replaces nor audits those inputs.',
  'Compiler, Rust sysroot, linker/runtime redistributables and PE/system-DLL dependency qualification remain separate.',
];

export const collectionCommand = (selection,target=TARGET) => 'cargo metadata --format-version 1 --locked --offline --filter-platform '
  + nativePlatform(target).target + (selection ? selection.cargoArgs.map(a => ` ${a}`).join('') : '');

// Revalidate the public proof at package import without exporting private Cargo
// metadata paths. Actual metadata confirmation happens below before collection.
export function checkedFeatureProof(proof) {
  const keys=(v,k)=>check(v && typeof v==='object' && !Array.isArray(v)
    && Object.keys(v).sort().join('|')===k.sort().join('|'),'Feature proof fields differ');
  keys(proof,['package','selection','activatedFeatures']);
  keys(proof.package,['name','version']);
  check(proof.package.name==='sop-native' && typeof proof.package.version==='string'
    && /^[0-9A-Za-z.+-]{1,64}$/.test(proof.package.version),'Feature proof package differs');
  const s=proof.selection;keys(s,['package','features','noDefaultFeatures','allFeatures','cargoArgs']);
  check(Array.isArray(s.features)&&s.features.length<=16&&typeof s.noDefaultFeatures==='boolean'
    &&typeof s.allFeatures==='boolean','Invalid feature proof selection');
  const parsed=parseFeatureSelection([...(s.features.length?[`--features=${s.features.join(',')}`]:[]),
    ...(s.noDefaultFeatures?['--no-default-features']:[]),...(s.allFeatures?['--all-features']:[])],'sop-native');
  check(JSON.stringify(parsed)===JSON.stringify(s),'Feature proof selection differs');
  const a=proof.activatedFeatures;
  check(Array.isArray(a)&&a.length<=256&&a.every(n=>typeof n==='string'&&/^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/.test(n))
    &&JSON.stringify([...new Set(a)].sort())===JSON.stringify(a),'Invalid activated features');
  check(s.features.every(n=>a.includes(n)),'Requested feature absent from proof');
  return parsed;
}

export function planNotices(metadataBytes, lockBytes, workspaceRoot, selection = null, supplementRoot = workspaceRoot, target = TARGET) {
  nativePlatform(target);
  check(metadataBytes.length <= LIMITS.metadata, 'Metadata byte cap');
  const metadata = JSON.parse(metadataBytes.toString('utf8').replace(/^\uFEFF/, ''));
  const featureProof=selection ? confirmFeatureSelection(metadata,'sop-native',selection) : null;
  if(featureProof)checkedFeatureProof(featureProof);
  const checksums = lockChecksums(lockBytes), workspace = new Set(metadata.workspace_members);
  const resolved=closure(metadata);
  const supplements=collectSupplements(resolved.map(r=>r.pkg),checksums,workspaceRoot,supplementRoot);
  const files = [], crates = [], local = [], destinations = new Set();
  const sourceRoots = [realpathSync(workspaceRoot),realpathSync(supplementRoot)];
  let total = 0;
  const meter = { entries: 0 };
  for (const { pkg, roles } of resolved) {
    check(SAFE.test(pkg.name) && SAFE.test(pkg.version), 'Unsafe crate identity');
    const identity = `${pkg.name}@${pkg.version}`;
    check(pkg.license === null || publicText(pkg.license), 'Unsafe declared licence text');
    let vendor=null;
    if(pkg.source===null&&(!workspace.has(pkg.id)||pkg.name===NAGA.name))vendor=authenticatedNaga(pkg,workspaceRoot,lockBytes,meter);
    if (pkg.source === null && !vendor) {
      check(workspace.has(pkg.id) && inside(realpathSync(workspaceRoot), realpathSync(pkg.manifest_path)), 'Nonworkspace local dependency refused');
      local.push({ name: pkg.name, version: pkg.version, roles, declared_license: pkg.license });
      continue;
    }
    check(vendor || pkg.source === REGISTRY, 'Only the public crates.io registry is supported');
    sourceRoots.push(realpathSync(dirname(pkg.manifest_path)));
    const checksum = checksums.get(identity);
    check(vendor || checksum, 'Resolved registry package absent from Cargo.lock');
    const texts = [];
    for (const source of legalFiles(pkg, meter)) {
      check(!PRIVATE_FILE.test(source.relative), 'Private/configuration notice path refused');
      const bytes = regular(source.path, LIMITS.file);
      check(!PRIVATE_PATH.test(bytes.toString('utf8')), 'Private source path in notice text; review without rewriting it');
      total += bytes.length;
      check(total <= LIMITS.bytes && files.length < LIMITS.files, 'Aggregate notice file/byte cap');
      const destination = `crates/${pkg.name}-${pkg.version}/${source.relative}`;
      check(!destinations.has(destination.toLowerCase()), 'Case-insensitive notice output collision');
      destinations.add(destination.toLowerCase());
      const record = { path: destination, bytes: bytes.length, sha256: sha(bytes) };
      files.push({ ...record, data: bytes }); texts.push(record);
    }
    const evidence=[];
    if(vendor)for(const path of NAGA_EVIDENCE){
      const bytes=vendor.evidence.get(path);total+=bytes.length;
      check(total<=LIMITS.bytes&&files.length<LIMITS.files,'Aggregate notice file/byte cap');
      check(!PRIVATE_PATH.test(bytes.toString('utf8')),'Private source path in vendored evidence');
      const destination='crates/naga-30.0.2/'+path;
      check(!destinations.has(destination.toLowerCase()),'Case-insensitive notice output collision');
      destinations.add(destination.toLowerCase());
      const record={path:destination,bytes:bytes.length,sha256:sha(bytes)};
      files.push({...record,data:bytes});evidence.push(record);
    }
    const supplement=supplements.byPackage.get(identity);
    crates.push({ name: pkg.name, version: pkg.version, roles, declared_license: pkg.license,
      source: vendor?'vendored':'crates.io', archive_url: `https://crates.io/api/v1/crates/${pkg.name}/${pkg.version}/download`,
      lock_checksum_sha256: vendor?null:checksum, texts,
      ...(vendor?{provenance:{...vendor.provenance,evidence}}:{}),
      ...(supplement?{upstream_supplement:supplement}:{}),
      diagnostics: [...(!texts.length ? ['No selected licence/notice text found in installed crate'] : []),
        ...(!pkg.license ? ['No declared licence expression'] : []),...(vendor?[NAGA_DIAGNOSTIC]:[]),...(!texts.length&&supplement?[SUPPLEMENT_DIAGNOSTIC]:[])] });
  }
  const upstream=supplements.rows.map(s=>({id:s.id,repository:s.proof.repository,commit:s.proof.commit,
    files:s.files.map(f=>{
      total+=f.data.length;check(total<=LIMITS.bytes&&files.length<LIMITS.files,'Aggregate notice file/byte cap');
      check(!PRIVATE_PATH.test(f.data.toString('utf8')),'Private source path in upstream evidence');
      const path=`upstream/${s.id}/${f.relative}`;check(!destinations.has(path.toLowerCase()),'Case-insensitive notice output collision');destinations.add(path.toLowerCase());
      const record={path,bytes:f.data.length,sha256:sha(f.data)};files.push({...record,data:f.data});return record;
    })}));
  const vendored=crates.filter(c=>c.source==='vendored').length;
  const gaps=[...GAPS.map(g=>target===TARGET?g:g.replace('PE/system-DLL','ELF/Mach-O/system-library')),...(vendored?['Pinned vendored Naga evidence is included; full source-archive and exact linked-content review remain separate.']:[]),...(upstream.length?[SUPPLEMENT_GAP]:[])];
  const installedMissing=crates.filter(c=>!c.texts.length).map(c=>`${c.name}@${c.version}`);
  const manifest = { schema: target!==WINDOWS_TARGET?'sop-native-dependency-notices/5':upstream.length?'sop-windows-dependency-notices/4':vendored?'sop-windows-dependency-notices/3':featureProof ? 'sop-windows-dependency-notices/2' : 'sop-windows-dependency-notices/1', target, root_package: 'sop-native',
    collection: collectionCommand(featureProof?.selection,target),
    ...(featureProof ? {feature_proof:featureProof} : {}),
    cargo_lock_sha256: sha(lockBytes), metadata_sha256: sha(metadataBytes),
    third_party_crates: crates, workspace_packages: local,
    missing_licenses: crates.filter(c => !c.texts.length&&!c.upstream_supplement).map(c => `${c.name}@${c.version}`),
    ...(upstream.length||target!==WINDOWS_TARGET?{missing_installed_texts:installedMissing,upstream_supplements:upstream}:{}),
    totals: { registry_crates: crates.length-vendored,...(vendored||upstream.length||target!==WINDOWS_TARGET?{vendored_crates:vendored}:{}), workspace_packages: local.length, scanned_entries: meter.entries, copied_files: files.length, copied_bytes: total },
    release_gaps: gaps };
  const index=renderNoticeIndex(manifest);
  return { manifest, files, index, sourceRoots };
}

export function renderNoticeIndex(m){
  return [m.target===TARGET?'Windows native dependency notice inventory':'Native host dependency notice inventory','',`Target: ${m.target}`,'',...m.release_gaps.map(g=>`- ${g}`),'',
    ...m.third_party_crates.flatMap(c=>[`${c.name} ${c.version} [${c.roles.join(', ')}]`,`Declared: ${c.declared_license??'(missing)'}`,c.archive_url,
      ...(c.source==='vendored'?[`Vendored: ${c.provenance.vendor_path}; upstream archive SHA256 ${c.provenance.upstream_archive_sha256}`]:[]),
      ...(c.upstream_supplement?[`Pinned upstream supplement: upstream/${c.upstream_supplement}/PROVENANCE.json (installed text remains separately reported)`]:[]),
      ...c.texts.map(t=>`  ${t.path}`),...(c.provenance?.evidence??[]).map(t=>`  Evidence: ${t.path}`),
      ...c.diagnostics.map(d=>`  REVIEW: ${d}`),'']),
    ...(m.upstream_supplements??[]).flatMap(s=>[`Upstream supplement ${s.id}`,s.repository,`Commit: ${s.commit}`,...s.files.map(f=>`  ${f.path}`),''])].join('\n');
}

export function writeNotices(plan, output) {
  output = resolve(output);
  check(!existsSync(output), 'Output already exists; choose a fresh directory');
  check(existsSync(dirname(output)) && lstatSync(dirname(output)).isDirectory()
    && !lstatSync(dirname(output)).isSymbolicLink(), 'Output parent must be an existing real directory');
  const canonicalOutput = join(realpathSync(dirname(output)), output.slice(dirname(output).length + 1));
  for (const root of plan.sourceRoots) check(!inside(root, canonicalOutput)
    && !inside(canonicalOutput, root), 'Output overlaps a source input');
  // All source reading and admission has completed. No deletes or replacements.
  mkdirSync(output);
  for (const file of plan.files) {
    const target = join(output, file.path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, file.data, { flag: 'wx' });
  }
  writeFileSync(join(output, 'notices-manifest.json'), JSON.stringify(plan.manifest, null, 2) + '\n', { flag: 'wx' });
  writeFileSync(join(output, 'INDEX.txt'), plan.index + '\n', { flag: 'wx' });
  return plan.manifest.totals;
}

export function collectMetadata(repo, selection = null, target = TARGET) {
  const platform=nativePlatform(target);
  if(target!==TARGET){
    check(process.platform===platform.os && process.arch===platform.arch,'Notice collection requires the actual selected host/architecture');
    return execFileSync('cargo',['metadata','--format-version','1','--locked','--offline','--filter-platform',target,...(selection?.cargoArgs??[])],{cwd:join(repo,'rust'),timeout:60000,maxBuffer:LIMITS.metadata,stdio:['ignore','pipe','pipe']});
  }
  check(process.platform === 'win32', 'This audited collection profile requires a Windows build host');
  return execFileSync('pwsh.exe', ['-NoProfile', '-NonInteractive', '-File', join(repo, 'scripts', 'rust.ps1'),
    'metadata', '--format-version', '1', '--locked', '--offline', '--filter-platform', TARGET,...(selection?.cargoArgs??[])],
  { cwd: repo, windowsHide: true, timeout: 60000, maxBuffer: LIMITS.metadata, stdio: ['ignore', 'pipe', 'pipe'] });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    check(process.argv.length >= 4 && process.argv[2] === '--out', 'Usage: node scripts/rust-windows-notices.mjs --out NEW_DIRECTORY [--features=A,B] [--no-default-features | --all-features]');
    const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
    const args=process.argv.slice(4);let target=TARGET;const at=args.indexOf('--target');if(at>=0){check(args[at+1]&&args.lastIndexOf('--target')===at,'One complete --target required');target=nativePlatform(args[at+1]).target;args.splice(at,2);}
    const selection=args.length ? parseFeatureSelection(args,'sop-native') : null;
    const metadata = collectMetadata(repo,selection,target), lock = regular(join(repo, 'rust', 'Cargo.lock'), LIMITS.lock);
    const plan = planNotices(metadata, lock, join(repo, 'rust'),selection,join(repo,'rust'),target);
    console.log(JSON.stringify(writeNotices(plan, process.argv[3])));
    if (plan.manifest.missing_licenses.length) console.log(`REVIEW: ${plan.manifest.missing_licenses.length} crates have no selected text; see notices-manifest.json`);
  } catch (error) {
    // Native/cache paths, resolver diagnostics and credentials never enter the
    // generated artifact. The local console is intentionally not a package input.
    console.error(`Notices refused: ${error.message}`); process.exitCode = 1;
  }
}

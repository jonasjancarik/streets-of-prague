// Assemble an offline development build; build sop-native --release first.
import {copyFileSync,readFileSync,writeFileSync,mkdirSync,readdirSync,statSync,existsSync} from 'node:fs';
import {resolve,join,dirname,relative} from 'node:path';
import {createHash} from 'node:crypto';
const root=resolve(import.meta.dirname,'..');
const out=resolve(root,'docs/evidence/rust-stage2/package');
const binary=join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native');
if(!existsSync(binary))throw Error('Build the release executable first: scripts/rust.ps1 build -p sop-native --release --locked');
mkdirSync(out,{recursive:true});
const hashes={};
function copy(source,target){const from=resolve(root,source),to=join(out,target);mkdirSync(dirname(to),{recursive:true});copyFileSync(from,to);hashes[target]=createHash('sha256').update(readFileSync(from)).digest('hex');}
copy(relative(root,binary),process.platform==='win32'?'sop-native.exe':'sop-native');
const map='public/data/ujezd_now',index=JSON.parse(readFileSync(join(root,map,'index.json')));
copy(`${map}/index.json`,'data/index.json');
for(const [i,j]of index.tiles)for(const suffix of ['json',`height.bin${index.gzip?'.gz':''}`,`ipr.bin${index.gzip?'.gz':''}`]){
 const file=`tiles/${i}_${j}.${suffix}`;
 if(existsSync(join(root,map,file)))copy(`${map}/${file}`,`data/${file}`);
}
for(const file of ['figures.glb','cars.glb'])copy(`public/${file}`,`assets/${file}`);
for(const file of ['engine-idle.wav','engine-mid.wav','roll.wav','squeal.wav','footfalls.wav','crash-car-2.m4a'])copy(`public/audio/${file}`,`assets/audio/${file}`);
for(const [source,target]of [['LICENSE','LICENSE'],['README.md','CREDITS.md'],['public/audio/SOURCES.md','assets/audio/SOURCES.md'],['assets/SOURCES.md','assets/SOURCES.md'],['public/rocketbox/LICENSE.md','assets/rocketbox-LICENSE.md'],['docs/rust-stage2.md','DEVELOPMENT.md']])copy(source,target);
copy('docs/rust-audio-notices.txt','docs/rust-audio-notices.txt');
writeFileSync(join(out,'Run.cmd'),'@echo off\r\ncd /d "%~dp0"\r\nsop-native.exe --data data --assets assets %*\r\n');
writeFileSync(join(out,'Run.ps1'),'& (Join-Path $PSScriptRoot "sop-native.exe") --data (Join-Path $PSScriptRoot "data") --assets (Join-Path $PSScriptRoot "assets") @args\r\n');
writeFileSync(join(out,'README.txt'),`Streets of Prague — native Stage 2 development build\n\nWindows x64: extract the whole folder, then double-click Run.cmd.\nNo Rust, Node, server or network is needed to play. A Vulkan or D3D12 GPU is required.\n\nW/S or up/down: walk or accelerate/brake/reverse. A/D: turn. Shift: run.\nSpace: handbrake. E: enter/exit the nearby stopped car. P: pause. R: reset.\nRight mouse: orbit. C: centre camera. 1: third person. 2: overhead. 3: eye diagnostic.\nEsc: close. --mute disables sound; --width 1920 --height 1080 selects 1080p.\nWalk forward a little to approach the car before pressing E.\n\nMove data/ or assets/ independently by passing --data <folder> --assets <folder>\nto sop-native.exe (or replace those paths in the launcher).\nThis is a preloaded ground-level slice: stay within the marked boundary.\nTraffic, jobs, detailed facades, bridge/terrace traversal and full audio are later stages.\nPhysical is the only car handling mode. See DEVELOPMENT.md for limits and evidence.\n\nSource, data and sound attribution: CREDITS.md, assets/SOURCES.md and assets/audio/SOURCES.md.\nDependency notices and source locations: third-party/INDEX.md.\n`);
// Include notices for the conservative transitive native dependency set, including
// platform alternatives. Cargo metadata is read locally; this does not fetch crates.
const metadataPath=resolve(root,process.argv.find(a=>a.startsWith('--metadata='))?.slice(11)||'docs/evidence/rust-stage2-metadata.json');
if(!existsSync(metadataPath))throw Error('Write cargo metadata --format-version 1 --locked to '+metadataPath+' first (see docs/rust-stage2.md)');
const metadata=JSON.parse(readFileSync(metadataPath,'utf8').replace(/^\uFEFF/,''));
const nodes=new Map(metadata.resolve.nodes.map(n=>[n.id,n]));const packages=new Map(metadata.packages.map(p=>[p.id,p]));
const ids=new Set();function visit(id){if(ids.has(id))return;ids.add(id);for(const d of nodes.get(id)?.deps??[])visit(d.pkg);}visit(metadata.packages.find(p=>p.name==='sop-native').id);
const notices=['# Native development build dependency notices\n\nIncludes platform alternatives from the native dependency graph. Source archives are linked for every crate.\n'];
notices.push('- **Chromium audio DSP** — Blink DynamicsCompressor and UpSampler/DownSampler (Google 2011/2013), plus SincResampler (The Chromium Authors 2012/2015); [BSD notices and source locations](../docs/rust-audio-notices.txt).');
for(const id of [...ids].sort()){const p=packages.get(id);if(!p.source)continue;const folder=dirname(p.manifest_path),dest=`third-party/${p.name}-${p.version}`;const files=readdirSync(folder).filter(f=>/^(licen[cs]e|copying|notice|authors)/i.test(f)&&statSync(join(folder,f)).isFile());for(const file of files)copy(relative(root,join(folder,file)),`${dest}/${file}`);notices.push(`- **${p.name} ${p.version}** — ${p.license??'see notices'}; [source](https://crates.io/api/v1/crates/${p.name}/${p.version}/download)${files.length?'; notices: '+files.map(f=>`[${f}](${p.name}-${p.version}/${f})`).join(', '):''}.`);}
mkdirSync(join(out,'third-party'),{recursive:true});writeFileSync(join(out,'third-party/INDEX.md'),notices.join('\n')+'\n');
function sourceTree(folder){for(const entry of readdirSync(join(root,folder),{withFileTypes:true})){if(entry.name==='target')continue;const path=`${folder}/${entry.name}`;if(entry.isDirectory())sourceTree(path);else if(entry.isFile())copy(path,`source/${path}`);}}
sourceTree('rust');
for(const file of readdirSync(join(root,'scripts')).filter(f=>/^rust.*\.(mjs|ps1)$/.test(f)))copy(`scripts/${file}`,`source/scripts/${file}`);
for(const file of ['figures.glb','cars.glb'])copy(`public/${file}`,`source/public/${file}`);
for(const file of ['engine-idle.wav','engine-mid.wav','roll.wav','squeal.wav','footfalls.wav','crash-car-2.m4a'])copy(`public/audio/${file}`,`source/public/audio/${file}`);
copy('LICENSE','source/LICENSE');copy('README.md','source/README.md');
copy('docs/rust-audio-notices.txt','source/docs/rust-audio-notices.txt');
writeFileSync(join(out,'source/BUILD.md'),'# Rebuild this development package\n\nInstall Rust 1.100.1 with a native linker/SDK. From source/rust run `cargo build -p sop-native --release --locked` and `cargo test --workspace --locked`. Required test assets are in source/public; native execution uses the package data and assets: `cargo run -p sop-native --release -- --data ../../data --assets ../../assets`.\n\nThe sibling DEVELOPMENT.md describes the original repository setup, optional portable Windows toolchain, controls, reference tests and scope. Dependency sources are linked in ../third-party/INDEX.md.\n');
function hashTree(folder=''){for(const entry of readdirSync(join(out,folder),{withFileTypes:true})){const path=folder?`${folder}/${entry.name}`:entry.name;if(path==='manifest.json')continue;if(entry.isDirectory())hashTree(path);else if(entry.isFile())hashes[path]=createHash('sha256').update(readFileSync(join(out,path))).digest('hex');}}
hashTree();
writeFileSync(join(out,'manifest.json'),JSON.stringify({created:new Date().toISOString(),area:index.area,built:index.built,handling:'physical',files:hashes},null,2)+'\n');
console.log(`Packaged ${Object.keys(hashes).length} files in ${out}`);

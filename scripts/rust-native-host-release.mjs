#!/usr/bin/env node
// Host-native Unix counterpart of the existing Windows release recipe. Plan
// probes installed tools only; explicit native-release alone may invoke Cargo.
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {existsSync,lstatSync,readFileSync,realpathSync,mkdirSync,writeFileSync} from 'node:fs';
import {delimiter,dirname,isAbsolute,join,relative,resolve,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {cleanNativeReleaseSource,nativeReleaseFlags,nativeBuildIdentity} from './rust-native-build-identity.mjs';
import {fileIdentity,sourcePathAudit} from './rust-package-windows.mjs';
import {nativePlatform,unixBinaryInfo,unixImportProblems} from './rust-native-platforms.mjs';
const check=(v,m)=>{if(!v)throw Error(`native-host-release: ${m}`);};
const hash=b=>createHash('sha256').update(b).digest('hex');
const VIRTUAL_ROOTS=new Set(['/sop/source','/sop/toolchain','/sop/cargo','/sop/llvm','/sop/target','/sop/sdk']);
const inside=(root,p)=>{const r=relative(root,p);return r===''||!isAbsolute(r)&&r!=='..'&&!r.startsWith(`..${sep}`);};
function run(file,args,env,cwd){const r=spawnSync(file,args,{env,cwd,encoding:'utf8',timeout:30000,maxBuffer:4<<20});check(!r.error&&r.status===0,`tool probe failed: ${file} ${args[0]??''}`);return r.stdout.trim();}
function absolute(path){check(typeof path==='string'&&isAbsolute(path)&&path.length<=4096&&!/[\x00-\x1f=]/.test(path),'bounded absolute path required');return resolve(path);}
function noLinks(path){for(let p=path;;p=dirname(p)){try{check(!lstatSync(p).isSymbolicLink(),'source/target path links refused');}catch(e){if(e.code!=='ENOENT')throw e;}if(dirname(p)===p)break;}}
function directory(path){path=absolute(path);noLinks(path);check(lstatSync(path).isDirectory(),'directory required');return realpathSync(path);}
function bytes(path,max=4<<20){const stat=lstatSync(path);check(stat.isFile()&&!stat.isSymbolicLink()&&stat.size<=max,'bounded regular file');return readFileSync(path);}
// Installed SDK/compiler selectors commonly use system-managed symlinks. Record
// and hash their resolved regular executable; source/target paths remain strict.
// Invoke the selected name: ld.lld/clang++ dispatch through that name.
function tool(path,args,env){const selected=absolute(path),actual=realpathSync(selected);check(lstatSync(actual).isFile(),'actual tool file');return {selected,path:actual,...fileIdentity(actual),version:run(selected,args,env)};}
function which(name,env){return run('/bin/sh',['-c','command -v "$1"','sop-tool',name],env);}
export function hostLinkPolicy(target){const p=nativePlatform(target);check(p.os!=='win32','use existing Windows release recipe');return p.os==='darwin'?['-no_uuid']:['--build-id=none'];}
export function macDeploymentTarget(value,lock){
  check(/^\d{1,2}\.\d{1,2}(?:\.\d{1,2})?$/.test(value??''),'explicit macOS deployment target required');
  check(/name = "cpal"\r?\nversion = "0\.18\.2"/.test(lock),'review actual CPAL minimum OS after lock change');
  const [major,minor]=value.split('.').map(Number);check(major>14||major===14&&minor>=2,'actual CPAL0.18.2 CoreAudio requires macOS14.2 or newer');return value;
}
export function nativeHostReleasePlan(opts,env=process.env){
  const platform=nativePlatform(opts.target);check(platform.os!=='win32'&&process.platform===platform.os&&process.arch===platform.arch,'requires actual selected Unix host/architecture; no cross-build claim');
  for(const key of Object.keys(env))if(/^(?:SDKROOT|MACOSX_DEPLOYMENT_TARGET|CMAKE_.+|PKG_CONFIG_.+|CC_SHELL_ESCAPED_FLAGS|LIBRARY_PATH|CPATH|C_INCLUDE_PATH|CPLUS_INCLUDE_PATH|LIBCLANG_PATH|COMPILER_PATH|GCC_EXEC_PREFIX|DYLD_.+|LD_LIBRARY_PATH|LD_PRELOAD|DEVELOPER_DIR|TOOLCHAINS|BASH_ENV|ENV)$/.test(key))check(!env[key],`conflicting inherited ${key}`);
  const source=cleanNativeReleaseSource(opts.checkout,env);
  const targetDir=absolute(opts.targetDir);noLinks(targetDir);directory(dirname(targetDir));
  check(!existsSync(targetDir)&&!inside(source.checkout,targetDir)&&!/(?:^|\/)rust\/target(?:\/|$)/.test(targetDir),'fresh target outside checkout/mutable target required');
  const cargoHome=directory(opts.cargoHome),rustupHome=directory(opts.rustupHome);
  const sysroot=directory(join(rustupHome,'toolchains',`${source.rustChannel}-${platform.target}`));
  const llvm=directory(opts.llvmRoot);
  for(const root of [cargoHome,rustupHome,sysroot,llvm])check(!inside(root,targetDir),'target overlaps tool ownership');
  for(const [name,value]of [['CARGO_HOME',cargoHome],['RUSTUP_HOME',rustupHome],['RUSTUP_TOOLCHAIN',`${source.rustChannel}-${platform.target}`]])check(!env[name]||env[name]===value,`conflicting ${name}`);
  const configs=new Set([cargoHome]);for(let p=join(source.checkout,'rust');;p=dirname(p)){configs.add(join(p,'.cargo'));if(dirname(p)===p)break;}
  for(const dir of configs)for(const name of ['config','config.toml'])check(!existsSync(join(dir,name)),'implicit Cargo configuration refused');
  const publicRoot=directory(opts.publicRoot??join(source.checkout,'public')),dataRoot=directory(opts.dataRoot??join(publicRoot,'data/praha_now'));
  const index=bytes(join(dataRoot,'index.json'),16<<20),map=JSON.parse(index);check(map&&typeof map==='object'&&!Array.isArray(map),'actual map index');
  for(const [name,value]of [['SOP_NATIVE_PUBLIC',publicRoot],['SOP_NATIVE_DATA',dataRoot]])check(!env[name]||resolve(env[name])===value,`conflicting ${name}`);
  const variables={CARGO_HOME:cargoHome,RUSTUP_HOME:rustupHome,RUSTUP_TOOLCHAIN:`${source.rustChannel}-${platform.target}`,RUSTUP_NO_UPDATE_CHECK:'1',SOURCE_DATE_EPOCH:source.sourceDateEpoch,TZ:'UTC',LC_ALL:'C',CARGO_NET_OFFLINE:'true',CARGO_INCREMENTAL:'0',SOP_NATIVE_PUBLIC:publicRoot,SOP_NATIVE_DATA:dataRoot};
  variables.PATH=[join(llvm,'bin'),join(sysroot,'bin'),join(cargoHome,'bin'),env.PATH??''].join(delimiter);
  const probe={...env,...variables};
  const tools={git:tool(which('git',probe),['--version'],probe),rustc:tool(join(sysroot,'bin/rustc'),['-vV'],probe),cargo:tool(join(sysroot,'bin/cargo'),['--version','--verbose'],probe),rustup:tool(join(cargoHome,'bin/rustup'),['--version'],probe),cc:tool(join(llvm,'bin/clang'),['--version'],probe),cxx:tool(join(llvm,'bin/clang++'),['--version'],probe),ar:tool(join(llvm,'bin/llvm-ar'),['--version'],probe)};
  check(tools.rustc.version.startsWith(`rustc ${source.rustChannel} `)&&tools.rustc.version.includes(`host: ${platform.target}`)&&tools.cargo.version.includes(`release: ${source.rustChannel}`)&&tools.cargo.version.includes(`host: ${platform.target}`),'actual pinned Rust/Cargo host');
  for(const name of ['cc','cxx']){const target=run(tools[name].selected,['-dumpmachine'],probe);check((platform.arch==='x64'?/^x86_64-/:/^(?:aarch64|arm64)-/).test(target)&&(platform.os==='darwin'?target.includes('apple-darwin'):target.includes('linux-gnu')),'actual native compiler target');tools[name].target=target;}
  check(realpathSync(run(tools.rustc.path,['--print','sysroot'],probe))===sysroot,'actual Rust sysroot');
  check(realpathSync(run(tools.rustup.path,['which','rustc','--toolchain',variables.RUSTUP_TOOLCHAIN],probe))===tools.rustc.path,'actual Rustup selection');
  check(run(tools.ar.selected,['--help'],probe).includes('[D] - use zero for timestamps and uids/gids (default)'),'actual deterministic archive support');
  const components=[{path:join(sysroot,'lib/rustlib/multirust-channel-manifest.toml'),...fileIdentity(join(sysroot,'lib/rustlib/multirust-channel-manifest.toml'))}];
  let sdk=null,prerequisites=[];const roots=[[source.checkout,'/sop/source'],[sysroot,'/sop/toolchain'],[cargoHome,'/sop/cargo'],[llvm,'/sop/llvm'],[targetDir,'/sop/target']];
  if(platform.os==='darwin'){
    macDeploymentTarget(opts.deploymentTarget,bytes(join(source.checkout,'rust/Cargo.lock')).toString());
    tools.xcrun=tool('/usr/bin/xcrun',['--version'],probe);
    const root=realpathSync(run(tools.xcrun.path,['--sdk','macosx','--show-sdk-path'],probe));
    const settings=join(root,'SDKSettings.json');bytes(settings,1<<20);components.push({path:settings,...fileIdentity(settings)});
    const ld=realpathSync(run(tools.xcrun.path,['--sdk','macosx','--find','ld'],probe));
    tools.ld={path:ld,...fileIdentity(ld),version:run('/usr/bin/what',[ld],probe)};
    sdk={root,version:run(tools.xcrun.path,['--sdk','macosx','--show-sdk-version'],probe),build:run(tools.xcrun.path,['--sdk','macosx','--show-sdk-build-version'],probe),deploymentTarget:opts.deploymentTarget};
    variables.SDKROOT=root;variables.MACOSX_DEPLOYMENT_TARGET=opts.deploymentTarget;roots.push([root,'/sop/sdk']);
  }else{
    check(!opts.deploymentTarget,'deployment target is macOS-only');
    tools.ld=tool(join(llvm,'bin/ld.lld'),['--version'],probe);check(run(tools.ld.selected,['--help'],probe).includes('--build-id'),'actual ELF build-id policy support');
    tools.pkgConfig=tool(which('pkg-config',probe),['--version'],probe);
    prerequisites=['alsa','libudev','wayland-client','wayland-cursor','xkbcommon'].map(name=>({name,version:run(tools.pkgConfig.path,['--modversion',name],probe)}));
    if(existsSync('/etc/os-release')){const selected='/etc/os-release',actual=realpathSync(selected);components.push({selected,path:actual,...fileIdentity(actual)});}
  }
  const flags=nativeReleaseFlags(roots,hostLinkPolicy(platform.target));
  const extra=sdk?['-isysroot',sdk.root,`-mmacosx-version-min=${sdk.deploymentTarget}`]:[`--ld-path=${tools.ld.selected}`];
  const rust=[...flags.rust,...extra.flatMap(a=>['-C',`link-arg=${a}`])];
  for(const name of ['cc','cxx']){
    const help=run(tools[name].selected,['--help'],probe);for(const flag of ['-ffile-prefix-map=','-fdebug-prefix-map=','-fmacro-prefix-map='])check(help.includes(flag),`actual compiler ${flag} support`);
    const dry=spawnSync(tools[name].selected,['-###','-target',platform.target,'-x',name==='cc'?'c':'c++','-',...flags.c,...extra,...hostLinkPolicy(platform.target).map(a=>`-Wl,${a}`),'-o',join(targetDir,'probe-not-created')],{input:'',encoding:'utf8',env:probe,timeout:30000,maxBuffer:4<<20});
    check(!dry.error&&dry.status===0&&!/unknown argument|unsupported option/i.test(dry.stderr),'actual compiler remap/linker-policy dry-run');
  }
  check(/name = "cc"\r?\nversion = "1\.12\.0"/.test(bytes(join(source.checkout,'rust/Cargo.lock')).toString()),'review cc-rs flag encoding after lock change');
  const quote=s=>`'${s.replaceAll("'", "'\\''")}'`;
  const c=[...flags.c,...(sdk?['-isysroot',sdk.root,`-mmacosx-version-min=${sdk.deploymentTarget}`]:[])];
  Object.assign(variables,{RUSTC:tools.rustc.path,CARGO_ENCODED_RUSTFLAGS:rust.join('\x1f'),CC_SHELL_ESCAPED_FLAGS:'1',CC:tools.cc.selected,CXX:tools.cxx.selected,AR:tools.ar.selected,CFLAGS:c.map(quote).join(' '),CXXFLAGS:c.map(quote).join(' '),[`CARGO_TARGET_${platform.target.replaceAll('-','_').toUpperCase()}_LINKER`]:tools.cc.selected});
  for(const triple of [platform.target,platform.target.replaceAll('-','_')])Object.assign(variables,{[`CC_${triple}`]:tools.cc.selected,[`CXX_${triple}`]:tools.cxx.selected,[`AR_${triple}`]:tools.ar.selected});
  const script=fileURLToPath(import.meta.url),shared=fileURLToPath(new URL('./rust-native-build-identity.mjs',import.meta.url));
  return {format:'sop-native-host-release-plan/1',target:platform.target,source,targetDir,cwd:join(source.checkout,'rust'),tools,toolComponents:components,planner:{path:script,...fileIdentity(script),shared:{path:shared,...fileIdentity(shared)},node:process.version},sdk,prerequisites,environment:variables,remappings:flags.remappings,inputs:{publicRoot,dataRoot,indexSha256:hash(index)},cargoArgs:['build','--locked','--offline','--release','--target',platform.target,'--package','sop-native','--bin','sop-native','--features','sop-native/rapier-physics','--target-dir',targetDir,'--jobs','1','-vv'],expectedExecutable:join(targetDir,platform.target,'release/sop-native'),verification:{sourceCommitVerified:false,reproducibleBuildVerified:false,note:'Tool/SDK records are bounded selected inputs, not a full SDK source archive or clean-machine/runtime qualification'}};
}
export function verifyNativeHostReleaseArtifact(plan){
  const raw=bytes(plan.expectedExecutable,512<<20),identity=nativeBuildIdentity(raw),info=unixBinaryInfo(raw,plan.target);
  check(identity&&identity.dirty===false&&identity.commit===plan.source.commit&&identity.native===plan.source.native&&identity.game===plan.source.describe,'actual embedded identity differs from clean planned source');
  check(unixImportProblems(info).length===0,'non-system binary dependency/search path');
  check(info.format==='Mach-O64'?info.uuid===null:info.buildIds.length===0,'actual binary does not match planned UUID/build-id suppression');
  check(!plan.sdk||info.minimumOS===`${plan.sdk.deploymentTarget}${plan.sdk.deploymentTarget.split('.').length===2?'.0':''}`,'actual Mach-O minimum OS differs');
  const strings=[raw.toString('latin1'),raw.toString('utf16le'),raw.subarray(1).toString('utf16le')];
  check(sourcePathAudit(raw).clean&&!plan.remappings.some(m=>!(m.from===m.to&&VIRTUAL_ROOTS.has(m.to))&&strings.some(s=>s.includes(m.from))),'actual binary contains physical remap roots/source paths');
  return {binary:plan.expectedExecutable,...fileIdentity(plan.expectedExecutable),buildIdentity:identity,platform:info,sourceCommitVerified:false,reproducibleBuildVerified:false,packageInput:{target:plan.target,binary:plan.expectedExecutable,sourceCommit:identity.commit,strictSourcePaths:true}};
}
async function cli(args){
  const [mode,...rest]=args;check(['native-release-plan','native-release'].includes(mode),'expected native-release-plan or native-release');
  if(rest.length===1&&rest[0]==='--help'){console.log('native-release-plan|native-release --target UNIX_TARGET --checkout CLEAN_FULL_CHECKOUT --target-dir FRESH_ABSOLUTE --cargo-home ABS --rustup-home ABS --llvm-root ABS --public ABS --data ABS [--deployment-target N.N]');return;}
  const names={'--target':'target','--checkout':'checkout','--target-dir':'targetDir','--cargo-home':'cargoHome','--rustup-home':'rustupHome','--llvm-root':'llvmRoot','--public':'publicRoot','--data':'dataRoot','--deployment-target':'deploymentTarget'},opts={};
  for(let i=0;i<rest.length;i+=2){const key=names[rest[i]];check(key&&!Object.hasOwn(opts,key)&&rest[i+1]&&!rest[i+1].startsWith('--'),'unknown/duplicate/incomplete option');opts[key]=rest[i+1];}
  for(const key of ['target','checkout','targetDir','cargoHome','rustupHome','llvmRoot'])check(opts[key],`explicit ${key} required`);
  const plan=nativeHostReleasePlan(opts);if(mode==='native-release-plan'){console.log(JSON.stringify(plan,null,2));return;}
  mkdirSync(plan.targetDir);writeFileSync(join(plan.targetDir,'native-release-plan.json'),JSON.stringify(plan,null,2));
  const r=spawnSync(plan.tools.cargo.path,plan.cargoArgs,{cwd:plan.cwd,env:{...process.env,...plan.environment},encoding:'utf8',timeout:2*60*60*1000,maxBuffer:128<<20});
  writeFileSync(join(plan.targetDir,'native-release.stdout.log'),r.stdout??'');writeFileSync(join(plan.targetDir,'native-release.stderr.log'),r.stderr??'');check(!r.error&&r.status===0,'Cargo failed; retained logs in owned target');
  const after=cleanNativeReleaseSource(plan.source.checkout);check(after.commit===plan.source.commit&&after.lockSha256===plan.source.lockSha256&&after.describe===plan.source.describe,'source changed while compiling');
  for(const record of [...Object.values(plan.tools),...plan.toolComponents,plan.planner,plan.planner.shared]){check(fileIdentity(record.path).sha256===record.sha256,'tool/recipe/SDK input changed while compiling');if(record.selected)check(realpathSync(record.selected)===record.path,'selected tool mapping changed while compiling');}
  check(hash(bytes(join(plan.inputs.dataRoot,'index.json'),16<<20))===plan.inputs.indexSha256,'named map input changed while compiling');
  const result=verifyNativeHostReleaseArtifact(plan);writeFileSync(join(plan.targetDir,'native-release-result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result,null,2));
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))cli(process.argv.slice(2)).catch(e=>{console.error(e.message);process.exitCode=1;});

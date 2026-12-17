// Exact supplied-executable records remain read-only. The explicit release
// modes below inspect Git/tools; only native-release may invoke Cargo.
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {closeSync,existsSync,lstatSync,mkdirSync,openSync,readFileSync,readSync,readdirSync,readlinkSync,realpathSync,writeFileSync} from 'node:fs';
import {basename,dirname,isAbsolute,join,relative,resolve,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
export const RECORD_BYTES=1024;
const PREFIX=Buffer.from('SOP_NATIVE_BUILD_RECORD_V1\n'), END=Buffer.from('\nSOP_NATIVE_BUILD_RECORD_END\n');
const canonicalStart=Buffer.from('{"format":"sop-native-build/1"');
const token=s=>typeof s==='string'&&s.length>0&&s.length<=128&&/^[A-Za-z0-9._+-]+$/.test(s);
export function checkedBuildIdentity(v){
  const keys=['format','product','native','game','commit','dirty'];
  if(!v||typeof v!=='object'||Array.isArray(v)||Object.keys(v).length!==keys.length||keys.some(k=>!Object.hasOwn(v,k))||
    v.format!=='sop-native-build/1'||v.product!=='Streets of Prague Native'||!token(v.native))
    throw Error('invalid Native build identity schema');
  const unknown=v.game===null&&v.commit===null&&v.dirty===null;
  if(!unknown&&(!token(v.game)||typeof v.commit!=='string'||!/^[0-9a-f]{40}$/.test(v.commit)||typeof v.dirty!=='boolean'))
    throw Error('invalid Native source identity');
  return Object.fromEntries(keys.map(k=>[k,v[k]]));
}
export function nativeBuildRecord(value){
  const bytes=Buffer.from(JSON.stringify(checkedBuildIdentity(value)));
  if(PREFIX.length+bytes.length+1>=RECORD_BYTES-END.length)throw Error('Native identity record bound');
  const out=Buffer.alloc(RECORD_BYTES);PREFIX.copy(out);bytes.copy(out,PREFIX.length);END.copy(out,RECORD_BYTES-END.length);return out;
}
export function nativeBuildVersion(identity){
  return identity?`${identity.native} (game ${identity.game??'unknown'}; self-reported source)`:'unversioned: executable has no embedded build identity; identify it by sha256';
}
export function nativeBuildIdentity(bytes){
  let found=null,at=-1;
  while((at=bytes.indexOf(PREFIX,at+1))>=0){
    // Prefix constants alone are not records. A real record has this sealed
    // canonical schema prefix, fixed extent, zero padding and terminal marker.
    const begin=at+PREFIX.length;
    if(!bytes.subarray(begin,begin+canonicalStart.length).equals(canonicalStart))continue;
    if(found)throw Error('multiple Native build identity records');
    const end=at+RECORD_BYTES;
    if(end>bytes.length||!bytes.subarray(end-END.length,end).equals(END))throw Error('incomplete Native build identity record');
    const zero=bytes.indexOf(0,begin);
    if(zero<begin||zero>=end-END.length||bytes.subarray(zero,end-END.length).some(b=>b!==0))throw Error('Native build identity padding');
    const raw=bytes.subarray(begin,zero);
    // ASCII canonical JSON only; replacement-decoded data cannot authenticate.
    if(raw.some(b=>b>127))throw Error('Native build identity encoding');
    found=checkedBuildIdentity(JSON.parse(raw.toString('ascii')));
    if(!nativeBuildRecord(found).equals(bytes.subarray(at,end)))throw Error('noncanonical Native build identity record');
  }
  return found;
}

export const RELEASE_TARGET='x86_64-pc-windows-gnullvm';
export const RELEASE_LLVM=Object.freeze({version:'23.1.6',commit:'5b10d2d74929eae78912771222c9855af97496f4',directory:'llvm-mingw-20261117-ucrt-x86_64'});
const releaseCheck=(ok,message)=>{if(!ok)throw Error(`native-release: ${message}`);};
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
const inside=(root,p)=>{const r=relative(root,p);return r===''||(!isAbsolute(r)&&r!=='..'&&!r.startsWith(`..${sep}`));};
function boundedFile(p,max=4<<20){const stat=lstatSync(p);releaseCheck(stat.isFile()&&!stat.isSymbolicLink()&&stat.size<=max,`regular bounded file required: ${p}`);return readFileSync(p);}
function fileDigest(p){
  const stat=lstatSync(p);releaseCheck(stat.isFile()&&!stat.isSymbolicLink()&&stat.size<=(512<<20),'bounded tool component');
  const hash=createHash('sha256'),buffer=Buffer.alloc(1<<20),fd=openSync(p,'r');
  try{for(let n;(n=readSync(fd,buffer,0,buffer.length,null))>0;)hash.update(buffer.subarray(0,n));}finally{closeSync(fd);}
  return hash.digest('hex');
}
function checkedPath(p){releaseCheck(typeof p==='string'&&p.length>0&&p.length<=4096&&isAbsolute(p)&&!/[\x00-\x1f=]/.test(p)&&!/^[/\\]{2}/.test(p),`absolute local path required: ${p}`);return resolve(p);}
function noLinks(p){let at=p;while(true){try{releaseCheck(!lstatSync(at).isSymbolicLink(),`linked path refused: ${at}`);}catch(error){if(error.code!=='ENOENT')throw error;}const parent=dirname(at);if(parent===at)break;at=parent;}}
function directory(p){p=checkedPath(p);noLinks(p);releaseCheck(lstatSync(p).isDirectory(),`directory required: ${p}`);return realpathSync(p);}
function command(file,args,env,{cwd,input,maxBuffer=32<<20}={}){
  const r=spawnSync(file,args,{cwd,env,input,encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer});
  releaseCheck(!r.error&&r.status===0,`${basename(file)} ${args[0]??''} failed: ${r.error?.message??r.stderr?.slice(-2048)??r.status}`);
  return r.stdout.trim();
}
/** Fail rather than silently replace user build policy. No values are printed. */
export function checkNativeReleaseEnvironment(env){
  const forbidden=/^(?:RUSTFLAGS|CARGO_ENCODED_RUSTFLAGS|RUSTDOCFLAGS|CARGO_ENCODED_RUSTDOCFLAGS|RUSTC|RUSTDOC|RUSTC_WRAPPER|RUSTC_WORKSPACE_WRAPPER|CARGO_TARGET_DIR|CARGO_INCREMENTAL|CARGO_PKG_.+|CARGO_MANIFEST_.+|CARGO_UNSTABLE_.+|CARGO_BUILD_.+|CARGO_PROFILE_.+|CARGO_TARGET_.+|CARGO_ENCODED_RUSTFLAGS|SOURCE_DATE_EPOCH|CC|CXX|AR|LD|CFLAGS|CXXFLAGS|CPPFLAGS|LDFLAGS|HOST_CFLAGS|HOST_CXXFLAGS|HOST_CC|HOST_CXX|HOST_AR|TARGET_CFLAGS|TARGET_CXXFLAGS|TARGET_CC|TARGET_CXX|TARGET_AR|CC_.+|CXX_.+|AR_.+|LD_.+|CFLAGS_.+|CXXFLAGS_.+|CPPFLAGS_.+|LDFLAGS_.+|CRATE_CC_.+|RUSTC_BOOTSTRAP|SOP_NATIVE_BUILD_.+|SOP_NATIVE_VERSION_TEXT|GIT_DIR|GIT_WORK_TREE|GIT_INDEX_FILE|GIT_COMMON_DIR|GIT_OBJECT_DIRECTORY|GIT_NAMESPACE|GIT_SHALLOW_FILE|GIT_REPLACE_REF_BASE|GIT_ALTERNATE_OBJECT_DIRECTORIES)$/i;
  const conflicts=Object.keys(env).filter(k=>env[k]&&forbidden.test(k));
  releaseCheck(conflicts.length===0,`conflicting inherited build variables: ${conflicts.sort().join(', ')}`);
}
function noCargoConfig(checkout,cargoHome){
  const dirs=new Set([cargoHome]);
  for(let p=join(checkout,'rust');;p=dirname(p)){dirs.add(join(p,'.cargo'));if(dirname(p)===p)break;}
  for(const p of dirs)for(const name of ['config','config.toml'])releaseCheck(!existsSync(join(p,name)),`implicit Cargo configuration refused: ${join(p,name)}`);
}
/** Real Git state, not a caller-supplied commit or dirty override. */
export function cleanNativeReleaseSource(checkout,env=process.env){
  checkNativeReleaseEnvironment(env);checkout=directory(checkout);
  const git=(...args)=>command('git',['--no-optional-locks','-c','core.fsmonitor=false','-c','core.untrackedCache=false','-C',checkout,...args],env);
  releaseCheck(realpathSync(git('rev-parse','--show-toplevel'))===checkout,'checkout must be the actual Git worktree root');
  const sparse=spawnSync('git',['-C',checkout,'config','--bool','core.sparseCheckout'],{env,encoding:'utf8',windowsHide:true,timeout:30000,maxBuffer:4096});
  releaseCheck(!sparse.error&&(sparse.status===0||sparse.status===1)&&sparse.stdout.trim()!=='true','sparse source checkout refused');
  releaseCheck(git('status','--porcelain=v1','--untracked-files=all','--ignore-submodules=none')==='','chosen source checkout is dirty or has untracked inputs');
  const paths=git('ls-files','-v','-z').split('\0').filter(Boolean);
  releaseCheck(paths.length>0&&paths.length<=262144,'tracked source entry bound');
  // This exact instruction-only alias is already tracked by the repository.
  // Authenticate its Git blob and checkout representation; never traverse it.
  const alias={path:'.claude/skills',target:'../.agents/skills',blob:'2b7a412b8fa0fb7e985b0793321bd4e698f2b6cd'};
  const stage=git('ls-files','--stage','-z').split('\0').filter(Boolean);
  const canonicalAlias=stage.includes('120000 '+alias.blob+' 0\t'+alias.path);
  releaseCheck(stage.every(row=>/^100(?:644|755) /.test(row)||(canonicalAlias&&row==='120000 '+alias.blob+' 0\t'+alias.path)),'symlink/submodule source entries refused except canonical instruction metadata alias');
  const metadataAliases=[];
  const parents=new Set();
  for(const row of paths){
    releaseCheck(row.startsWith('H '),'skip-worktree/assume-unchanged or unresolved source entry refused');
    const name=row.slice(2);releaseCheck(!isAbsolute(name)&&!name.split('/').includes('..'),'tracked source path');
    const p=join(checkout,name);let parent=dirname(p);
    while(!parents.has(parent)&&inside(checkout,parent)){noLinks(parent);parents.add(parent);parent=dirname(parent);}
    const stat=lstatSync(p);
    if(name===alias.path&&canonicalAlias){
      const target=join(checkout,'.agents/skills');noLinks(target);
      releaseCheck(lstatSync(target).isDirectory()&&paths.some(row=>row.startsWith('H .agents/skills/')),'canonical metadata target must be an internal tracked instruction tree');
      if(stat.isSymbolicLink())releaseCheck(readlinkSync(p)===alias.target&&realpathSync(p)===target,'canonical metadata alias target differs');
      else releaseCheck(process.platform==='win32'&&git('config','--bool','core.symlinks')==='false'&&stat.isFile()&&boundedFile(p,64).equals(Buffer.from(alias.target)),'canonical metadata alias must be a real link or authentic Windows Git emulation');
      metadataAliases.push({...alias,gitMode:'120000',checkoutKind:stat.isSymbolicLink()?'symlink':'windows-git-emulated'});
    }else releaseCheck(stat.isFile()&&!stat.isSymbolicLink(),`tracked non-regular source refused: ${name}`);
  }
  // Other linked/submodule entries were refused by their actual Git mode.
  const commit=git('rev-parse','HEAD');releaseCheck(/^[0-9a-f]{40}$/.test(commit),'actual HEAD');
  const describe=git('describe','--tags','--always');releaseCheck(token(describe),'actual Source game version');
  const epoch=git('show','-s','--format=%ct','HEAD');releaseCheck(/^[0-9]{1,10}$/.test(epoch)&&Number(epoch)<=0xffffffff,'actual commit timestamp');
  const lock=boundedFile(join(checkout,'rust/Cargo.lock'));
  // Git status permits checkout filters such as LF -> CRLF. The source
  // companion streams Git blobs and authenticates this exact input again.
  const lockBlob=createHash('sha1').update('blob '+lock.length+'\0').update(lock).digest('hex');
  releaseCheck(stage.includes('100644 '+lockBlob+' 0\trust/Cargo.lock'),
    'rust/Cargo.lock checkout bytes or mode differ from Git, use a fresh checkout with LF');
  const toolchain=boundedFile(join(checkout,'rust/rust-toolchain.toml')).toString('utf8');
  const channel=toolchain.match(/^channel\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"\s*$/m)?.[1];releaseCheck(channel,'exact pinned Rust channel');
  const workspace=boundedFile(join(checkout,'rust/Cargo.toml')).toString('utf8');
  const native=workspace.match(/^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"\s*$/m)?.[1];releaseCheck(native,'actual Native workspace version');
  releaseCheck(JSON.parse(boundedFile(join(checkout,'package.json'))).name==='streets-of-prague','actual Source package');
  for(const name of ['sop-native','sop-core','sop-world','sop-app','sop-render','sop-physics'])boundedFile(join(checkout,`rust/crates/${name}/Cargo.toml`));
  boundedFile(join(checkout,'rust/crates/sop-native/build.rs'));
  return {checkout,commit,describe,native,sourceDateEpoch:epoch,lockSha256:digest(lock),rustChannel:channel,trackedEntries:paths.length,metadataAliases,dirty:false};
}
/** Rust remaps are textual and last-match wins: specific roots follow parents. */
export function nativeReleaseFlags(roots,linkArgs=['--no-insert-timestamp']){
  const remappings=[];
  for(const [from,to] of roots){
    releaseCheck(typeof from==='string'&&from.length>0&&!/[\x00-\x1f=]/.test(from),'remap source path');
    releaseCheck(/^\/sop\/[a-z/]+$/.test(to),'fixed virtual remap destination');
    for(const variant of new Set([from,from.replaceAll('\\','/'),from.replaceAll('/','\\')]))remappings.push({from:variant,to});
  }
  remappings.sort((a,b)=>a.from.length-b.from.length||(a.from<b.from?-1:a.from>b.from?1:0));
  releaseCheck(new Set(remappings.map(m=>m.from)).size===remappings.length,'ambiguous remap roots');
  releaseCheck(Array.isArray(linkArgs)&&linkArgs.every(a=>/^[-A-Za-z0-9_=.,/]+$/.test(a)),'bounded linker policy');
  const rust=[...remappings.map(m=>`--remap-path-prefix=${m.from}=${m.to}`),...linkArgs.flatMap(a=>['-C',`link-arg=-Wl,${a}`])];
  const c=[...remappings.flatMap(m=>['file','debug','macro'].map(k=>`-f${k}-prefix-map=${m.from}=${m.to}`)),'-ffile-compilation-dir=/sop/source/rust','-fdebug-compilation-dir=/sop/source/rust'];
  const quote=s=>`'${s.replaceAll("'", "'\\''")}'`;
  return {remappings,rust,c,encodedRust:rust.join('\x1f'),shellC:c.map(quote).join(' ')};
}
function tool(path,env,args){noLinks(path);return {path:realpathSync(path),sha256:fileDigest(path),version:command(path,args,env,{maxBuffer:1<<20})};}
export function nativeReleasePlan(opts,env=process.env){
  releaseCheck(process.platform==='win32','canonical release recipe requires Windows');
  const source=cleanNativeReleaseSource(opts.checkout,env);
  const targetDir=checkedPath(opts.targetDir);noLinks(targetDir);directory(dirname(targetDir));
  releaseCheck(!existsSync(targetDir),'target directory must be fresh and absent');
  releaseCheck(!inside(source.checkout,targetDir)&&!/(?:^|[/\\])rust[/\\]target(?:[/\\]|$)/i.test(targetDir),'target must be outside source and mutable rust/target');
  const root=directory(opts.toolchainRoot),cargoHome=directory(join(root,'cargo')),rustupHome=directory(join(root,'rustup'));
  const sysroot=directory(join(rustupHome,'toolchains',`${source.rustChannel}-${RELEASE_TARGET}`));
  const llvm=directory(opts.llvmRoot??join(root,RELEASE_LLVM.directory));
  for(const p of [root,cargoHome,rustupHome,sysroot,llvm])releaseCheck(!inside(p,targetDir),'target cannot be inside tool/registry ownership');
  for(const [name,value] of [['CARGO_HOME',cargoHome],['RUSTUP_HOME',rustupHome],['RUSTUP_TOOLCHAIN',`${source.rustChannel}-${RELEASE_TARGET}`]])releaseCheck(!env[name]||env[name]===value,`conflicting inherited ${name}`);
  noCargoConfig(source.checkout,cargoHome);
  const publicRoot=directory(opts.publicRoot??join(source.checkout,'public'));
  const dataRoot=directory(opts.dataRoot??join(publicRoot,'data/praha_now'));
  const index=boundedFile(join(dataRoot,'index.json'),16<<20),map=JSON.parse(index);releaseCheck(map&&typeof map==='object'&&!Array.isArray(map),'actual Source map index');
  for(const [name,value] of [['SOP_NATIVE_PUBLIC',publicRoot],['SOP_NATIVE_DATA',dataRoot]])releaseCheck(!env[name]||resolve(env[name])===value,`conflicting inherited ${name}`);
  const variables={CARGO_HOME:cargoHome,RUSTUP_HOME:rustupHome,RUSTUP_TOOLCHAIN:`${source.rustChannel}-${RELEASE_TARGET}`,RUSTUP_NO_UPDATE_CHECK:'1',SOURCE_DATE_EPOCH:source.sourceDateEpoch,TZ:'UTC',LC_ALL:'C',CARGO_NET_OFFLINE:'true',CARGO_INCREMENTAL:'0',SOP_NATIVE_PUBLIC:publicRoot,SOP_NATIVE_DATA:dataRoot};
  const probeEnv={...env,...variables};
  const gitPaths=command('where.exe',['git.exe'],probeEnv,{maxBuffer:16384}).split(/\r?\n/);releaseCheck(gitPaths.length>0&&gitPaths.length<=16,'actual Git path selection');
  const tools={git:tool(gitPaths[0],probeEnv,['--version']),clangBackend:tool(join(llvm,'bin/clang-23.exe'),probeEnv,['--version']),rustc:tool(join(sysroot,'bin/rustc.exe'),probeEnv,['-vV']),cargo:tool(join(sysroot,'bin/cargo.exe'),probeEnv,['--version','--verbose']),rustup:tool(join(cargoHome,'bin/rustup.exe'),probeEnv,['--version']),cc:tool(join(llvm,'bin/x86_64-w64-mingw32-clang.exe'),probeEnv,['--version']),cxx:tool(join(llvm,'bin/x86_64-w64-mingw32-clang++.exe'),probeEnv,['--version']),ar:tool(join(llvm,'bin/llvm-ar.exe'),probeEnv,['--version']),lld:tool(join(llvm,'bin/ld.lld.exe'),probeEnv,['--version'])};
  releaseCheck(tools.rustc.version.startsWith(`rustc ${source.rustChannel} `)&&tools.rustc.version.includes(`host: ${RELEASE_TARGET}`)&&tools.cargo.version.includes(`release: ${source.rustChannel}`)&&tools.cargo.version.includes(`host: ${RELEASE_TARGET}`),'actual pinned Rust/Cargo host version');
  releaseCheck(realpathSync(command(tools.rustc.path,['--print','sysroot'],probeEnv))===sysroot,'actual Rust sysroot');
  releaseCheck(realpathSync(command(tools.rustup.path,['which','rustc','--toolchain',variables.RUSTUP_TOOLCHAIN],probeEnv))===tools.rustc.path,'actual Rustup compiler selection');
  for(const name of ['cc','cxx','lld','clangBackend'])releaseCheck(tools[name].version.includes(RELEASE_LLVM.version)&&tools[name].version.includes(RELEASE_LLVM.commit),`actual pinned LLVM ${name}`);
  const linkerHelp=command(tools.lld.path,['-m','i386pep','--help'],probeEnv,{maxBuffer:1<<20});releaseCheck(linkerHelp.includes('--no-insert-timestamp'),'actual PE timestamp suppression support');
  const archiveHelp=command(tools.ar.path,['--help'],probeEnv,{maxBuffer:1<<20});releaseCheck(tools.ar.version.includes(RELEASE_LLVM.version)&&archiveHelp.includes('[D] - use zero for timestamps and uids/gids (default)'),'actual deterministic LLVM archive default');
  const components=[];let componentBytes=0;
  const component=p=>{noLinks(p);const bytes=lstatSync(p).size;releaseCheck(components.length<256&&bytes<=(1<<30)-componentBytes,'bounded installed tool component cohort');componentBytes+=bytes;components.push({path:p,sha256:fileDigest(p)});};
  for(const dir of [join(sysroot,'bin'),join(llvm,'bin')]){const dlls=readdirSync(dir).filter(n=>n.toLowerCase().endsWith('.dll')).sort();releaseCheck(dlls.length<=64,'tool-directory DLL bound');for(const name of dlls){component(join(dir,name));}}
  const configurations=readdirSync(join(llvm,'bin')).filter(n=>n.toLowerCase().endsWith('.cfg')).sort();releaseCheck(configurations.length<=64,'LLVM configuration count bound');
  for(const name of configurations){component(join(llvm,'bin',name));}
  component(join(sysroot,'lib/rustlib/multirust-channel-manifest.toml'));
  const flags=nativeReleaseFlags([[source.checkout,'/sop/source'],[sysroot,'/sop/toolchain'],[cargoHome,'/sop/cargo'],[llvm,'/sop/llvm'],[targetDir,'/sop/target']]);
  for(const name of ['cc','cxx']){
    const help=command(tools[name].path,['--help'],probeEnv,{maxBuffer:4<<20});
    for(const flag of ['-ffile-prefix-map=','-fdebug-prefix-map=','-fmacro-prefix-map=','-ffile-compilation-dir=','-fdebug-compilation-dir='])releaseCheck(help.includes(flag),`actual ${name} ${flag} support`);
    // Driver-only dry-run: emits no object/executable and invokes no compiler.
    const dry=spawnSync(tools[name].path,['-###','-x',name==='cc'?'c':'c++','-',...flags.c,'-Wl,--no-insert-timestamp','-o',join(targetDir,'probe-not-created.exe')],{input:'',encoding:'utf8',env:probeEnv,windowsHide:true,timeout:30000,maxBuffer:4<<20});
    releaseCheck(!dry.error&&dry.status===0&&!/unknown argument|unsupported option/i.test(dry.stderr)&&dry.stderr.includes('--no-insert-timestamp')&&dry.stderr.includes('ld.lld'),`actual ${name} remap/PE driver dry-run`);
  }
  // cc-rs in the exact lock supports shell-escaped flags, including spaces in paths.
  const lock=boundedFile(join(source.checkout,'rust/Cargo.lock')).toString('utf8');releaseCheck(/name = "cc"\r?\nversion = "1\.12\.0"/.test(lock),'review cc-rs flag encoding after lock change');
  Object.assign(variables,{RUSTC:tools.rustc.path,CARGO_ENCODED_RUSTFLAGS:flags.encodedRust,CC_SHELL_ESCAPED_FLAGS:'1',CC:tools.cc.path,CXX:tools.cxx.path,AR:tools.ar.path,CFLAGS:flags.shellC,CXXFLAGS:flags.shellC,CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER:tools.cc.path});
  for(const triple of [RELEASE_TARGET,RELEASE_TARGET.replaceAll('-','_')])Object.assign(variables,{[`CC_${triple}`]:tools.cc.path,[`CXX_${triple}`]:tools.cxx.path,[`AR_${triple}`]:tools.ar.path});
  variables.PATH=[dirname(tools.git.path),join(llvm,'bin'),join(sysroot,'bin'),join(cargoHome,'bin'),env.PATH??env.Path??''].join(';');
  const plannerPath=fileURLToPath(import.meta.url),wrapperPath=join(dirname(plannerPath),'rust.ps1');
  const planner={path:plannerPath,sha256:fileDigest(plannerPath),wrapperPath,wrapperSha256:fileDigest(wrapperPath),node:process.version};
  return {format:'sop-native-release-plan/1',planner,source,targetDir,cwd:join(source.checkout,'rust'),tools,toolComponents:components,environment:variables,remappings:flags.remappings,inputs:{publicRoot,dataRoot,indexSha256:digest(index),note:'Runtime/qualification inputs; not a complete asset closure or Source archive'},cargoArgs:['build','--locked','--offline','--release','--target',RELEASE_TARGET,'--package','sop-native','--bin','sop-native','--features','sop-native/rapier-physics','--target-dir',targetDir,'--jobs','1','-vv'],expectedExecutable:join(targetDir,RELEASE_TARGET,'release/sop-native.exe'),verification:{identity:'actual embedded record, matching HEAD/version/game, dirty:false',peTimestamp:0,sourcePaths:'existing strict audit plus exact physical remap roots',reproducibleBuildVerified:false,sourceCommitVerified:false}};
}

export async function verifyNativeReleaseArtifact(plan){
  const bytes=boundedFile(plan.expectedExecutable,512<<20),identity=nativeBuildIdentity(bytes);
  releaseCheck(identity&&identity.dirty===false&&identity.commit===plan.source.commit&&identity.native===plan.source.native&&identity.game===plan.source.describe,'actual executable build identity does not match clean planned source');
  const {peInfo,sourcePathAudit}=await import('./rust-package-windows.mjs');
  const pe=peInfo(bytes),audit=sourcePathAudit(bytes);
  releaseCheck(pe.machine==='x64'&&pe.format==='PE32+'&&pe.linkTimestamp===0,'actual x64 PE timestamp must be zero');
  const strings=[bytes.toString('latin1'),bytes.toString('utf16le'),bytes.subarray(1).toString('utf16le')];
  const rootsRemain=plan.remappings.some(m=>strings.some(s=>s.toLowerCase().includes(m.from.toLowerCase())));
  releaseCheck(audit.clean&&!rootsRemain,'actual executable contains host source/tool paths; remapping is not a pass by intent');
  return {binary:plan.expectedExecutable,bytes:bytes.length,sha256:digest(bytes),buildIdentity:identity,sourcePaths:audit,pe:{machine:pe.machine,format:pe.format,linkTimestamp:pe.linkTimestamp},sourceCommitVerified:false,reproducibleBuildVerified:false,packageInput:{binary:plan.expectedExecutable,sourceCommit:identity.commit,strictSourcePaths:true}};
}

async function releaseCli(args){
  const [mode,...rest]=args;releaseCheck(['native-release-plan','native-release'].includes(mode),'expected native-release-plan or native-release');
  const options={},names=new Map([['--checkout','checkout'],['--target-dir','targetDir'],['--toolchain-root','toolchainRoot'],['--llvm-root','llvmRoot'],['--public','publicRoot'],['--data','dataRoot']]);
  if(rest.length===1&&rest[0]==='--help'){console.log('native-release-plan|native-release --checkout CLEAN_FULL_CHECKOUT --target-dir FRESH_ABSOLUTE_TARGET --toolchain-root PINNED_LOCAL_RUST [--llvm-root LLVM] [--public PUBLIC] [--data MAP]');return;}
  for(let i=0;i<rest.length;i+=2){const key=names.get(rest[i]);releaseCheck(key&&!Object.hasOwn(options,key)&&rest[i+1]&&!rest[i+1].startsWith('--'),'unknown, duplicate or incomplete release option');options[key]=rest[i+1];}
  for(const key of ['checkout','targetDir','toolchainRoot'])releaseCheck(options[key],`explicit ${key} required`);
  const plan=nativeReleasePlan(options);
  if(mode==='native-release-plan'){console.log(JSON.stringify(plan,null,2));return;}
  // Explicit release mode alone creates its absent owned target and invokes Cargo.
  mkdirSync(plan.targetDir);writeFileSync(join(plan.targetDir,'native-release-plan.json'),JSON.stringify(plan,null,2));
  const result=spawnSync(plan.tools.cargo.path,plan.cargoArgs,{cwd:plan.cwd,env:{...process.env,...plan.environment},encoding:'utf8',windowsHide:true,timeout:2*60*60*1000,maxBuffer:128<<20});
  writeFileSync(join(plan.targetDir,'native-release.stdout.log'),result.stdout??'');writeFileSync(join(plan.targetDir,'native-release.stderr.log'),result.stderr??'');
  releaseCheck(!result.error&&result.status===0,`Cargo release failed; retained logs in owned target (${result.error?.code??result.status})`);
  releaseCheck(fileDigest(plan.planner.path)===plan.planner.sha256&&fileDigest(plan.planner.wrapperPath)===plan.planner.wrapperSha256,'release recipe changed while compiling');
  const after=cleanNativeReleaseSource(plan.source.checkout);
  releaseCheck(after.commit===plan.source.commit&&after.lockSha256===plan.source.lockSha256&&after.describe===plan.source.describe,'source changed while compiling');
  for(const record of Object.values(plan.tools))releaseCheck(fileDigest(record.path)===record.sha256,'tool changed while compiling');
  for(const record of plan.toolComponents)releaseCheck(fileDigest(record.path)===record.sha256,'tool component changed while compiling');
  releaseCheck(digest(boundedFile(join(plan.inputs.dataRoot,'index.json'),16<<20))===plan.inputs.indexSha256,'named Source map input changed while compiling');
  const verified=await verifyNativeReleaseArtifact(plan);
  writeFileSync(join(plan.targetDir,'native-release-result.json'),JSON.stringify(verified,null,2));console.log(JSON.stringify(verified,null,2));
}
if(process.argv[1]&&existsSync(process.argv[1])&&realpathSync(process.argv[1])===realpathSync(fileURLToPath(import.meta.url)))releaseCli(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});

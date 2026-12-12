// Exact reviewed upstream supplements. Collection is offline; neither a licence
// expression nor an unpinned URL can introduce replacement notice text.
import {createHash} from 'node:crypto';
import {existsSync,lstatSync,readFileSync,realpathSync} from 'node:fs';
import {basename,dirname,join} from 'node:path';
import {gunzipSync} from 'node:zlib';
import {createPinnedNoticeRecord} from './pinned-notice-record.mjs';

export const SUPPLEMENT_PINS=Object.freeze({
  'ash-vulkan':'f993c7fbb504b0585999852c7dc9a408a5539ec4a696765868ffc107437407a9',
  'dasp-sample':'a9ff2ab3d61b6cffc5fbd861136c60c6b08eba2cc56f33b28c59aea96bf91314',
  gilrs:'99f04ff4ef98f8b5b97a4044e1e288d278ebc29761eb242500a7aa7df7a9eef5',
  'gl-generator':'bc0c1572e79c13fb4938a9eb04ea0cd9f23a20b763286400abf9fa465c4ef6b4',
  'khronos-api':'f97b70dce41a0dc6049292400ff49766bdb73e9df055e11ffb97cbba262f618b',
  'meshopt-rs':'ae85c19418d5648a575c977f450258accc69bcce3dffdbf71ddac6ee1ba11c6c',
  parry:'e9ffccdca614167fc4fe0c10cd2711403a920ccbf1009a40ae722a14a849b12c',
  profiling:'fe122557744b19d57f4ccf576f2856e482e2e15b22f735d70125704cbb7dd053',
  rapier:'8c6c73f9422a212f6d1aa3a2de3f29f3164e30c35b4f4e317149dd7651f58e03',
  rspirv:'dc410745b3bb954b9361569c898e889c56730da185a6e0f0b087d9065da3d3dc',
  rstar:'9c3dc3985899fac6457fea5088e8870f23d2661886a23ad886a8e6549fbce105',
  symphonia:'dbd465f1f40f1c56f8d3ca5a1f83c1f80d2df03d9cf7f8b5349003bd45abf0b0',
  'zune-core':'59eea17141c0dd2bd88976e4ff94395ba423a3a58c81c1bb2e44f5df37c10ae8',
  'zune-jpeg':'c0dd6752aceb1edc0fe5e2ac7c7e1c48943206408ad9c388f552c685dd01ed22',
});
export const SUPPLEMENT_DIAGNOSTIC='Installed crate text is absent; exact archive-authenticated pinned upstream supplement is included. This is not a pristine-source or legal-compliance claim.';
export const SUPPLEMENT_GAP='Pinned upstream supplements preserve installed-text gaps and archive VCS dirty/unknown state; corresponding source, source-file/vendored notices and exact linked contents remain separate review.';
const check=(v,m)=>{if(!v)throw Error(m);};
const sha=b=>createHash('sha256').update(b).digest('hex');
const identity=p=>`${p.name}@${p.version}`;
const lf=b=>Buffer.from(new TextDecoder('utf-8',{fatal:true}).decode(b).replaceAll('\r\n','\n'));
export function readNoticeFile(path,cap=1<<20){
  const stat=lstatSync(path);check(!stat.isSymbolicLink()&&stat.isFile()&&stat.size<=cap,'Upstream notice input is not a bounded regular file');
  const b=readFileSync(path);check(b.length===stat.size&&b.length<=cap,'Upstream notice input changed');return b;
}
function safePath(path){check(typeof path==='string'&&path.length<=512&&path.split('/').every(p=>/^[A-Za-z0-9_.+-]+$/.test(p)&&p!=='.'&&p!=='..'&&!p.endsWith('.')),'Unsafe upstream notice path');return path;}
function checkedRecord(id,bytes){
  check(Object.hasOwn(SUPPLEMENT_PINS,id)&&sha(lf(bytes))===SUPPLEMENT_PINS[id],'Pinned upstream record authentication differs');
  const r=JSON.parse(bytes);check(r.schema==='sop-upstream-notice-supplement/1','Upstream notice record schema');return r;
}
// Reuses the same pure builder which created the original pinned records. The
// archive VCS bytes are copied verbatim; absent dirty/path fields stay unknown.
export function supplementProof(id,recordBytes,texts,vcs,locked){
  const r=checkedRecord(id,recordBytes);
  const files=r.files.map(f=>{safePath(f.path);const bytes=texts.get(f.path);check(Buffer.isBuffer(bytes),'Missing upstream notice text');return {path:f.path,bytes};});
  const packages=r.packages.map(p=>{
    check(locked.get(identity(p))===p.lockedArchiveSha256,'Upstream package differs from exact Cargo.lock');
    const bytes=vcs.get(identity(p));check(Buffer.isBuffer(bytes)&&bytes.length<=8192,'Missing/bounded archive VCS proof');
    return {name:p.name,version:p.version,lockedArchiveSha256:p.lockedArchiveSha256,actualArchiveSha256:p.lockedArchiveSha256,vcsInfo:JSON.parse(bytes)};
  });
  const proof=createPinnedNoticeRecord({repository:r.repository,commit:r.commit,packages,files});
  const expectedPackages=r.packages.map(p=>({...p,pathInVcs:p.pathInVcs??null,vcsDirty:p.vcsDirty??null}));
  check(JSON.stringify(proof.packages)===JSON.stringify(expectedPackages),'Archive VCS/path/dirty proof differs');
  check(JSON.stringify(proof.files)===JSON.stringify(r.files),'Upstream verbatim text size/hash/URL differs');
  return {repository:r.repository,commit:r.commit,packages:proof.packages,files:proof.files};
}

// No extraction to disk. Only the exact crate's regular VCS member may escape.
// The published compressed archive is hashed BEFORE bounded decompression.
export function archiveVcs(archive,pkg,checksum){
  check(archive.length<=16<<20&&sha(archive)===checksum,'Published crate archive checksum differs');
  const tar=gunzipSync(archive,{maxOutputLength:32<<20});
  const wanted=`${pkg.name}-${pkg.version}/.cargo_vcs_info.json`;
  let found=null,entries=0;
  const string=b=>b.toString('utf8').replace(/\0.*$/s,'');
  for(let offset=0;offset+512<=tar.length;){
    const h=tar.subarray(offset,offset+512);if(h.every(v=>v===0))break;
    check(++entries<=32768,'Crate archive member cap');
    const octal=b=>{const s=string(b).trim();check(/^[0-7]+$/.test(s),'Invalid archive octal field');return Number.parseInt(s,8);};
    const size=octal(h.subarray(124,136));check(Number.isSafeInteger(size)&&size<=32<<20,'Crate archive member size cap');
    let sum=0;for(let i=0;i<512;i++)sum+=i>=148&&i<156?32:h[i];
    check(octal(h.subarray(148,156))===sum,'Crate archive header checksum differs');
    const prefix=string(h.subarray(345,500)),name=(prefix?prefix+'/':'')+string(h.subarray(0,100));
    const end=offset+512+size;check(end<=tar.length,'Truncated crate archive');
    if(name===wanted){check(!found&&(h[156]===0||h[156]===48)&&size<=8192,'Archive VCS member is duplicated, linked or oversized');found=Buffer.from(tar.subarray(offset+512,end));}
    offset+=512+Math.ceil(size/512)*512;
  }
  check(found,'Published archive VCS member absent');return found;
}
// One reviewed public source header, not a reconstruction from its licence name.
// Its complete Materials permission block differs from the crate's Apache root.
const EGL_HEADER=Object.freeze({schema:'sop-source-header-notice/1',package:'khronos_api@3.1.0',
  sourcePath:'api_egl/api/egl.xml',sourceBytes:167957,sourceSha256:'523fc17745545daca85c5b107b4a4c1a23dd3de39f70e499c77249e3dd6569ec',
  sourceArchive:'https://static.crates.io/crates/khronos_api/khronos_api-3.1.0.crate',archiveSha256:'e2db585e1d738fc771bf08a151420d3ed193d9d895a36df7f6f8a9456b911ddc',
  sourceUrl:'https://docs.rs/crate/khronos_api/3.1.0/source/api_egl/api/egl.xml',
  byteStart:0,byteEnd:1219,headerSha256:'7f68df9e9bfc209471c02713e3bacbce3772552b72e0b2f5326fa9ae1c53a288',
  scope:'Verbatim reviewed source header only; exact generated/link contents, other source notices and legal release review remain separate.'});
const EGL_PATH='source-headers/egl.xml.header.txt',EGL_PROOF='source-headers/egl.xml.PROVENANCE.json';
const eglProvenance=()=>Buffer.from(JSON.stringify(EGL_HEADER,null,2)+'\n');
export function extractEglHeader(source){
  check(Buffer.isBuffer(source)&&source.length===EGL_HEADER.sourceBytes&&sha(source)===EGL_HEADER.sourceSha256,'Published EGL source size/hash differs');
  const header=Buffer.from(source.subarray(EGL_HEADER.byteStart,EGL_HEADER.byteEnd));
  check(sha(header)===EGL_HEADER.headerSha256,'Reviewed EGL header hash differs');
  return [{relative:EGL_PATH,data:header},{relative:EGL_PROOF,data:eglProvenance()}];
}
function verifyEglHeader(map,prefix){
  const header=map.get(prefix+EGL_PATH),proof=map.get(prefix+EGL_PROOF);
  check(Buffer.isBuffer(header)&&header.length===EGL_HEADER.byteEnd-EGL_HEADER.byteStart&&sha(header)===EGL_HEADER.headerSha256,'Copied EGL header size/hash differs');
  check(Buffer.isBuffer(proof)&&proof.equals(eglProvenance()),'Copied EGL source-header provenance differs');
}
// The five other native registry inputs named by khronos_api's include_bytes!.
// Source digests cover the complete XML, including bytes after the notice.
const REGISTRIES=[
  ['api/xml/gl.xml',2745540,'7dae830ddacefd2af92aef2b438ff89f90fb5496f596dec8282b212eb4fc51e3',1050,'1ee6115b416820b8633d67bdc2c430426e59042c4a98cc4bc16f65a3414da3fa'],
  ['api/xml/glx.xml',113895,'338cee03c97e78aa167dd667407ab973f4bc656c58cf9002aa54fa78b2f9ff32',1020,'07bbf34b34d181b6f905e700b1f337088ab132c258b363f941858bda22d3bfa8'],
  ['api/xml/wgl.xml',104058,'41e0a2182217b099b1628757956cb103cea9660e830f4d2f9fa07bf3a3679feb',1135,'4fced5ca2c7ce33f25aae97cbf410417a5a9d22b3f47154e05e68cc910665fc9'],
  ['api_angle/scripts/egl_angle_ext.xml',5004,'98c60fa9fe46f50dd4e101c2262b4293adeeae48a18c39ad63dc085e639b6096',334,'196d143f5e0c8bbe21963a489e9bc0fa936367469e3a75bb4334f20b4c0069b6'],
  ['api_angle/scripts/gl_angle_ext.xml',66409,'dcf1ca2ce9536bd2ea6cab6e93ce0a37821793a9ed12f280f005a3459e2905e8',333,'861be38249f0b0c76fb6b482ef5a07f4eb378390fbc5b987a2cd380e3c0abe09'],
].map(([sourcePath,sourceBytes,sourceSha256,byteEnd,headerSha256])=>{
  const stem='source-headers/'+sourcePath.split('/').at(-1);
  const proof={...EGL_HEADER,sourcePath,sourceBytes,sourceSha256,byteEnd,headerSha256,
    sourceUrl:'https://docs.rs/crate/khronos_api/3.1.0/source/'+sourcePath};
  return {proof,header:stem+'.header.txt',record:stem+'.PROVENANCE.json'};
});
const registryProof=spec=>Buffer.from(JSON.stringify(spec.proof,null,2)+'\n');
function verifyRegistryHeader(spec,data){
  check(Buffer.isBuffer(data)&&data.length===spec.proof.byteEnd&&sha(data)===spec.proof.headerSha256,
    'Registry source header differs: '+spec.proof.sourcePath);
}
export function extractRegistryHeader(sourcePath,source){
  const spec=REGISTRIES.find(s=>s.proof.sourcePath===sourcePath);
  check(spec&&Buffer.isBuffer(source)&&source.length===spec.proof.sourceBytes&&sha(source)===spec.proof.sourceSha256,
    'Published registry source differs: '+sourcePath);
  const data=Buffer.from(source.subarray(0,spec.proof.byteEnd));
  verifyRegistryHeader(spec,data);
  return [{relative:spec.header,data},{relative:spec.record,data:registryProof(spec)}];
}
function registryFiles(pkg){
  const root=dirname(pkg.manifest_path);cachedArchive(pkg); // authentic ordinary registry layout
  for(const path of [join(root,'api_egl'),join(root,'api_egl','api')])check(!lstatSync(path).isSymbolicLink()&&lstatSync(path).isDirectory(),'Linked EGL source directory refused');
  const files=extractEglHeader(readNoticeFile(join(root,EGL_HEADER.sourcePath),EGL_HEADER.sourceBytes));
  for(const {proof} of REGISTRIES){
    let dir=root;
    for(const segment of proof.sourcePath.split('/').slice(0,-1)){
      dir=join(dir,segment);
      const stat=lstatSync(dir);
      check(!stat.isSymbolicLink()&&stat.isDirectory(),'Linked registry source directory refused');
    }
    files.push(...extractRegistryHeader(proof.sourcePath,readNoticeFile(join(root,proof.sourcePath),proof.sourceBytes)));
  }
  return files;
}
// Reviewed Vulkan-Headers fragments from Ash's exact published Git submodule.
// These tiny pinned assets keep collection offline; no full registry is shipped.
const ASH_VULKAN_FILES=Object.freeze([
  {
    "path": "source-headers/LICENSE.md",
    "bytes": 458,
    "sha256": "ac24e5ea920e4318e4d02c4086ae51f53cfb03feed06c18df1019e7ada1ec7bc"
  },
  {
    "path": "source-headers/vk.xml.header.txt",
    "bytes": 165,
    "sha256": "2332cf3bd5a52ec4638926689479e04a84475b75c4a0f066b93acd20c54a0a5f"
  },
  {
    "path": "source-headers/vulkan_core.h.header.txt",
    "bytes": 339,
    "sha256": "2d9c7883bf9401efc2da9989f11dee690233cc48607f8dd27b6c12ea8d267199"
  },
  {
    "path": "source-headers/PROVENANCE.json",
    "bytes": 2359,
    "sha256": "914143a1fddb7378b5e5de5adcee2d28c39a99e304991225eef3edf63eabad34"
  }
]);
export function ashSourceHeaders(dir){
  const nested=join(dir,'source-headers');check(!lstatSync(nested).isSymbolicLink()&&lstatSync(nested).isDirectory(),'Linked Ash source-header directory refused');
  const map=new Map(ASH_VULKAN_FILES.map(f=>[f.path,readNoticeFile(join(dir,f.path))]));
  verifyAshHeaders(map,'');return ASH_VULKAN_FILES.map(f=>({relative:f.path,data:map.get(f.path)}));
}
function verifyAshHeaders(map,prefix){
  for(const f of ASH_VULKAN_FILES){const b=map.get(prefix+f.path);check(Buffer.isBuffer(b)&&b.length===f.bytes&&sha(b)===f.sha256,'Pinned Ash/Vulkan source-header text/provenance differs');}
}
const VENDOR_RECORD='VENDORED-PROVENANCE.json';
const VENDOR_PINS=new Map([
  ['khronos-api','82b5fb7a49e19cbb2c3b46702603ac2b025aae993498be5030260d7f01ed21b4'],
  ['meshopt-rs','6d268d3b20ff38d11b77b2ba9c4f75a9e224b96211c6a4ea8d81ad8927298a0b'],
  ['rspirv','01b45eaac56feaf4b60963f7023308312f142205411afe4ff65207cd92b9d68d'],
]);
function vendorFiles(id,parent,read){
  if(!VENDOR_PINS.has(id))return [];
  const data=read(VENDOR_RECORD);
  check(Buffer.isBuffer(data)&&sha(data)===VENDOR_PINS.get(id),'Pinned vendor provenance differs');
  const v=JSON.parse(data);
  check(v.sourceParent.commit===parent.commit&&v.sourceParent.repository===parent.repository&&v.sourceParent.mode==='160000','Vendor parent differs');
  return [{relative:VENDOR_RECORD,data},...v.files.map(f=>{
    const relative=safePath(f.localFile),data=read(relative);
    check(Buffer.isBuffer(data)&&data.length===f.bytes&&sha(data)===f.sha256,'Pinned vendor text differs: '+relative);
    return {relative,data};
  })];
}
function cachedArchive(pkg){
  const root=dirname(pkg.manifest_path);check(!lstatSync(root).isSymbolicLink(),'Linked registry crate root refused');
  const canonical=realpathSync(root),registry=dirname(canonical);
  check(basename(canonical)===`${pkg.name}-${pkg.version}`&&/^index\.crates\.io-[a-f0-9]{16}$/.test(basename(registry))&&basename(dirname(registry))==='src','Expected canonical crates.io source cache');
  const cache=join(dirname(dirname(registry)),'cache'),index=join(cache,basename(registry));
  for(const path of [registry,dirname(registry),cache,index])check(!lstatSync(path).isSymbolicLink()&&lstatSync(path).isDirectory(),'Linked registry cache directory refused');
  return join(index,`${pkg.name}-${pkg.version}.crate`);
}

export function collectSupplements(packages,locked,workspaceRoot,supplementRoot=workspaceRoot){
  // An isolated staged collector may supply only newly reviewed records. The
  // canonical build workspace's existing bytes always win; no mismatching
  // current record can be bypassed by a fallback copy.
  const bases=[...new Set([workspaceRoot,supplementRoot])].map(p=>join(p,'third_party')).filter(existsSync),rows=[],byPackage=new Map();
  for(const base of bases)check(!lstatSync(base).isSymbolicLink(),'Linked upstream notice root refused');
  const selected=new Map(packages.filter(p=>p.source==='registry+https://github.com/rust-lang/crates.io-index').map(p=>[identity(p),p]));
  for(const id of Object.keys(SUPPLEMENT_PINS)){
    const dir=bases.map(base=>join(base,id)).find(existsSync);if(!dir)continue;
    check(!lstatSync(dir).isSymbolicLink()&&lstatSync(dir).isDirectory(),'Linked upstream notice directory refused');
    const record=readNoticeFile(join(dir,'PROVENANCE.json'));const r=checkedRecord(id,record);
    if(!r.packages.some(p=>selected.has(identity(p))))continue;
    const texts=new Map(r.files.map(f=>[safePath(f.path),readNoticeFile(join(dir,f.path))]));
    const vcs=new Map();
    for(const p of r.packages){
      const pkg=selected.get(identity(p));
      // Current exact lock may include a nonreachable sibling in a shared
      // record. It is not silently made reachable or replaced with a fake pkg.
      check(pkg,'Shared upstream record requires its actual resolved package metadata');
      const b=readNoticeFile(cachedArchive(pkg),16<<20);
      vcs.set(identity(p),archiveVcs(b,p,locked.get(identity(p))));
    }
    const proof=supplementProof(id,record,texts,vcs,locked);
    const files=[{relative:'PROVENANCE.json',data:record},...r.files.map(f=>({relative:f.path,data:texts.get(f.path)})),
      ...r.packages.map(p=>({relative:`archives/${p.name}-${p.version}.cargo-vcs.json`,data:vcs.get(identity(p))})),
      ...(id==='khronos-api'?registryFiles(selected.get(EGL_HEADER.package)):[]),
      ...vendorFiles(id,r,path=>readNoticeFile(join(dir,path))),
      ...(id==='ash-vulkan'?ashSourceHeaders(dir):[])];
    for(const p of r.packages){check(!byPackage.has(identity(p)),'Duplicate upstream package supplement');byPackage.set(identity(p),id);}
    rows.push({id,proof,files});
  }
  return {rows,byPackage};
}

export function importSupplements(rows,map,locked){
  check(Array.isArray(rows)&&rows.length>0&&rows.length<=Object.keys(SUPPLEMENT_PINS).length,'Upstream supplement count cap');
  const byPackage=new Map(),files=[],seen=new Set();
  for(const s of rows){
    check(s&&Object.keys(s).sort().join('|')==='commit|files|id|repository'&&!seen.has(s.id),'Upstream supplement fields/duplicate');seen.add(s.id);
    const prefix=`upstream/${s.id}/`,recordBytes=map.get(prefix+'PROVENANCE.json');
    check(Buffer.isBuffer(recordBytes),'Copied upstream record absent');const r=checkedRecord(s.id,recordBytes);
    // Frozen legacy packages remain verifiable under their explicit source-file
    // gap. Newly collected packages always carry the exact authenticated pair.
    const egl=s.id==='khronos-api'&&(Array.isArray(s.files)&&s.files.some(f=>f.path===prefix+EGL_PATH||f.path===prefix+EGL_PROOF)||map.has(prefix+EGL_PATH)||map.has(prefix+EGL_PROOF));
    const registryPaths=REGISTRIES.flatMap(spec=>[spec.header,spec.record]);
    const extended=s.id==='khronos-api'&&registryPaths.some(path=>map.has(prefix+path)||Array.isArray(s.files)&&s.files.some(f=>f.path===prefix+path));
    check(!extended||egl,'Registry notices require the EGL pair');
    const hasVendor=map.has(prefix+VENDOR_RECORD)||Array.isArray(s.files)&&s.files.some(f=>f.path===prefix+VENDOR_RECORD);
    if(s.id==='khronos-api')check(hasVendor===extended,'Registry and ANGLE notices must travel together');
    const vendor=hasVendor?vendorFiles(s.id,r,path=>map.get(prefix+path)):[];
    const paths=['PROVENANCE.json',...r.files.map(f=>f.path),...r.packages.map(p=>`archives/${p.name}-${p.version}.cargo-vcs.json`),
      ...(egl?[EGL_PATH,EGL_PROOF]:[]),...(extended?registryPaths:[]),...vendor.map(f=>f.relative),
      ...(s.id==='ash-vulkan'?ASH_VULKAN_FILES.map(f=>f.path):[])];
    check(Array.isArray(s.files)&&s.files.length===paths.length,'Upstream supplement file count differs');
    for(let i=0;i<paths.length;i++){
      const f=s.files[i],path=prefix+paths[i];
      check(f&&Object.keys(f).sort().join('|')==='bytes|path|sha256'&&f.path===path,'Upstream supplement file paths differ');
      const b=map.get(path);check(Buffer.isBuffer(b)&&b.length<=1<<20&&f.bytes===b.length&&f.sha256===sha(b),'Copied upstream proof/text size/hash differs');files.push(f);
    }
    const texts=new Map(r.files.map(f=>[f.path,map.get(prefix+f.path)]));
    const vcs=new Map(r.packages.map(p=>[identity(p),map.get(prefix+`archives/${p.name}-${p.version}.cargo-vcs.json`)]));
    const proof=supplementProof(s.id,recordBytes,texts,vcs,locked);
    if(egl)verifyEglHeader(map,prefix);
    if(extended)for(const spec of REGISTRIES){
      verifyRegistryHeader(spec,map.get(prefix+spec.header));
      check(map.get(prefix+spec.record).equals(registryProof(spec)),'Registry provenance differs: '+spec.proof.sourcePath);
    }
    if(s.id==='ash-vulkan')verifyAshHeaders(map,prefix);
    check(s.repository===proof.repository&&s.commit===proof.commit,'Upstream supplement identity differs');
    for(const p of proof.packages){check(!byPackage.has(identity(p)),'Duplicate upstream package proof');byPackage.set(identity(p),s.id);}
  }
  return {byPackage,files};
}

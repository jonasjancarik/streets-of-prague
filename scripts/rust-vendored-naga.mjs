import {createHash} from 'node:crypto';
import {lstatSync,opendirSync,readFileSync,realpathSync} from 'node:fs';
import {dirname,join,relative,resolve,sep} from 'node:path';

// One reviewed fork, not a local-path dependency allowlist or licence decision.
export const NAGA = Object.freeze({name:'naga',version:'30.0.2',license:'MIT OR Apache-2.0',
  vendorPath:'rust/vendor/naga',archiveUrl:'https://crates.io/api/v1/crates/naga/30.0.2/download',
  archiveSha256:'fd0dd362bf26c0ffdd143df6da66a25d287e196eff482f117771010b207ad163'});
export const NAGA_EVIDENCE = Object.freeze(['Cargo.toml','UPSTREAM_SOURCE.json','LOCAL_CHANGES.md','RAW_DEPTH.patch']);
export const NAGA_LICENSES = Object.freeze(['LICENSE.APACHE','LICENSE.MIT']);
export const NAGA_DIAGNOSTIC = 'Locally patched vendored source; corresponding-source archive and exact linked contents require separate review.';
const PINS = Object.freeze({
  'Cargo.toml':[4383,'854986fddbcf1b7fbaa6617149594cabdc22e0f55b3404733bb03ad1d3ec0c48'],
  'UPSTREAM_SOURCE.json':[25161,'6e5a9b0244e7f397509eb5866b41f56eedafe9f8cd5a2c7fa209d51c9122f4b9'],
  'LOCAL_CHANGES.md':[593,'fe15b0baadf209369e37b60532daa1a09dc181a852fab6fa930421a2e646bb7b'],
  'RAW_DEPTH.patch':[5158,'25074a50b2b542fb30fa98f0b6ece3af132cb5f2ccfdb1680236e13a0efe7a5c'],
  'LICENSE.MIT':[1078,'dc0d97139e8205818c703741c7be7cb3b96888bd5917b8d6fc6133731e403c21'],
  'LICENSE.APACHE':[10173,'a6cba85bc92e0cff7a450b1d873c0eaa2e9fc96bf472df0247a26bec77bf3ff9'],
});
const WRITER = Object.freeze({path:'src/back/glsl/writer.rs',bytes:205722,
  sha256:'1d3d332cf7761ae84bfb0a0e9d77f202ed0cdf8e6df1e5f5279997a83e809986'});
const hash=b=>createHash('sha256').update(b).digest('hex');
const check=(v,m)=>{if(!v)throw Error(m);};
function pathParts(path){
  check(typeof path==='string'&&path.length<=512,'Unsafe vendored Naga evidence path');
  const parts=path.split('/');
  check(parts.every(p=>/^[A-Za-z0-9_.+-]+$/.test(p)&&p!=='.'&&p!=='..'&&!p.endsWith('.')),'Unsafe vendored Naga evidence path');
  return parts;
}
function normalized(bytes){
  check(Buffer.isBuffer(bytes)&&bytes.length<=1<<20,'Vendored Naga file byte cap');
  return Buffer.from(new TextDecoder('utf-8',{fatal:true}).decode(bytes).replaceAll('\r\n','\n'));
}
function authenticate(bytes,expected,label){
  const lf=normalized(bytes);
  check(lf.length===expected[0]&&hash(lf)===expected[1],`Vendored Naga ${label} authentication differs`);
  return lf;
}
function lockIdentity(bytes){
  check(Buffer.isBuffer(bytes)&&bytes.length<=4<<20,'Vendored Naga lock byte cap');
  const field=(s,n)=>s.match(new RegExp(`^${n} = "([^"\\r\\n]*)"$`,'m'))?.[1];
  const rows=bytes.toString('utf8').split(/^\[\[package\]\]\s*$/m).slice(1)
    .filter(s=>field(s,'name')===NAGA.name&&field(s,'version')===NAGA.version);
  check(rows.length===1&&field(rows[0],'source')===undefined&&field(rows[0],'checksum')===undefined,
    'Vendored Naga must be the exact path package in captured Cargo.lock');
}
function sourceRecords(evidence){
  const upstream=JSON.parse(authenticate(evidence.get('UPSTREAM_SOURCE.json'),PINS['UPSTREAM_SOURCE.json'],'upstream manifest'));
  check(upstream.name===NAGA.name&&upstream.version===NAGA.version&&upstream.archive_sha256===NAGA.archiveSha256
    &&Array.isArray(upstream.files)&&upstream.files.length===156,'Vendored Naga upstream identity differs');
  const seen=new Set();let total=0;
  return upstream.files.map(f=>{
    pathParts(f.path);check(!seen.has(f.path.toLowerCase()),'Duplicate vendored Naga source record');seen.add(f.path.toLowerCase());
    check(Number.isSafeInteger(f.bytes)&&f.bytes>=0&&f.bytes<=1<<20&&/^[a-f0-9]{64}$/.test(f.sha256),'Vendored Naga source record differs');
    total+=f.bytes;check(total<=8<<20,'Vendored Naga source byte cap');
    return f.path===WRITER.path?WRITER:f;
  });
}
// Pure counterpart for package import: authenticate the verbatim copied evidence
// without consulting any local checkout or trusting exported source URLs/paths.
export function nagaProvenance(evidence,lock){
  lockIdentity(lock);
  for(const name of [...NAGA_EVIDENCE,...NAGA_LICENSES])authenticate(evidence.get(name),PINS[name],name);
  const records=sourceRecords(evidence);
  return {vendor_path:NAGA.vendorPath,upstream_archive_sha256:NAGA.archiveSha256,
    normalization:'CRLF-to-LF authentication; distributed files are verbatim',
    verified_source_files:records.length,source_tree_sha256_lf:hash(Buffer.from(JSON.stringify(records))),
    modified_files:[WRITER]};
}
export function authenticatedNaga(pkg,workspace,lock,meter){
  check(pkg.source===null&&pkg.name===NAGA.name&&pkg.version===NAGA.version&&pkg.license===NAGA.license,
    'Nonworkspace local dependency is not the authenticated vendored Naga');
  const base=realpathSync(workspace),expected=join(base,'vendor','naga','Cargo.toml');
  check(resolve(pkg.manifest_path)===expected,'Vendored Naga manifest is not the canonical workspace path');
  let at=base;
  for(const part of ['vendor','naga','Cargo.toml']){
    at=join(at,part);const st=lstatSync(at);
    check(!st.isSymbolicLink()&&(part==='Cargo.toml'?st.isFile():st.isDirectory()),'Vendored Naga source link/nonregular path refused');
  }
  check(realpathSync(pkg.manifest_path)===expected,'Vendored Naga manifest alias refused');
  const root=dirname(expected),evidence=new Map();
  function read(path){
    let at=root;const parts=pathParts(path);
    for(const [i,p]of parts.entries()){
      at=join(at,p);const st=lstatSync(at);
      check(!st.isSymbolicLink()&&(i===parts.length-1?st.isFile():st.isDirectory()),'Vendored Naga source link/nonregular path refused');
    }
    const st=lstatSync(at);check(st.size<=1<<20,'Vendored Naga source file byte cap');
    const bytes=readFileSync(at);check(bytes.length===st.size,'Vendored Naga source changed during read');return bytes;
  }
  for(const path of [...NAGA_EVIDENCE,...NAGA_LICENSES])evidence.set(path,read(path));
  const provenance=nagaProvenance(evidence,lock),records=sourceRecords(evidence);
  const allowed=new Set([...records.map(f=>f.path),...NAGA_EVIDENCE]);
  let count=0;
  function scan(dir,depth){
    check(depth<=16,'Vendored Naga directory depth cap');const h=opendirSync(dir);
    try{for(;;){const entry=h.readSync();if(!entry)break;
      check(++count<=4096&&++meter.entries<=262144,'Vendored Naga source entry cap');
      const path=join(dir,entry.name),st=lstatSync(path);check(!st.isSymbolicLink(),'Vendored Naga source link refused');
      if(st.isDirectory())scan(path,depth+1);
      else check(st.isFile()&&allowed.has(relative(root,path).split(sep).join('/')),'Unrecorded vendored Naga source input');
    }}finally{h.closeSync();}
  }
  scan(root,0);
  for(const f of records)authenticate(read(f.path),[f.bytes,f.sha256],f.path);
  return {root,evidence,provenance};
}

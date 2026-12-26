// Stage the complete Prague map in a new directory. Never patch the input
// tiles or copy an old passage bank under changed metadata.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import fs from 'node:fs';
import {join,resolve} from 'node:path';
import {gunzipSync} from 'node:zlib';
import {execFileSync} from 'node:child_process';

const root=resolve(import.meta.dirname,'..'),source=join(root,'public/data/praha_now');
const [layerPath,destination,prepared,...rest]=process.argv.slice(2);
assert(layerPath&&destination&&!rest.length,'supply UTILITY_JSON NEW_OUTPUT_DIR [PREPARED_PASSAGE_DIR]');
const out=resolve(destination),sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const raw=fs.readFileSync(layerPath),layer=JSON.parse(raw);
assert.equal(sha(fs.readFileSync(join(source,'index.json'))),'72930072310bf5abf64e0d103c6220e07510b0f34168966f73287c5b1153a1be');
assert.deepEqual(layer.processing,[sha(fs.readFileSync(join(root,'pipeline/ipr_utility.py')))]);
// Exclude local cache paths and timestamps from the canonical layer identity.
assert.equal(sha(JSON.stringify([layer.tile,layer.tiles,layer.signals])),'a4528a625913c7cb96814aa21e1762d02210a79da98528bd0ec4b891b2489c9d');
const banks=['49_62','51_62','64_51','64_52'];
const seen=new Set(),pending=new Set(),digest=createHash('sha256');
let rows=0,files=0;
const disk=fs.statfsSync(root);
assert(disk.bavail*disk.bsize>28*2**30,'preserve 25 GiB free after staging');
assert(!out.toLowerCase().startsWith(source.toLowerCase()),'output must be outside the source map');
fs.mkdirSync(out);
function stage(dir){
  for(const entry of fs.readdirSync(join(source,dir),{withFileTypes:true}).sort((a,b)=>a.name<b.name?-1:a.name>b.name?1:0)){
    const name=dir+entry.name,path=join(out,name);
    if(entry.isDirectory()){fs.mkdirSync(path);stage(name+'/');continue;}
    assert(entry.isFile(),name);
    if(name.endsWith('.passages.bin.gz'))continue;
    if(name.endsWith('.passages.json.gz')){pending.add(name);continue;}
    const key=/^tiles\/(\d+_\d+)\.json$/.exec(name)?.[1];
    let bytes=fs.readFileSync(join(source,name));
    if(key&&layer.tiles[key]){
      const tile=JSON.parse(bytes),marks=layer.tiles[key];
      assert.equal(tile.i+'_'+tile.j,key);
      assert(!Object.hasOwn(tile,'utility'),'unexpected utility layer in '+name);
      const end=bytes.lastIndexOf(125);
      bytes=Buffer.concat([bytes.subarray(0,end),Buffer.from(',"utility":'+JSON.stringify(marks)),bytes.subarray(end)]);
      assert.deepEqual(JSON.parse(bytes),{...tile,utility:marks});
      rows+=marks.length;seen.add(key);
    }
    fs.writeFileSync(path,bytes,{flag:'wx'});
    digest.update(name).update(sha(bytes));files++;
  }
}
stage('');
assert.equal(seen.size,Object.keys(layer.tiles).length);
assert.deepEqual(pending,new Set(banks.map(k=>'tiles/'+k+'.passages.json.gz')));
if(!prepared)execFileSync(process.execPath,[join(root,'scripts/rust-prepare-passages.mjs'),'--data',out,'--out',out,...banks.flatMap(k=>['--tile',k])],{stdio:'inherit'});
const hashes={};
for(const name of pending){
  const decode=bytes=>JSON.parse(gunzipSync(bytes,{maxOutputLength:32*1024*1024}));
  const bytes=fs.readFileSync(join(prepared??out,name));
  const old=decode(fs.readFileSync(join(source,name))),current=decode(bytes);
  if(current.format==='source_passages_v5'){
    const descriptor=fs.readFileSync(join(root,'rust/crates/sop-world/src/passages/streamed.rs'),'utf8');
    const native=fs.readFileSync(join(root,'rust/crates/sop-world/src/passages.rs'),'utf8');
    assert(descriptor.includes('const UPSTREAM_DIGEST: &str = "'+current.source_digest+'";') ||
      native.includes('const RUST_PRODUCER: &str = "'+current.source_digest+'";'));
    const sources=Object.entries(current.source_hashes).sort(([a],[b])=>a.localeCompare(b));
    assert.equal(sha(JSON.stringify(sources)),current.source_digest);
    for(const [key,digest] of sources){
      const raw=fs.readFileSync(join(root,key));
      assert.equal(sha(key.endsWith('.glb')?raw:raw.toString('utf8').replaceAll('\r\n','\n')),digest);
    }
    for(const [key,expected] of Object.entries(current.input_hashes))assert.equal(sha(fs.readFileSync(join(out,key))),expected);
    assert.deepEqual(current.raw_passages,old.raw_passages);
    assert.deepEqual(current.tile,old.tile);
    assert.equal(current.ipr_triangles,old.ipr_triangles);
    if(prepared){
      // v5 includes neighbouring wall hits. Recreate these exact staged
      // dependencies independently before accepting a supplied bank.
      execFileSync(process.execPath,[join(root,'scripts/rust-prepare-passages.mjs'),'--data',out,'--out',out,'--tile',current.tile.join('_')],{stdio:'inherit'});
      assert.deepEqual(decode(fs.readFileSync(join(out,name))),current);
    }
    if(current.packed){
      const binary=name.replace('.json.gz','.bin.gz');
      assert.equal(sha(fs.readFileSync(join(out,binary))),current.packed.digest);
      if(prepared)assert.equal(sha(fs.readFileSync(join(prepared,binary))),current.packed.digest);
      files++;
    }
    hashes[name]=sha(fs.readFileSync(join(out,name)));files++;
    continue;
  }
  if(current.format==='source_passages_v3'){
    const canonical=decode(fs.readFileSync(join(root,'rust/assets/passages-e0af0444',name)));
    const descriptor=fs.readFileSync(join(root,'rust/crates/sop-world/src/passages/upstream.rs'),'utf8');
    assert(descriptor.includes('const UPSTREAM_DIGEST: &str = "'+current.source_digest+'";'));
    assert.equal(sha(JSON.stringify(Object.entries(current.source_hashes).sort(([a],[b])=>a.localeCompare(b)))),current.source_digest);
    for(const [key,digest] of Object.entries(current.source_hashes)){
      const raw=fs.readFileSync(join(root,key));
      assert.equal(sha(key.endsWith('.glb')?raw:raw.toString('utf8').replaceAll('\r\n','\n')),digest);
    }
    for(const [key,expected] of Object.entries(canonical.input_hashes)){
      assert.equal(sha(fs.readFileSync(join(source,key))),expected);
      canonical.input_hashes[key]=sha(fs.readFileSync(join(out,key)));
    }
    assert.deepEqual(current,canonical,'upstream passage content changed in '+name);
    if(prepared)fs.writeFileSync(join(out,name),bytes,{flag:'wx'});
    hashes[name]=sha(bytes);files++;
    continue;
  }
  if(current.format==='source_passages_v2'){
    const sources=Object.entries(current.source_hashes).sort(([a],[b])=>a.localeCompare(b));
    const descriptor=fs.readFileSync(join(root,'rust/crates/sop-world/src/passages/descriptor.rs'),'utf8');
    assert.equal(sha(JSON.stringify(sources)),current.source_digest);
    assert(descriptor.includes('const SOURCE_DIGEST: &str = "'+current.source_digest+'";'));
    for(const [key,digest] of sources){
      assert.equal(sha(fs.readFileSync(join(root,key),'utf8').replaceAll('\r\n','\n')),digest);
    }
    // These four original tiles have no landmark exclusions. Account for
    // the new provenance and still compare the entire decoded payload.
    old.format=current.format;
    old.source_hashes=current.source_hashes;
    old.source_digest=current.source_digest;
    old.input_hashes['landmarks.json']=sha(fs.readFileSync(join(source,'landmarks.json')));
  }
  for(const [key,expected] of Object.entries(old.input_hashes)){
    assert.equal(sha(fs.readFileSync(join(source,key))),expected);
    old.input_hashes[key]=sha(fs.readFileSync(join(out,key)));
  }
  assert.deepEqual(current,old,'passage content changed in '+name);
  if(prepared)fs.writeFileSync(join(out,name),bytes,{flag:'wx'});
  hashes[name]=sha(bytes);files++;
}
execFileSync(process.execPath,[join(root,'scripts/rust-source-charles-lamps.mjs'),'--check',out],{cwd:root});
execFileSync(process.execPath,[join(root,'scripts/rust-prepare-memorial-lawn.mjs'),'--check','--survey='+out],{cwd:root});
console.log(JSON.stringify({files,rows,tiles:seen.size,layer:sha(raw),nonPassageFiles:digest.digest('hex'),passages:hashes}));

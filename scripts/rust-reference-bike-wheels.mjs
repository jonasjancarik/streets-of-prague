// CPU-only semantic tagging through the actual Source factories. No Source edits.
import {registerHooks} from 'node:module';
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),digest=b=>createHash('sha256').update(b).digest();
const allCycles=process.argv.includes('--moto'),wheelGeometry={};
globalThis.__sopWheelGeometry=(kind,front,rear,radius)=>{wheelGeometry[kind]=[front,rear,radius];};
function once(s,a,b){if(s.split(a).length!==2)throw Error('Source semantic hook moved: '+a);return s.replace(a,b);}
registerHooks({load(url,context,next){if(!url.endsWith('.ts'))return next(url,context);let s=readFileSync(new URL(url),'utf8').replaceAll('\r\n','\n').replaceAll('import.meta.env','({})');
 if(url.endsWith('/figures.ts'))s=once(s,"      return g;\n    });", "      g.setAttribute('wheel',new THREE.BufferAttribute(Float32Array.from({length:p.count},(_,i)=>material.name==='Tyre'?(p.getX(i)>0?1:2):0),1));\n      return g;\n    });");
 if(url.endsWith('/car.ts'))s=once(s,"    g.setAttribute('painted', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count), 1));","    g.setAttribute('painted', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count), 1));\n    g.setAttribute('wheel',new THREE.BufferAttribute(new Float32Array(g.attributes.position.count),1));");
 if(url.endsWith('/twoWheelerStreet.ts')){
 s=once(s,'  function add(g: THREE.BufferGeometry, colour: string) {','  let wheelTag=0;\n  function add(g: THREE.BufferGeometry, colour: string) {');
 s=once(s,'    parts.push(g);',"    g.setAttribute('wheel',new THREE.Float32BufferAttribute(new Float32Array(count).fill(wheelTag),1));\n    parts.push(g);");
 s=once(s,'\n  for (const x of [rear, front]) {','\n  for (const x of [rear, front]) { wheelTag=x===front?1:2;');
 s=once(s,'  const driveZ =','  wheelTag=0;\n  const driveZ =');
 if(allCycles){
 s=once(s,'  const rear = moto ? -.7 : -.52, front = moto ? .72 : .53;','  const rear = moto ? -.7 : -.52, front = moto ? .72 : .53;\n  globalThis.__sopWheelGeometry(type,front,rear,y);');
 s=once(s,"      box(x + .083, y + .085, -.071, .067, .075, .035, '#73574e');","      wheelTag=0; box(x + .083, y + .085, -.071, .067, .075, .035, '#73574e'); wheelTag=x===front?1:2;");
 s=once(s,'    for (const x of [rear, front]) {','    for (const x of [rear, front]) { wheelTag=x===front?1:2;');
 s=once(s,'    const fender =','    wheelTag=0;\n    const fender =');
 }

 }
 return {format:'module',shortCircuit:true,source:ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
globalThis.location??={search:''};globalThis.self??=globalThis;
if(!globalThis.localStorage)Object.defineProperty(globalThis,'localStorage',{value:{getItem:()=>null,setItem:()=>{}},configurable:true});
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
const C=await import('../src/car.ts'),F=await import('../src/figures.ts'),T=await import('three');
const model=f=>'data:model/gltf-binary;base64,'+readFileSync(new URL('public/'+f,root)).toString('base64');
await C.loadCars(model('cars.glb'));C.useKit(await F.loadKit(model('figures.glb')));T.TextureLoader.prototype.load=function(){return new T.Texture();};
const ridden=process.argv.includes('--ridden');if(allCycles&&!ridden)throw Error('--moto requires --ridden all genuine layouts');
const boxes=ridden?[undefined,'#d70f64','#2fbf71','#0a9fdc']:[undefined];
const kinds=allCycles?['bike','moto']:['bike'];
const keys=kinds.flatMap(type=>boxes.flatMap(box=>{const key=box?type+'|box:'+box:type;return[key,key+'|fitted'];}));
const pool=new C.CarPool(new T.Scene());pool.prepare(kinds.flatMap(type=>boxes.map(box=>({type,box}))));
const old=gunzipSync(readFileSync(new URL('rust/assets/cycles-v1.bin.gz',root)));let at=16+6*32;const chunks=[Buffer.from(allCycles?'SOPCYW03':ridden?'SOPCYW02':'SOPCYW01')],records=[];
for(const key of keys){
 const g=pool.meshes.get(key)?.[0]?.geometry;if(!g)throw Error('actual Bike layout absent');
 const count=old.readUInt32LE(at+4),ni=old.readUInt32LE(at+8);at+=12;
 const p=g.getAttribute('position'),n=g.getAttribute('normal'),c=g.getAttribute('color'),a=g.getAttribute('painted'),w=g.getAttribute('wheel'),ix=g.getIndex();
 if(p.count!==count||ix.count!==ni||!w||w.count!==count)throw Error('geometry/count changed');
 const bytes=Buffer.alloc(count*40+ni*4),tags=Buffer.alloc(count),counts=[0,0,0];
 for(let i=0;i<count;i++){const vals=[p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),c.getX(i),c.getY(i),c.getZ(i),a.getX(i)];vals.forEach((v,j)=>bytes.writeFloatLE(v,i*40+j*4));const tag=w.getX(i);if(![0,1,2].includes(tag))throw Error('tag');tags[i]=tag;counts[tag]++;}
 for(let i=0;i<ni;i++)bytes.writeUInt32LE(ix.getX(i),count*40+i*4);
 if(!bytes.equals(old.subarray(at,at+bytes.length)))throw Error('Source expanded attributes/index order changed '+key);at+=bytes.length;
 const tris=[0,0,0];for(let i=0;i<ni;i+=3){const t=tags[ix.getX(i)];if(tags[ix.getX(i+1)]!==t||tags[ix.getX(i+2)]!==t)throw Error('mixed semantic triangle');tris[t]++;}
 if(counts.some(n=>n===0))throw Error('missing real wheel/frame');const h=Buffer.alloc(4);h.writeUInt32LE(count);chunks.push(h,tags);records.push({key,vertices:count,indices:ni,counts,triangles:tris,geometrySha256:digest(bytes).toString('hex'),vertexSha256:digest(bytes.subarray(0,count*40)).toString('hex'),indexSha256:digest(bytes.subarray(count*40)).toString('hex'),wheelRadii:[1,2].map(tag=>{let r=0;for(let i=0;i<count;i++)if(tags[i]===tag)r=Math.max(r,Math.hypot(p.getX(i)/1.35-(allCycles?wheelGeometry[key.startsWith('moto')?'moto':'bike'][tag===1?0:1]:(tag===1?.53:-.52)),p.getY(i)/1.35-(allCycles?wheelGeometry[key.startsWith('moto')?'moto':'bike'][2]:.334)));if(Math.abs(r-(allCycles?wheelGeometry[key.startsWith('moto')?'moto':'bike'][2]:.334))>1e-6)throw Error('actual canonical tyre radius changed');return r;})});
}
const raw=Buffer.concat(chunks),encoded=gzipSync(raw,{level:9}),manifest={schema:allCycles?'SOPCYW03':ridden?'SOPCYW02':'SOPCYW01',...(allCycles?{wheelGeometry}:{} ),producer:'actual figures.vehicle Tyre + twoWheelerStreet rim/spoke loop; same exact original cycles-v1 arrays',records,decodedBytes:raw.length,encodedBytes:encoded.length,sha256:digest(raw).toString('hex'),encodedSha256:digest(encoded).toString('hex')};
const desc='// Generated by scripts/rust-reference-bike-wheels.mjs; actual Source semantic producers.\n'+
'#[rustfmt::skip]\npub(super) const ENCODED_SHA256:[u8;32]='+JSON.stringify([...digest(encoded)])+';\n'+
'#[rustfmt::skip]\npub(super) const DECODED_SHA256:[u8;32]='+JSON.stringify([...digest(raw)])+';\n'+
'pub(super) const DECODED_BYTES:usize='+raw.length+';\n'+
(allCycles?'#[rustfmt::skip]\npub(super) const WHEEL_GEOMETRY:[[f64;3];2]='+JSON.stringify([wheelGeometry.bike,wheelGeometry.moto])+';\n':'')+
'#[rustfmt::skip]\npub(super) const GEOMETRY_SHA256:[[[u8;32];2];'+keys.length+']='+JSON.stringify(records.map(r=>[r.vertexSha256,r.indexSha256].map(h=>[...Buffer.from(h,'hex')])))+';\n';
const stem=allCycles?'cycle-wheels-v3':ridden?'bike-wheels-v2':'bike-wheels-v1',descriptor=allCycles?'cycles_ridden_wheels_v3_descriptor':ridden?'cycles_ridden_wheels_descriptor':'cycles_wheels_descriptor';
for(const[file,bytes]of [[`rust/assets/${stem}.bin.gz`,encoded],[`rust/assets/${stem}.json`,Buffer.from(JSON.stringify(manifest,null,2)+'\n')],[`rust/crates/sop-world/src/models/${descriptor}.rs`,Buffer.from(desc)]]){const path=new URL(file,root);if(process.argv.includes('--check')){const prior=readFileSync(path),actual=/\.(rs|json)$/.test(file)?Buffer.from(prior.toString().replaceAll('\r\n','\n')):prior;if(!actual.equals(bytes))throw Error('stale '+file);}else writeFileSync(path,bytes);}
console.log(JSON.stringify(manifest));

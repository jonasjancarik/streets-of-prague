// Complete Source StopSign Canvas bank, four signs per GPU-disabled CPU batch.
// Metadata and compressed image ranges stay separate; no all-map RGBA residency.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,openSync,writeSync,closeSync,renameSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=resolve(import.meta.dirname,'..');
const inputPath=resolve(root,process.argv[2]??'.codex-attachments/stop-signs-input-v2.json');
const out=resolve(root,process.argv[3]??'.codex-attachments/cache/stop-bank-v2');
const hash=b=>createHash('sha256').update(b).digest('hex');
const codeHash=p=>hash(Buffer.from(readFileSync(p,'utf8').replace(/\r\n/g,'\n')));
const inputBytes=readFileSync(inputPath);assert(inputBytes.length<=8*1024*1024);
const input=JSON.parse(inputBytes);assert(input.version===2&&input.map==='praha_now');
const tram=input.mode==='tram';
if(tram){
 assert(process.argv[3],'provide a fresh tram bank output directory');
 if(input.catalog_sha256==='a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd') assert.equal(hash(inputBytes),'e278299145de0c6e197deaf02194492741cf5bc871a10891c19025c094d76f73');
 else assert.equal(hash(inputBytes),'aa00dd45bdd66dc0a4059eb8d22d173ac3c202b58edbd39fa06945ca93049ad4');
}else assert(input.mode===undefined || input.mode==='bus');
const profiles=tram?new Map([['a7c1c569654baad9d119376e04a91651e0a08d99347a21369aba08b9d0ce5dbd',620],['7a03cd482a0f20f4373db204cb29714cb092d74a4d1f1d34fab548b4e87227f4',620]]):new Map([
 ['7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d',3127],
 ['9ee9e288a6cfdfa9f3c326fc1c8177a21c48646af1f34b23179684ed70f422a9',3102],
 ['bbe39c8eb813340cff831931e6bec3de3b76f88f9f1d6408133640680f9ea8c4',3099],
]);
assert.equal(input.signs.length,profiles.get(input.catalog_sha256));
for(const [i,s]of input.signs.entries()){
 assert.equal(s.key,i);assert(s.descriptor.name.length<=192&&s.descriptor.routes.length<=32);
 assert.equal(hash(Buffer.from(JSON.stringify(s.descriptor))),s.descriptor_sha256);
 for(const r of s.descriptor.routes)assert(r.ref.length<=16&&r.to.length<=192&&r.preceding.length<=4&&r.following.length<=5&&[...r.preceding,...r.following].every(s=>s.length<=192));
}
const source=readFileSync(join(root,'src/stopSign.ts'),'utf8'),ast=ts.createSourceFile('stopSign.ts',source,ts.ScriptTarget.Latest,true);
const stripped=ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(ast)).join('\n');
const entry=`import * as THREE from 'three';
import {mergeGeometries} from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import {worn,POLE_WEAR} from './src/wear.ts';
const unavailable=new Proxy({}, {get(){throw Error('CPU stop bank cannot register physics');}});
const posts=unavailable,looseFurniture=unavailable,crash=()=>{throw Error('CPU stop bank cannot crash');};
${stripped}
globalThis.exportStops=async(inputs)=>{
 await document.fonts.ready;
 const encoded=bytes=>{let s='';for(let i=0;i<bytes.length;i+=32768)s+=String.fromCharCode(...bytes.subarray(i,i+32768));return btoa(s);};
 const textures=[],seen=new Map(),signs=[];
 const record=(t,role)=>{if(seen.has(t))return seen.get(t);const c=t.image,a=c.getContext('2d').getImageData(0,0,c.width,c.height).data,id=textures.length;seen.set(t,id);textures.push({role,width:c.width,height:c.height,rgba:encoded(a),source:{color_space:t.colorSpace,anisotropy:t.anisotropy,flip_y:t.flipY,premultiply_alpha:t.premultiplyAlpha,wrap_s:t.wrapS,wrap_t:t.wrapT,min_filter:t.minFilter,mag_filter:t.magFilter,generate_mipmaps:t.generateMipmaps}});return id;};
 for(const item of inputs){const d=item.descriptor,routes=d.routes.map(r=>({...r,preceding:[...r.preceding],following:[...r.following]})),s=new StopSign('${tram?'tram':'bus'}',d.name,0,routes,d.platform??undefined);const [pole,top,label]=s.mapView.children,[frame,inserts]=s.streetView.children;const icon=record(top.material.map,'bus_icon'),distant=record(inserts.material.map,'bus_distant'),name=record(label.material.map,'label');s.view(true,0,0);const printed=record(inserts.material.map,'print');signs.push({key:item.key,descriptor_sha256:item.descriptor_sha256,print:printed,label:name,icon,distant});s.printed.map.dispose();s.printed.dispose();}
 for(const m of names.values()){m.map.dispose();m.dispose();}names.clear();
 return{textures,signs,three:THREE.REVISION};
};`;
const threeUrl=new URL(import.meta.resolve('three'));
const modules=new Map([
 ['/entry.js',ts.transpileModule(entry,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText],
 ['/three.js',readFileSync(threeUrl,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',threeUrl),'utf8')],
 ['/merge.js',readFileSync(new URL('../examples/jsm/utils/BufferGeometryUtils.js',threeUrl),'utf8')],
 ['/src/wear.ts',ts.transpileModule(readFileSync(join(root,'src/wear.ts'),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText],
]);
assert([...modules.values()].reduce((n,s)=>n+Buffer.byteLength(s),0)<=8*1024*1024);
mkdirSync(out,{recursive:true});const imagesPath=join(out,'stop-images-v2.bin'),fd=openSync(imagesPath+'.pending','wx');
let browser,offset=0,rawBytes=0,icon,distant;const images=[],signs=[],dedup=new Map();
const deadline=Date.now()+10*60*1000,check=()=>assert(Date.now()<deadline,'whole CPU stop bank export deadline');
try{
 const temp=join(out,'chrome');mkdirSync(temp,{recursive:true});
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:temp,TMP:temp}});
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.route('http://stop-bank.invalid/**',async route=>{const p=new URL(route.request().url()).pathname;if(p==='/')return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js","three/examples/jsm/utils/BufferGeometryUtils.js":"/merge.js"}}</script><script type="module" src="/entry.js"></script>'});if(p==='/favicon.ico')return route.fulfill({status:204,body:''});assert(modules.has(p),'unexpected CPU stop module request');return route.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(p)});});
 await page.goto('http://stop-bank.invalid/',{waitUntil:'domcontentloaded',timeout:30000});await page.waitForFunction(()=>typeof exportStops==='function',undefined,{timeout:30000});
 for(let first=0;first<input.signs.length;first+=4){check();const result=await page.evaluate(rows=>exportStops(rows),input.signs.slice(first,first+4));assert.equal(result.three,'187');assert.equal(errors.length,0);const ids=[];
  for(const t of result.textures){const dims=t.role==='bus_icon'?[64,64]:t.role==='label'?[256,48]:[320,1024];assert.deepEqual([t.width,t.height],dims);const s=t.source;assert(s.color_space==='srgb'&&s.anisotropy===4&&s.flip_y&&!s.premultiply_alpha&&s.wrap_s===1001&&s.wrap_t===1001&&s.min_filter===1008&&s.mag_filter===1006&&s.generate_mipmaps);const raw=Buffer.from(t.rgba,'base64');assert.equal(raw.length,t.width*t.height*4);const native=Buffer.alloc(raw.length),row=t.width*4;for(let y=0;y<t.height;y++)raw.copy(native,(t.height-1-y)*row,y*row,(y+1)*row);const sha=hash(native),key=t.role+':'+sha;
   let id=dedup.get(key);if(id===undefined){const compressed=gzipSync(native,{level:9});assert(compressed.length<=256*1024);id=images.length;images.push({role:t.role,width:t.width,height:t.height,offset,bytes:compressed.length,decoded_bytes:native.length,sha256:sha,compressed_sha256:hash(compressed)});dedup.set(key,id);writeSync(fd,compressed);offset+=compressed.length;rawBytes+=native.length;assert(offset<=256*1024*1024&&images.length<=6220);}ids.push(id);
  }
  for(const s of result.signs){const actual={key:s.key,descriptor_sha256:s.descriptor_sha256,print:ids[s.print],label:ids[s.label]};signs.push(actual);icon??=ids[s.icon];distant??=ids[s.distant];assert.equal(icon,ids[s.icon]);assert.equal(distant,ids[s.distant]);}
  if(first%200===0)console.log(JSON.stringify({completed:Math.min(first+4,input.signs.length),total:input.signs.length,compressed_bytes:offset,gpu:false}));
 }
 closeSync(fd);renameSync(imagesPath+'.pending',imagesPath);
 const sources=['src/stopSign.ts','src/wear.ts','src/webgpu/wear.ts'].map(path=>({path,sha256:codeHash(join(root,path))}));
 const metadata={version:2,...(tram?{mode:'tram',input_sha256:hash(inputBytes)}:{}),map:input.map,catalog_sha256:input.catalog_sha256,geometry_sha256:hash(readFileSync(join(root,'rust/assets/stop-signs-geometry-v1.bin'))),generator_sha256:codeHash(import.meta.filename),sources,three:'187',images_file:'stop-images-v2.bin',images_bytes:offset,images,signs,icon,distant,browser:{version:browser.version()},raw_unique_bytes:rawBytes,qualification:'Complete actual Source StopSign Canvas/geometry, GPU-disabled CPU batches; standing pictures, no post/physics or GPU acceptance.'};
 const bytes=Buffer.from(JSON.stringify(metadata));assert(bytes.length<=8*1024*1024);writeFileSync(join(out,'stop-bank-v2.json'),bytes,{flag:'wx'});
 const arr=s=>'['+[...Buffer.from(s,'hex')].join(',')+']';writeFileSync(join(out,'stop_bank_descriptor.rs'),'// Complete actual Source StopSign bank exporter identity.\n'+`pub const GENERATOR_HASH:[u8;32]=${arr(metadata.generator_sha256)};\n`);
 writeFileSync(join(out,'receipt.json'),JSON.stringify({passed:true,signs:signs.length,images:images.length,compressed_bytes:offset,metadata_bytes:bytes.length,raw_unique_bytes:rawBytes,metadata_sha256:hash(bytes),gpu:false},null,2));console.log(JSON.stringify({passed:true,output:out,signs:signs.length,compressed_bytes:offset,metadata_bytes:bytes.length,raw_unique_bytes:rawBytes,gpu:false}));
}catch(error){try{closeSync(fd);}catch{}writeFileSync(join(out,'failed.json'),JSON.stringify({passed:false,completed:signs.length,error:String(error),gpu:false}));throw error;}
finally{await browser?.close();}

// CPU only: execute the original Three builders. No browser, Canvas or GPU.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {registerHooks} from 'node:module';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root));
const hash=b=>createHash('sha256').update(b).digest('hex');
registerHooks({load(url,ctx,next){
  if(!url.endsWith('.ts'))return next(url,ctx);
  // Import only the five geometry helpers used by terraceFurniture. The full
  // furniture catalogue pulls in the browser's map loader and Vite settings.
  const source=url===new URL('src/furnitureModels.ts',root).href
    ? "export {box,join,rod} from './furnitureParts.ts'; export {slat,spun} from './parkFurniture.ts';"
    : ts.transpileModule(readFileSync(new URL(url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  return {format:'module',shortCircuit:true,source};
}});
const THREE=await import('three');
const {terraceFurniture}=await import('../src/terraceFurniture.ts');
const source=read('src/terraces.ts').toString();
const shape=source.slice(source.indexOf('function shape()'),source.indexOf('const _p'));
assert(shape.startsWith('function shape()'));
const overview=new Function('THREE',ts.transpileModule(shape,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText+';return shape()')(THREE);
const {furniture,cloth}=terraceFurniture();
const {settings}=await import('./rust-cafe-settings.mjs');
const {join}=await import('../src/furnitureParts.ts');
const {menu,pair}=settings();
assert.equal(furniture.attributes.position.count,8340);
const menuEnd=8340+menu.attributes.position.count;
const frame=join([furniture,menu,pair]);
const meshes=[frame,cloth,overview],counts=[frame.attributes.position.count,240,390],strides=[44,36,36];
const buffers=meshes.map((g,n)=>{assert.equal(g.index,null);assert.equal(g.attributes.position.count,counts[n]);const names=n===0?['position','normal','color','uv']:['position','normal','color'];assert.deepEqual(Object.keys(g.attributes).sort(),[...names].sort());const out=Buffer.alloc(counts[n]*strides[n]);for(let i=0;i<counts[n];i++){let at=i*strides[n];for(const name of names){const a=g.attributes[name];assert.equal(a.count,counts[n]);for(let k=0;k<a.itemSize;k++){const v=a.array[i*a.itemSize+k];assert(Number.isFinite(v));out.writeFloatLE(v,at);at+=4;}}}return out;});
const payload=Buffer.concat(buffers),sourceFiles=['scripts/rust-cafe-settings.mjs','src/furnitureParts.ts','src/parkFurniture.ts','src/furnitureModels.ts','src/terraceFurniture.ts','src/terraces.ts'];
// All original chairs, cloth and overview triangles must stay byte-identical.
assert.equal(hash(Buffer.concat([buffers[0].subarray(0,8340*44),...buffers.slice(1)])),
  'ef6518dbab62bebb2d280e49dbc3f1a89186225bc90e656dfe8b7c5f9c533a6b');
const sourceHash=p=>hash(read(p).toString().replaceAll('\r\n','\n'));
const metadata={format:'sop-terraces-v1',three_revision:THREE.REVISION,counts,strides,menu_end:menuEnd,payload_bytes:payload.length,payload_sha256:hash(payload),source_hashes:Object.fromEntries(sourceFiles.map(p=>[p,sourceHash(p)])),generator_sha256:sourceHash('scripts/rust-generate-terraces.mjs'),atlas:{file:'public/furniture-surfaces.webp',encoded_bytes:read('public/furniture-surfaces.webp').length,sha256:hash(read('public/furniture-surfaces.webp')),width:512,height:512,color_space:'srgb',flip_y:true,wrap_s:'clamp',wrap_t:'clamp',anisotropy:4,mipmaps:true}};
const json=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(16);header.write('SOPTERR1');header.writeUInt32LE(1,8);header.writeUInt32LE(json.length,12);const decoded=Buffer.concat([header,json,payload]);assert(decoded.length<576*1024);const encoded=gzipSync(decoded,{level:9});
writeFileSync(new URL('rust/assets/terraces-v1.bin.gz',root),encoded);
writeFileSync(new URL('rust/assets/terraces-v1.json',root),JSON.stringify({...metadata,decoded_bytes:decoded.length,decoded_sha256:hash(decoded),encoded_bytes:encoded.length},null,2)+'\n');
console.log(JSON.stringify({encoded_bytes:encoded.length,decoded_bytes:decoded.length,payload_bytes:payload.length,payload_sha256:hash(payload),decoded_sha256:hash(decoded)}));

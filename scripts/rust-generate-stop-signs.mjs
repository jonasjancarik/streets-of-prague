// Original StopSign CPU geometry/Canvas2D only. No game, renderer or GPU runs.
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=fileURLToPath(new URL('../',import.meta.url));
const inputPath=resolve(root,process.argv[2]??'.codex-attachments/cache/stop-sign-input.json');
const outPath=resolve(root,process.argv[3]??'.codex-attachments/cache/stop-signs-v1.bin');
const digest=b=>createHash('sha256').update(b).digest(),hex=b=>digest(b).toString('hex');
// Only exact CRLF/LF checkout equivalence; preserve raw file hashes too.
const codeHash=path=>hex(Buffer.from(readFileSync(path,'utf8').replace(/\r\n/g,'\n')));
const sourcePath=join(root,'src/stopSign.ts'),source=readFileSync(sourcePath,'utf8');
const inputBytes=readFileSync(inputPath);if(inputBytes.length>256*1024)throw Error('descriptor bound');
const input=JSON.parse(inputBytes);
if(input.version!==1||!Array.isArray(input.signs)||input.signs.length<1||input.signs.length>8||!/^[a-f0-9]{64}$/.test(input.catalog_sha256)||typeof input.map!=='string'||input.map.length>128)throw Error('source descriptor schema');
for(const s of input.signs){
 if(!Number.isInteger(s.key)||s.key<0||s.key>=4096||!s.descriptor||typeof s.descriptor.name!=='string'||s.descriptor.name.length>192||s.descriptor.routes.length>16||!/^[a-f0-9]{64}$/.test(s.descriptor_sha256))throw Error('source sign bound');
 for(const r of s.descriptor.routes)if(typeof r.ref!=='string'||r.ref.length>16||typeof r.to!=='string'||r.to.length>192||r.preceding.length>4||r.following.length>5||[...r.preceding,...r.following].some(x=>typeof x!=='string'||x.length>192))throw Error('source route bound');
}
if(new Set(input.signs.map(s=>s.key)).size!==input.signs.length)throw Error('duplicate source stop');
const ast=ts.createSourceFile('stopSign.ts',source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const stripped=ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(ast)).join('\n');
// Original constructor and every paint/geometry function execute unchanged.
// Physics imports are deliberately unavailable and must never be reached here.
const entry=`import * as THREE from 'three';
import {mergeGeometries} from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import {worn,POLE_WEAR} from './src/wear.ts';
const unavailable=new Proxy({}, {get(){throw Error('CPU sign export cannot register physics');}});
const posts=unavailable,looseFurniture=unavailable,crash=()=>{throw Error('CPU sign export cannot crash');};
${stripped}
globalThis.exportStops=async(inputs)=>{
 await document.fonts.ready;
 const encoded=bytes=>{let s='';for(let i=0;i<bytes.length;i+=32768)s+=String.fromCharCode(...bytes.subarray(i,i+32768));return btoa(s);};
 const textures=[],seen=new Map(),signs=[];let geometry=null,materials=null;
 const textureRecord=(texture,role)=>{
  if(seen.has(texture))return seen.get(texture);
  const c=texture.image,g=c.getContext('2d'),rgba=g.getImageData(0,0,c.width,c.height).data;
  const id=textures.length;seen.set(texture,id);
  textures.push({role,width:c.width,height:c.height,rgba:encoded(rgba),png:c.toDataURL('image/png').split(',')[1],
   source:{color_space:texture.colorSpace,anisotropy:texture.anisotropy,flip_y:texture.flipY,premultiply_alpha:texture.premultiplyAlpha,wrap_s:texture.wrapS,wrap_t:texture.wrapT,min_filter:texture.minFilter,mag_filter:texture.magFilter,generate_mipmaps:texture.generateMipmaps}});return id;
 };
 for(const item of inputs){
  const d=item.descriptor,routes=d.routes.map(r=>({...r,preceding:[...r.preceding],following:[...r.following]}));
  const sign=new StopSign('bus',d.name,0,routes);sign.updateMatrixWorld(true);
  if(sign.mapView.children.length!==3||sign.streetView.children.length!==2)throw Error('source sign hierarchy changed');
  const [pole,top,label]=sign.mapView.children,[frame,inserts]=sign.streetView.children;
  const icon=textureRecord(top.material.map,'bus_icon'),distant=textureRecord(inserts.material.map,'bus_distant'),name=textureRecord(label.material.map,'label');
  sign.view(true,0,0);const printed=textureRecord(inserts.material.map,'print');
  signs.push({key:item.key,descriptor_sha256:item.descriptor_sha256,descriptor:d,sorted_routes:routes,print_texture:printed,label_texture:name,icon_texture:icon,distant_texture:distant});
  if(!geometry){
   const parts=[frame,inserts,pole,top,label],vertices=[],indices=[],ranges=[];
   for(let role=0;role<parts.length;role++){
    const mesh=parts[role];mesh.updateMatrix();const g=mesh.geometry.clone().applyMatrix4(mesh.matrix),p=g.attributes.position,n=g.attributes.normal,uv=g.attributes.uv,c=g.attributes.color;
    const base=vertices.length,first=indices.length;
    for(let i=0;i<p.count;i++)vertices.push({position:[p.getX(i),p.getY(i),p.getZ(i)],normal:[n.getX(i),n.getY(i),n.getZ(i)],color:c?[c.getX(i),c.getY(i),c.getZ(i)]:mesh.material.color.toArray(),uv:[uv.getX(i),uv.getY(i)],role});
    for(let i=0;i<g.index.count;i++)indices.push(base+g.index.getX(i));ranges.push({first,count:indices.length-first});g.dispose();
   }
   const bytes=new Uint8Array(vertices.length*48+indices.length*4),v=new DataView(bytes.buffer);let at=0;
   for(const p of vertices){for(const x of [...p.position,...p.normal,...p.color,...p.uv]){v.setFloat32(at,x,true);at+=4;}v.setUint32(at,p.role,true);at+=4;}
   for(const i of indices){v.setUint32(at,i,true);at+=4;}geometry={vertices:vertices.length,indices:indices.length,ranges,bytes:encoded(bytes)};
   materials=parts.map(m=>({type:m.material.type,side:m.material.side,transparent:m.material.transparent,depth_write:m.material.depthWrite,roughness:m.material.roughness??null,metalness:m.material.metalness??null,vertex_colors:m.material.vertexColors,wear:m.material.userData.wear??null}));
  }
 }
 return{geometry,materials,textures,signs,browser:{platform:navigator.platform,user_agent:navigator.userAgent,fonts:{arial:document.fonts.check('33px Arial'),arial_bold:document.fonts.check('bold 33px Arial'),system:document.fonts.check('bold 26px system-ui')},metrics:['bold 33px Arial','bold 26px system-ui'].map(font=>{const c=document.createElement('canvas'),g=c.getContext('2d');g.font=font;return{font,czech:g.measureText('Malostranské náměstí SMĚR Šporkova').width};})},three:THREE.REVISION};
};`;
const threeUrl=new URL(import.meta.resolve('three'));
const modules=new Map([
 ['/entry.js',ts.transpileModule(entry,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText],
 ['/three.js',readFileSync(threeUrl,'utf8')],
 ['/three.core.js',readFileSync(new URL('./three.core.js',threeUrl),'utf8')],
 ['/merge.js',readFileSync(new URL('../examples/jsm/utils/BufferGeometryUtils.js',threeUrl),'utf8')],
 ['/src/wear.ts',ts.transpileModule(readFileSync(join(root,'src/wear.ts'),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText],
]);
if([...modules.values()].reduce((n,s)=>n+Buffer.byteLength(s),0)>8*1024*1024)throw Error('CPU source module bound');
const deadline=Date.now()+120000,check=()=>{if(Date.now()>deadline)throw Error('whole CPU stop-sign export deadline');};
const outputDir=dirname(outPath);mkdirSync(outputDir,{recursive:true});
const temp=join(root,'.codex-attachments/cache/stop-sign-chrome');mkdirSync(temp,{recursive:true});
let browser;
try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:temp,TMP:temp}});check();
 const page=await browser.newPage();const messages=[];page.on('pageerror',e=>messages.push(String(e)));
 await page.route('http://stop-sign-source.invalid/**',async route=>{
  const path=new URL(route.request().url()).pathname;
  if(path==='/')return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js","three/examples/jsm/utils/BufferGeometryUtils.js":"/merge.js"}}</script><script type="module" src="/entry.js"></script>'});
  if(path==='/favicon.ico')return route.fulfill({status:204,body:''});
  if(!modules.has(path))throw Error('unexpected CPU module request '+path);
  return route.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(path)});
 });
 await page.goto('http://stop-sign-source.invalid/',{waitUntil:'domcontentloaded',timeout:30000});
 await page.waitForFunction(()=>typeof globalThis.exportStops==='function',undefined,{timeout:30000});check();
 const result=await page.evaluate(inputs=>globalThis.exportStops(inputs),input.signs);check();
 if(messages.length)throw Error('CPU source page errors: '+messages.join(';'));
 const u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};
 if(result.geometry.vertices!==344||result.geometry.indices!==516)throw Error('actual source geometry layout changed');
 const geom=Buffer.concat([Buffer.from('SOPSTG01'),u32(344),u32(516),...result.geometry.ranges.flatMap(r=>[u32(r.first),u32(r.count)]),Buffer.from(result.geometry.bytes,'base64')]);
 const sourceFiles=['src/stopSign.ts','src/wear.ts','src/webgpu/wear.ts'];
 const sources=sourceFiles.map(path=>({path,sha256:codeHash(join(root,path)),raw_sha256:hex(readFileSync(join(root,path)))}));
 const data=[];let offset=0;
 for(const [i,t]of result.textures.entries()){
  check();const raw=Buffer.from(t.rgba,'base64');if(raw.length!==t.width*t.height*4)throw Error('source Canvas byte count');
  const expected=t.role==='bus_icon'?[64,64]:t.role==='label'?[256,48]:[320,1024];if(t.width!==expected[0]||t.height!==expected[1])throw Error('source texture dimensions changed');
  if(t.source.color_space!=='srgb'||t.source.anisotropy!==4||!t.source.flip_y||t.source.premultiply_alpha||t.source.wrap_s!==1001||t.source.wrap_t!==1001||t.source.min_filter!==1008||t.source.mag_filter!==1006||!t.source.generate_mipmaps)throw Error('actual source texture state changed');
  const native=Buffer.alloc(raw.length),row=t.width*4;for(let y=0;y<t.height;y++)raw.copy(native,(t.height-1-y)*row,y*row,(y+1)*row);
  const png=Buffer.from(t.png,'base64');writeFileSync(join(outputDir,`stop-sign-${i}-${t.role}.png`),png);
  data.push(native);t.source_rgba_sha256=hex(raw);t.upload_rgba_sha256=hex(native);t.offset=offset;t.bytes=native.length;offset+=native.length;delete t.rgba;delete t.png;
  await new Promise(resolve=>setImmediate(resolve));check();
 }
 const fonts=['arial.ttf','arialbd.ttf','segoeui.ttf','segoeuib.ttf','SegUIVar.ttf'].map(name=>join('C:/Windows/Fonts',name)).filter(existsSync).map(path=>({path,sha256:hex(readFileSync(path))}));
 const meta={version:1,map:input.map,catalog_sha256:input.catalog_sha256,sources,generator_sha256:codeHash(fileURLToPath(import.meta.url)),generator_raw_sha256:hex(readFileSync(fileURLToPath(import.meta.url))),geometry_sha256:hex(geom),three:result.three,browser:{version:browser.version(),...result.browser,font_files:fonts},materials:result.materials,textures:result.textures,signs:result.signs,qualification:'Original StopSign constructor/Canvas2D/geometry on GPU-disabled Chrome; standing bus picture only. Code identity canonicalizes exact LF/CRLF only, raw hashes retained. No GPU/mips/placement/post-physics qualification.'};
 const metadata=Buffer.from(JSON.stringify(meta));if(metadata.length>256*1024||offset>16*1024*1024)throw Error('source cache byte bound');
 const header=Buffer.concat([Buffer.from('SOPSTOP1'),u32(1),u32(metadata.length),u32(result.textures.length),u32(input.signs.length),u32(offset),u32(0),Buffer.from(input.catalog_sha256,'hex')]);
 if(header.length!==64)throw Error('source cache header');
 const body=Buffer.concat([header,metadata,...data]),cache=Buffer.concat([body,digest(body)]);if(cache.length>16*1024*1024)throw Error('encoded cache bound');
 check();writeFileSync(outPath,cache);writeFileSync(outPath+'.json',JSON.stringify(meta,null,2)+'\n');
 const assets=join(root,'rust/assets'),models=join(root,'rust/crates/sop-world/src/models');mkdirSync(assets,{recursive:true});
 writeFileSync(join(assets,'stop-signs-geometry-v1.bin'),geom);
 const arr=s=>'['+[...Buffer.from(s,'hex')].join(',')+']';
 writeFileSync(join(models,'stop_signs_descriptor.rs'),'// Original StopSign CPU source geometry and exporter identity.\n'+`pub const GEOMETRY_HASH:[u8;32]=${arr(hex(geom))};\n`+sources.map((s,i)=>`pub const SOURCE_${i}:[u8;32]=${arr(s.sha256)};\n`).join('')+`pub const GENERATOR_HASH:[u8;32]=${arr(meta.generator_sha256)};\n`);
 console.log(JSON.stringify({output:outPath,cache_bytes:cache.length,geometry_bytes:geom.length,base_rgba_bytes:offset,signs:input.signs.map(s=>({key:s.key,name:s.descriptor.name,routes:s.descriptor.routes.map(r=>r.ref+' '+r.to)})),browser:browser.version(),gpu:false}));
}catch(error){writeFileSync(outPath+'.failed.json',JSON.stringify({qualified:false,error:String(error),gpu:false}));throw error;}
finally{if(browser)await browser.close();}

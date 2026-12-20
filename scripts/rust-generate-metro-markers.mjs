// Actual Source constructors and Canvas2D, on a blank GPU-disabled page only.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {deflateSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=fileURLToPath(new URL('../',import.meta.url));
const hash=b=>createHash('sha256').update(b).digest(),hex=b=>hash(b).toString('hex');
const read=p=>readFileSync(join(root,p),'utf8');
const canonical=p=>hex(Buffer.from(read(p).replace(/\r\n/g,'\n')));
const source=read('src/metroMarker.ts'),metro=read('src/metro.ts');
const ast=ts.createSourceFile('metroMarker.ts',source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const stripped=ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(ast)).join('\n');
const mast=ts.createSourceFile('metro.ts',metro,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const wanted=['signs','signMaterial','signGeometry','postGeometry','postMaterial'];
const declarations=mast.statements.filter(s=>wanted.some(n=>ts.isFunctionDeclaration(s)?s.name?.text===n:ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(mast)===n))).map(s=>s.getText(mast)).join('\n');
const december=process.argv.includes('--dec19');
const lines=JSON.parse(read(december?'public/data/praha_now/metro.json':'public/data/centrum_now/metro.json')).lines;
const rail=december||process.argv.includes('--rail');
if(rail) lines.push(...JSON.parse(read(december?'public/data/praha_now/trains.json':'rust/assets/praha-trains-e0af0444.json')).lines);
const semantic=[Buffer.from('METROPRINT1')],u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;},text=s=>{const b=Buffer.from(s);semantic.push(u32(b.length),b);};
semantic.push(u32(lines.length));
const stations=[];
for(const line of lines){text(line.ref);text(line.colour||'#687a69');semantic.push(u32(line.stations.length));for(const [i,s] of line.stations.entries()){text(s.name);let st=stations.find(t=>t.name===s.name);if(!st){st={name:s.name,train:line.kind==='train',lines:[]};stations.push(st);}st.lines.push({line,i});}}
if(stations.length!==(rail?71:57))throw Error('actual station family changed');
const printHash=hex(Buffer.concat(semantic));
const entry=`import * as THREE from 'three';
import {mergeGeometries} from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import {worn,POLE_WEAR,GALVANISED} from './src/wear.ts';
const LAMP_ON={value:0},streetNear=()=>false;
${read('src/railTrain.ts').slice(read('src/railTrain.ts').indexOf('export function trainPictogram'))}
${stripped}
${declarations}
globalThis.exportMetro=async(stations)=>{
 await document.fonts.ready;
 const encoded=b=>{let s='';for(let i=0;i<b.length;i+=32768)s+=String.fromCharCode(...b.subarray(i,i+32768));return btoa(s);};
 const image=(t)=>{const c=t.image;return{width:c.width,height:c.height,rgba:encoded(c.getContext('2d').getImageData(0,0,c.width,c.height).data),state:{colour:t.colorSpace,anisotropy:t.anisotropy,flip:t.flipY,premultiply:t.premultiplyAlpha}};};
 const textures=[],generic=[],detail=[],icons=[],combos=new Map(),colours=new Map();
 for(const [index,s] of stations.entries()){
  const key=s.lines.map(r=>r.line.ref).join('/');
  if(!combos.has(key)){const m=print(s,false);combos.set(key,generic.length);generic.push({key,images:[textures.length,textures.length+1]});textures.push(image(m.map),image(m.emissiveMap));}
  const m=print(s,true);detail.push({station:index,generic:combos.get(key),images:[textures.length,textures.length+1]});textures.push(image(m.map),image(m.emissiveMap));
  const colour=s.lines[0].line.colour;if(!colours.has(colour)){colours.set(colour,icons.length);icons.push({colour,image:textures.length});textures.push(image(signMaterial(colour,s.train).map));}
  detail[index].icon=colours.get(colour);
 }
 const vertices=[],indices=[],ranges=[];
 const geoms=[frame,printGeometry,postGeometry,signGeometry.clone().translate(0,2.85,0)];
 for(const [role,g] of geoms.entries()){
  const p=g.attributes.position,n=g.attributes.normal,c=g.attributes.color,uv=g.attributes.uv,base=vertices.length,first=indices.length;
  for(let i=0;i<p.count;i++)vertices.push([...['X','Y','Z'].map(k=>p['get'+k](i)),...['X','Y','Z'].map(k=>n['get'+k](i)),...(c?['X','Y','Z'].map(k=>c['get'+k](i)):role===2?postMaterial.color.toArray():[1,1,1]),uv.getX(i),uv.getY(i),role]);
  for(let i=0;i<g.index.count;i++)indices.push(base+g.index.getX(i));ranges.push({first,count:indices.length-first});
 }
 const bytes=new Uint8Array(vertices.length*48+indices.length*4),v=new DataView(bytes.buffer);let at=0;
 for(const p of vertices){for(let i=0;i<11;i++){v.setFloat32(at,p[i],true);at+=4;}v.setUint32(at,p[11],true);at+=4;}for(const i of indices){v.setUint32(at,i,true);at+=4;}
 return{vertices:vertices.length,indices:indices.length,ranges,geometry:encoded(bytes),generic,detail,icons,textures,three:THREE.REVISION,browser:navigator.userAgent};
};`;
const threeUrl=new URL(import.meta.resolve('three'));
const transpile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const modules=new Map([['/entry.js',transpile(entry)],['/three.js',readFileSync(threeUrl,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',threeUrl),'utf8')],['/merge.js',readFileSync(new URL('../examples/jsm/utils/BufferGeometryUtils.js',threeUrl),'utf8')],['/src/wear.ts',transpile(read('src/wear.ts'))]]);
const output=join(root,december?'rust/assets/rail-markers-dec19.bin':rail?'rust/assets/rail-markers-v1.bin':'rust/assets/metro-markers-v1.bin');mkdirSync(dirname(output),{recursive:true});
let browser;
try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer']});
 const page=await browser.newPage();const errors=[];page.on('pageerror',e=>{errors.push(String(e));console.error(e.message)});
 await page.route('**/*',route=>{const u=new URL(route.request().url());if(u.origin!=='http://metro-source.invalid')throw Error('external request refused');if(u.pathname==='/')return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js","three/examples/jsm/utils/BufferGeometryUtils.js":"/merge.js"}}</script><script type="module" src="/entry.js"></script>'});if(u.pathname==='/favicon.ico')return route.fulfill({status:204,body:''});if(!modules.has(u.pathname))throw Error('unknown offline module');return route.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(u.pathname)});});
 await page.goto('http://metro-source.invalid/',{waitUntil:'domcontentloaded',timeout:30000});
 await page.waitForFunction(()=>typeof globalThis.exportMetro==='function',undefined,{timeout:30000});
 const r=await page.evaluate(s=>globalThis.exportMetro(s),stations);if(errors.length)throw Error(errors.join(';'));
 const geometry=Buffer.from(r.geometry,'base64'),chunks=[geometry];let offset=geometry.length;
 for(const t of r.textures){const raw=Buffer.from(t.rgba,'base64');if(raw.length!==t.width*t.height*4||![64,256].includes(t.width)||![64,656].includes(t.height))throw Error('texture bound');if(t.state.colour!=='srgb'||!t.state.flip||t.state.premultiply)throw Error('source Canvas state changed');const upload=Buffer.alloc(raw.length),row=t.width*4;for(let y=0;y<t.height;y++)raw.copy(upload,(t.height-1-y)*row,y*row,(y+1)*row);const zip=deflateSync(upload,{level:9});t.offset=offset;t.bytes=zip.length;t.sha256=hex(upload);offset+=zip.length;chunks.push(zip);delete t.rgba;}
 delete r.geometry;
 const sources=['src/metroMarker.ts','src/railTrain.ts','src/metro.ts','src/streetQuality.ts','src/wear.ts'].map(path=>({path,sha256:canonical(path)}));
 if(december) sources.push(...['metro','trains'].map(name=>({path:'public/data/praha_now/'+name+'.json',sha256:canonical('public/data/praha_now/'+name+'.json')})));
 const meta={version:1,print_sha256:printHash,sources,generator_sha256:canonical('scripts/rust-generate-metro-markers.mjs'),geometry_bytes:geometry.length,geometry_sha256:hex(geometry),...r};
 const metadata=Buffer.from(JSON.stringify(meta));if(metadata.length>256*1024||offset>4*1024*1024)throw Error('cache bound');
 const body=Buffer.concat([Buffer.from('SOPMETR1'),u32(metadata.length),metadata,...chunks]);const cache=Buffer.concat([body,hash(body)]);writeFileSync(output,cache);
 const descriptor=join(root,'rust/crates/sop-world/src/models/',december?'rail_dec19_descriptor.rs':rail?'rail_markers_descriptor.rs':'metro_markers_descriptor.rs');writeFileSync(descriptor,`// Generated from original Source geometry and Canvas; AGPL-3.0 source remains in src/.\npub const CACHE_SHA256:[u8;32]=[${[...hash(cache)]}];\npub const PRINT_SHA256:[u8;32]=[${[...Buffer.from(printHash,'hex')]}];\n`);
 mkdirSync(join(root,'.codex-attachments/metro-markers-e0af0444'),{recursive:true});writeFileSync(join(root,'.codex-attachments/metro-markers-e0af0444/source-export.json'),JSON.stringify({...meta,cache_sha256:hex(cache),cache_bytes:cache.length,browser_version:browser.version(),gpu:false},null,2));
 console.log(JSON.stringify({output,bytes:cache.length,geometry_bytes:geometry.length,vertices:r.vertices,indices:r.indices,textures:r.textures.length,generic:r.generic.length,stations:r.detail.length,icons:r.icons.length,print_sha256:printHash,cache_sha256:hex(cache),gpu:false}));
}finally{if(browser)await browser.close();}

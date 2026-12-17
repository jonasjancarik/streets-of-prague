// Actual Source Canvas bus boards, exported in bounded CPU-only batches.
import assert from 'node:assert/strict';
import {readFileSync,mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=resolve(import.meta.dirname,'..');
function declarations(names){const file=resolve(root,'src/car.ts'),a=ts.createSourceFile(file,readFileSync(file,'utf8'),ts.ScriptTarget.Latest,true),parts=[],found=new Set();for(const n of a.statements){if(ts.isFunctionDeclaration(n)&&names.includes(n.name?.text)){parts.push(n.getText(a));found.add(n.name.text);}if(ts.isVariableStatement(n)){const ds=n.declarationList.declarations.filter(d=>names.includes(d.name.getText(a)));for(const d of ds)found.add(d.name.getText(a));if(ds.length)parts.push('const '+ds.map(d=>d.getText(a)).join(',')+';');}}assert.deepEqual([...found].sort(),names.toSorted());return parts.join('\n');}
const hash=b=>createHash('sha256').update(b).digest('hex');
export async function labels(data=resolve(root,'public/data/praha_now')){
 const raw=readFileSync(resolve(data,'buses.json'));assert(raw.length<=8*1024*1024);const source=JSON.parse(raw),lines=source.lines;assert(lines.length>0&&lines.length<=1024);
 // The pilot owns distinct trip geometry. Keep raw route indices stable,
 // then append one destination binding per trip in catalogue order.
 const trips=source.pilot227?.trips??[];
 assert(Array.isArray(trips)&&trips.length+lines.length<=1024);
 const services=lines.concat(trips.map(([, ,to])=>({ref:'227',to})));
 const keys=[],known=new Map(),add=(role,ref,to='')=>{const key=JSON.stringify([role,ref,to]);if(!known.has(key)){known.set(key,keys.length);keys.push({role,ref,to});}return known.get(key);};
 const routes=services.map(l=>{assert(typeof l.ref==='string'&&typeof l.to==='string');const ref=l.ref.trim();return{reference:l.ref,to:l.to,front:add('front',ref,l.to),side:add('side',ref,l.to),roof:add('roof',ref),rear:add('rear',ref)};});
 assert(keys.length<=3072);
 const entry=`import * as THREE from 'three';\n${declarations(['boards','boardMaterial','roofs','roofMaterial'])}\nglobalThis.exportLabels=async keys=>{await document.fonts.ready;const rows=[];for(const k of keys){const t=(k.role==='roof'?roofMaterial(k.ref):boardMaterial(k.ref,k.to,k.role==='front',k.role==='rear')).map,c=t.image,a=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let s='';for(let i=0;i<a.length;i+=32768)s+=String.fromCharCode(...a.subarray(i,i+32768));rows.push({width:c.width,height:c.height,rgba:btoa(s),source:{color_space:t.colorSpace,flip_y:t.flipY,premultiply_alpha:t.premultiplyAlpha,wrap_s:t.wrapS,wrap_t:t.wrapT,min_filter:t.minFilter,mag_filter:t.magFilter,anisotropy:t.anisotropy,generate_mipmaps:t.generateMipmaps}});}boards.clear();roofs.clear();return rows;};`;
 const url=new URL(import.meta.resolve('three')),modules=new Map([['/three.js',readFileSync(url,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',url),'utf8')],['/entry.js',ts.transpileModule(entry,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText]]);
 assert([...modules.values()].reduce((n,s)=>n+Buffer.byteLength(s),0)<=8*1024*1024);
 const temp=resolve(root,'.codex-attachments/cache-e0af0444/bus-label-chrome');mkdirSync(temp,{recursive:true});let browser;const chunks=[],records=[];let offset=0,rawBytes=0;
 try{
  browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:temp,TMP:temp}});const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
  await page.route('http://bus-source.invalid/**',async route=>{const p=new URL(route.request().url()).pathname;if(p==='/')return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js"}}</script><script type="module" src="/entry.js"></script>'});if(p==='/favicon.ico')return route.fulfill({status:204,body:''});assert(modules.has(p),'unexpected CPU source label request');return route.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(p)});});
  await page.goto('http://bus-source.invalid/',{waitUntil:'domcontentloaded',timeout:30000});await page.waitForFunction(()=>typeof exportLabels==='function',undefined,{timeout:30000});
  for(let start=0;start<keys.length;start+=16){const batch=keys.slice(start,start+16),rows=await page.evaluate(keys=>exportLabels(keys),batch);assert.equal(rows.length,batch.length);for(let n=0;n<rows.length;n++){const {rgba,...row}=rows[n],key=batch[n],bytes=Buffer.from(rgba,'base64');assert.equal(bytes.length,key.role==='rear'?45056:131072);assert.equal(row.width,key.role==='roof'?256:key.role==='rear'?176:512);assert.equal(row.height,key.role==='roof'?128:64);const compressed=gzipSync(bytes,{level:9});assert(compressed.length<=132000);records.push({...key,...row,offset,bytes:compressed.length,decoded_bytes:bytes.length,sha256:hash(bytes),compressed_sha256:hash(compressed)});chunks.push(compressed);offset+=compressed.length;rawBytes+=bytes.length;assert(offset<=64*1024*1024);}}
  assert.deepEqual(errors,[]);return{records,routes,payload:Buffer.concat(chunks),raw_bytes:rawBytes,lines_sha256:hash(raw),source_sha256:hash(readFileSync(resolve(root,'src/car.ts')))};
 }finally{await browser?.close();}
}

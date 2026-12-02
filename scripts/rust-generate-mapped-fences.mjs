// Genuine Source procedural fence textures; blank GPU-disabled Canvas only.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {deflateSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root),'utf8').replaceAll('\r\n','\n'),hash=b=>createHash('sha256').update(b).digest(),hex=b=>hash(b).toString('hex');
function extract(path,names){const text=read(path),ast=ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true),out=[];for(const s of ast.statements){if(ts.isFunctionDeclaration(s)&&names.includes(s.name?.text))out.push(s.getText(ast));if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(names.includes(d.name.getText(ast)))out.push('const '+d.getText(ast)+';');}assert.equal(out.length,names.length,'review changed canonical texture constructors');return {text,body:out.join('\n')};}
const a=extract('src/map/fences.ts',['LOOKS','ATLAS_ROWS','SLATTED_GATE','pickets','leaves','barrier']),b=extract('src/map/railings.ts',['ROWS','ironwork']);
const constructors=a.body+'\n'+b.body;
const entry=ts.transpileModule(`import * as THREE from 'three';let picketMap=null,leafMap=null,railMap=null;${constructors}globalThis.exportFenceMaps=()=>[pickets(),leaves(),barrier(),ironwork(false),ironwork(true)].map((t,index)=>{const c=t.image,p=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let text='';for(let i=0;i<p.length;i+=32768)text+=String.fromCharCode(...p.subarray(i,i+32768));return{index,width:c.width,height:c.height,rgba:btoa(text),colour_space:t.colorSpace,flip_y:t.flipY,premultiply:t.premultiplyAlpha,wrap_s:t.wrapS,wrap_t:t.wrapT,anisotropy:t.anisotropy,three:THREE.REVISION};});`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const three=new URL(import.meta.resolve('three')),modules=new Map([['/entry.js',entry],['/three.js',readFileSync(three,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',three),'utf8')]]);
let browser;try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer','--disable-background-networking']});
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=new URL(r.request().url());assert.equal(u.origin,'http://source-fences.invalid');if(u.pathname==='/')return r.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><script type="importmap">{"imports":{"three":"/three.js"}}</script><script type="module" src="/entry.js"></script>'});if(u.pathname==='/favicon.ico')return r.fulfill({status:204,body:''});assert(modules.has(u.pathname));return r.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(u.pathname)});});
 await page.goto('http://source-fences.invalid/',{waitUntil:'domcontentloaded',timeout:30000});await page.waitForFunction(()=>typeof globalThis.exportFenceMaps==='function',undefined,{timeout:30000});
 const maps=await page.evaluate(()=>globalThis.exportFenceMaps());assert.deepEqual(errors,[]);assert.equal(maps.length,5);
 const dims=[[128,256],[64,64],[128,32],[128,64],[128,64]],parts=[],chunks=[];let offset=0;
 for(const [i,t]of maps.entries()){assert.equal(t.three,'187');assert.equal(t.colour_space,'srgb');assert(t.flip_y&&!t.premultiply);assert.deepEqual([t.width,t.height],dims[i]);const raw=Buffer.from(t.rgba,'base64');assert.equal(raw.length,t.width*t.height*4);delete t.rgba;parts.push({...t,offset,bytes:raw.length,sha256:hex(raw)});chunks.push(raw);offset+=raw.length;}
 const raw=Buffer.concat(chunks);assert.equal(raw.length,229376);const zip=deflateSync(raw,{level:9});assert(zip.length<=128*1024);
 const meta={format:'SourceMappedFenceAtlases',version:1,source:{'src/map/fences.ts':hex(Buffer.from(a.text)),'src/map/railings.ts':hex(Buffer.from(b.text))},constructors_sha256:hex(Buffer.from(constructors)),generator_sha256:hex(Buffer.from(read('scripts/rust-generate-mapped-fences.mjs'))),browser:browser.version(),parts,raw_bytes:raw.length,raw_sha256:hex(raw)};
 const json=Buffer.from(JSON.stringify(meta));assert(json.length<=16384);const len=Buffer.alloc(4);len.writeUInt32LE(json.length);const body=Buffer.concat([Buffer.from('SOPFENC1'),len,json,zip]),cache=Buffer.concat([body,hash(body)]);assert(cache.length<=160*1024);
 const asset=new URL('rust/assets/mapped-fences-v1.bin',root),descriptor=new URL('rust/crates/sop-world/src/models/mapped_fences_descriptor.rs',root);
 const code=`// Original Source fence/hedge/barrier/ironwork Canvas constructors (AGPL-3.0).\npub const CACHE_SHA256:[u8;32]=[${[...hash(cache)]}];\npub const RAW_SHA256:[u8;32]=[${[...hash(raw)]}];\npub const RAW_BYTES:usize=${raw.length};\n`;
 if(process.argv.includes('--check')){assert(existsSync(asset)&&existsSync(descriptor));assert(readFileSync(asset).equals(cache));assert.equal(readFileSync(descriptor,'utf8').replaceAll('\r\n','\n'),code);}else{writeFileSync(asset,cache);writeFileSync(descriptor,code);const dir=new URL('.codex-attachments/fences/',root);mkdirSync(dir,{recursive:true});writeFileSync(new URL('atlas-export.json',dir),JSON.stringify({...meta,cache_sha256:hex(cache),cache_bytes:cache.length,gpu:false},null,2));}
 console.log(JSON.stringify({bytes:cache.length,raw:raw.length,sha256:hex(cache),parts:parts.map(p=>[p.width,p.height]),gpu:false}));
}finally{await browser?.close();}

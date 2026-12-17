// Source's actual38-word Canvas printer once, blank GPU-disabled page only.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {deflateSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root),'utf8').replace(/\r\n/g,'\n'),hash=b=>createHash('sha256').update(b).digest(),hex=b=>hash(b).toString('hex');
const source=read('src/facadeFinishes.ts'),ast=ts.createSourceFile('facadeFinishes.ts',source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const printer=ast.statements.filter(s=>ts.isFunctionDeclaration(s)?s.name?.text==='shopLetters':ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(ast)==='SIGN_WORDS')).map(s=>s.getText(ast)).join('\n');
assert(printer.includes('function shopLetters()')&&printer.includes('export const SIGN_WORDS'));
const entry=ts.transpileModule(`import * as THREE from 'three';\n${printer}\nglobalThis.exportSigns=async()=>{await document.fonts.ready;const t=shopLetters(),c=t.image,rgba=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let s='';for(let i=0;i<rgba.length;i+=32768)s+=String.fromCharCode(...rgba.subarray(i,i+32768));return{width:c.width,height:c.height,words:SIGN_WORDS,rgba:btoa(s),colour:t.colorSpace,flip:t.flipY,premultiply:t.premultiplyAlpha,anisotropy:t.anisotropy,three:THREE.REVISION,browser:navigator.userAgent};};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const three=new URL(import.meta.resolve('three')),modules=new Map([['/entry.js',entry],['/three.js',readFileSync(three,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',three),'utf8')]]);
let browser;try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer','--disable-background-networking']});
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=new URL(r.request().url());assert.equal(u.origin,'http://source-signs.invalid');if(u.pathname==='/')return r.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js"}}</script><script type="module" src="/entry.js"></script>'});if(u.pathname==='/favicon.ico')return r.fulfill({status:204,body:''});assert(modules.has(u.pathname));return r.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(u.pathname)});});
 await page.goto('http://source-signs.invalid/',{waitUntil:'domcontentloaded',timeout:30000});await page.waitForFunction(()=>typeof globalThis.exportSigns==='function',undefined,{timeout:30000});
 const r=await page.evaluate(()=>globalThis.exportSigns());assert.deepEqual(errors,[]);assert.equal(r.width,512);assert.equal(r.height,2432);assert.equal(r.words.length,38);assert.equal(r.colour,'');assert(r.flip&&!r.premultiply);assert.equal(r.anisotropy,4);
 const raw=Buffer.from(r.rgba,'base64');assert.equal(raw.length,4980736);const upload=Buffer.alloc(raw.length),row=r.width*4;for(let y=0;y<r.height;y++)raw.copy(upload,(r.height-1-y)*row,y*row,(y+1)*row);const zip=deflateSync(upload,{level:9});assert(zip.length<=256*1024);delete r.rgba;
 const meta={version:1,source:'src/facadeFinishes.ts',source_sha256:hex(Buffer.from(source)),printer_sha256:hex(Buffer.from(printer)),generator_sha256:hex(Buffer.from(read('scripts/rust-generate-shop-signs.mjs'))),...r,browser_version:browser.version(),canvas_sha256:hex(raw),rgba_sha256:hex(upload),encoded_bytes:zip.length};
 const json=Buffer.from(JSON.stringify(meta));assert(json.length<=16384);const len=Buffer.alloc(4);len.writeUInt32LE(json.length);const body=Buffer.concat([Buffer.from('SOPSIGN1'),len,json,zip]),cache=Buffer.concat([body,hash(body)]);assert(cache.length<=256*1024);
 writeFileSync(new URL('rust/assets/facade-shop-signs-v1.bin',root),cache);
 const descriptor=`// Original Source shopLetters/38-word Canvas, AGPL-3.0 source remains in src/.\npub const CACHE_SHA256:[u8;32]=[${[...hash(cache)]}];\npub const RGBA_SHA256:[u8;32]=[${[...hash(upload)]}];\npub const SOURCE_SHA256:[u8;32]=[${[...hash(Buffer.from(source))]}];\npub const WORDS:[&str;38]=${JSON.stringify(r.words)};\n`;
 writeFileSync(new URL('rust/crates/sop-world/src/models/shop_signs_descriptor.rs',root),descriptor);
 const evidence=new URL('.codex-attachments/cache-e0af0444/shop-signs/',root);mkdirSync(evidence,{recursive:true});writeFileSync(new URL('source-export.json',evidence),JSON.stringify({...meta,cache_sha256:hex(cache),cache_bytes:cache.length,gpu:false},null,2));
 console.log(JSON.stringify({bytes:cache.length,cache_sha256:hex(cache),raw:upload.length,source_sha256:meta.source_sha256,printer_sha256:meta.printer_sha256,browser_version:meta.browser_version,gpu:false}));
}finally{if(browser)await browser.close();}

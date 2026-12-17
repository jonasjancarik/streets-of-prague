// Bake the Source canvas extension once. The bridge still uses its own original image.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {chromium} from 'playwright';
import ts from 'typescript';
const url=p=>new URL('../'+p,import.meta.url);
const source=readFileSync(url('src/wallTextures.ts'),'utf8').replace('import.meta.env.BASE_URL','"/"');
const entry=ts.transpileModule(source+`
const tex=sandstoneMap();
globalThis.exportWall=()=>{
 if(tex.version<2)return null;
 const ctx=tex.image.getContext('2d');
 const pixels=ctx.getImageData(0,0,1024,1024).data;
 let s='';for(let i=0;i<pixels.length;i+=32768)s+=String.fromCharCode(...pixels.subarray(i,i+32768));
 return btoa(s);
};
`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const three=new URL(import.meta.resolve('three'));
const files=new Map([['/three.js',readFileSync(three)],['/three.core.js',readFileSync(new URL('./three.core.js',three))],['/entry.js',entry]]);
const browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer','--disable-background-networking']});
try {
 const page=await browser.newPage();
 await page.route('**/*',route=>{
   const path=new URL(route.request().url()).pathname;
   if(path==='/')return route.fulfill({contentType:'text/html',body:'<!doctype html><script type="importmap">{"imports":{"three":"/three.js"}}</script><script type="module" src="/entry.js"></script>'});
   if(path==='/charles-sandstone.webp')return route.fulfill({contentType:'image/webp',body:readFileSync(url('public/charles-sandstone.webp'))});
   if(files.has(path))return route.fulfill({contentType:'text/javascript',body:files.get(path)});
   return route.abort();
 });
 await page.goto('http://wall.invalid/');
 await page.waitForFunction(()=>!!globalThis.exportWall?.(),undefined,{timeout:15000});
 const rgba=Buffer.from(await page.evaluate(()=>globalThis.exportWall()),'base64');
 assert.equal(rgba.length,4194304);
 const out=url('rust/assets/quay-sandstone-v1.bin.gz'),bytes=gzipSync(rgba,{level:9});
 if(process.argv.includes('--check'))assert.deepEqual(bytes,readFileSync(out));
 else writeFileSync(out,bytes);
 console.log(bytes.length,createHash('sha256').update(rgba).digest('hex'));
}finally{await browser.close();}

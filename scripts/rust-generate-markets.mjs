// Bake the actual two Source detail sets and Canvas cards. No game or network.
import {readFileSync,writeFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const entry=`import {paintCounterCards,counterModels} from '/counters.js';
import {marketStallModels} from '/src/marketStall.ts';
import {shopDisplay} from '/src/shopDisplays.ts';
import {FLOWER_BUCKETS,PRODUCE_CRATES} from '/src/facadeFinishes.ts';
globalThis.bake=()=>{
 const model=marketStallModels(), canvas=model.material.map.image;
 const props=[FLOWER_BUCKETS,PRODUCE_CRATES].flatMap(kind=>[0,1].map(i=>shopDisplay(kind,i)));
 const atlas=document.createElement('canvas');atlas.width=512;atlas.height=1024;
 const ctx=atlas.getContext('2d');ctx.fillStyle='#fff';ctx.fillRect(0,0,512,1024);
 ctx.drawImage(canvas,0,0);ctx.drawImage(props[2].material.map.image,0,512);
 paintCounterCards(ctx);
 const bytes=ctx.getImageData(0,0,512,1024).data;
 const encode=buf=>{
   let text='';
   for(let i=0;i<buf.length;i+=16384)text+=String.fromCharCode(...buf.subarray(i,i+16384));
   return btoa(text);
 };
 const geometry=[false,true].flatMap(street=>model.geometries(street)).concat(props.map(p=>p.geometry)).map((g,kind)=>{
   if(kind>=4&&kind<8)g=counterModels(g,kind-4);
   const {position:p,normal:n,color:c,uv}=g.attributes;
   if(g.index||p.count%3)throw Error('expected triangle soup');
   const out=new Float32Array(p.count*11);
   for(let i=0;i<p.count;i++){
     out.set([p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),
       c.getX(i),c.getY(i),c.getZ(i),uv.getX(i)*(kind<8?1:.5),(kind<8?0:.5)+(1-uv.getY(i))*(kind<8?.5:.25)],i*11);
   }
   if(!out.every(Number.isFinite))throw Error('nonfinite market vertex');
   return encode(new Uint8Array(out.buffer));
 });
 return {cards:encode(bytes),geometry};
};`;
const threeUrl=new URL(import.meta.resolve('three'));
const transpile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const modules=new Map([['/entry.js',transpile(entry)],['/three.js',readFileSync(threeUrl,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',threeUrl),'utf8')],['/merge.js',readFileSync(new URL('../examples/jsm/utils/BufferGeometryUtils.js',threeUrl),'utf8')],...['marketStall','furnitureParts','shopDisplays','facadeFinishes'].map(name=>['/src/'+name+'.ts',transpile(read('src/'+name+'.ts'))])]);
modules.set('/counters.js',read('scripts/rust-market-counters.mjs'));
let browser;
try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer']});
 const page=await browser.newPage();const errors=[];page.on('pageerror',e=>{errors.push(String(e));console.error(e.message)});
 await page.route('**/*',route=>{const u=new URL(route.request().url());if(u.origin!=='http://market-source.invalid')throw Error('external request refused');if(u.pathname==='/')return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js","three/examples/jsm/utils/BufferGeometryUtils.js":"/merge.js"}}</script><script type="module" src="/entry.js"></script>'});if(u.pathname==='/favicon.ico')return route.fulfill({status:204,body:''});if(!modules.has(u.pathname))throw Error('unknown offline module');return route.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(u.pathname)});});
 await page.goto('http://market-source.invalid/',{waitUntil:'domcontentloaded',timeout:30000});
 await page.waitForFunction(()=>typeof globalThis.bake==='function',undefined,{timeout:30000});
 const {cards,geometry}=await page.evaluate(()=>globalThis.bake());
 if(errors.length||geometry.length!==12)throw Error(errors.join(';')||'model count');
 const meshes=geometry.map(x=>Buffer.from(x,'base64'));
 const sizes=Buffer.alloc(48);
 meshes.forEach((b,i)=>sizes.writeUInt32LE(b.length/44,4*i));
 const bank=Buffer.concat([sizes,Buffer.from(cards,'base64'),...meshes]);
 const path=fileURLToPath(new URL('../rust/assets/market-stalls-v2.bin.gz',import.meta.url));
 if(process.argv.includes('--check')){
   if(!readFileSync(path).equals(gzipSync(bank)))throw Error('market bank changed');
 }else writeFileSync(path,gzipSync(bank));
 console.log(bank.length,meshes.map(b=>b.length/44),createHash('sha256').update(bank).digest('hex'));
}finally{await browser?.close()}

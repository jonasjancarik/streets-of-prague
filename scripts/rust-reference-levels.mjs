// Numeric source samplers plus actual browser Canvas level masks. No game runs.
import './offline-city.mjs';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {resolve,join,sep,extname} from 'node:path';
import {decodeLevels,heightSampler,withRamps} from '../src/terrain.ts';
import {withMagistrala} from '../src/magistrala.ts';
import {createServer} from 'node:http';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {chromium} from 'playwright';
import {checkIn} from './game-lock.mjs';
import {gpuFlags} from './gpu-flags.mjs';
const root=resolve(import.meta.dirname,'..'),cases=[],ref=180;
function add(name,box,n,step,structures,words,grades=[]){
  const raw=Uint16Array.from(words),heights=decodeLevels(raw.buffer,n,structures.length,ref);
  const queries=[];
  for(let j=0;j<20;j++)for(let i=0;i<20;i++)queries.push([box[0]+(i+.173)/20*(box[2]-box[0]),box[1]+(j+.41)/20*(box[3]-box[1])]);
  for(const [x,y]of [[box[0]-.01,box[1]],[box[2],box[3]],[box[2]+.01,box[3]],[0,0]])queries.push([x,y]);
  for(const s of structures)for(const r of s.ramps??[])for(const [x,y]of r.pts)for(const dx of [-.05,0,.05])queries.push([x+dx,y]);
  const samples=structures.map((s,i)=>{
    const lattice=heightSampler(heights[i],box,n,step),ramp=withRamps(lattice,s.ramps,ref),sample=withMagistrala(ramp,grades,s.level,ref);
    return queries.flatMap(([x,y])=>[null,0,1,2].map(side=>[x,y,side,sample(x,y,side===null?false:side)]));
  });
  cases.push({name,box,n,step,ref,structures,words,grades,samples,decoded:heights.map(h=>[...h])});
}
const square=(x0,y0,x1,y1)=>[[[x0,y0],[x1,y0],[x1,y1],[x0,y1]]];
const structs=[{level:1,kind:'bridge',polys:[square(-4,-3.9,4,3.9)],ramps:[{w:1,pts:[[-3,-3,181],[0,0,184],[3,3,187]]}]},{level:-1,kind:'tunnel',polys:[square(-4,-4,4,4)],ramps:[{fallback:true,w:1,pts:[[-3,0,181],[3,0,187]]}]}];
add('finite-mixed-lattices-and-square-ramp-ends',[-4,-4,4,4],3,4,structs,[...Array.from({length:9},(_,i)=>8100+i*100),...Array.from({length:9},(_,i)=>i===4?0:8000+i*100)]);
add('surveyed-grade-camber-overlaps-water-and-level-filter',[-8,-8,8,8],3,8,structs,Array(18).fill(8100),[[1,2,-8,0,18400,20,8,0,18800,-10],[1,4,0,-8,19000,0,0,0,19200,0],[-1,2,-8,0,18100,0,8,0,18200,0],[0,4,-8,-8,18500,0,8,8,18600,0]]);
add('enclosed-hole-overlap-and-subpixel-mask',[-4,-4,4,4],3,4,[{level:1,kind:'bridge',polys:[[...square(-3.873,-3.901,3.94,3.871),...square(-1.01,-1.02,1.03,1.04)],square(2.99,-1,3.999,1),[[[-4,0],[4,.2],[4,.201],[-4,.001]]]]}],Array(9).fill(8200));
for(const [area,key]of [['ujezd','3_2'],['ujezd','4_2'],['ujezd','4_1']]){
  const map=join(root,`public/data/${area}_now`),index=JSON.parse(readFileSync(join(map,'index.json'))),tile=JSON.parse(readFileSync(join(map,`tiles/${key}.json`))),b=gunzipSync(readFileSync(join(map,`tiles/${key}.levels.bin.gz`)));
  add(`${area}-${key}`,tile.box,index.terrain.n,index.terrain.step,tile.structures,[...new Uint16Array(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength))],tile.magistrala??[]);
  Object.assign(cases.at(-1),{built:index.built,pipeline:index.pipeline,area:index.area});
}
const slot=await checkIn('game','Rust source level mask export');await slot.take();
const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://localhost').pathname;
  if(path==='/__rust_reference__'){
    res.setHeader('Content-Type','text/html');res.end('<!doctype html><title>Source level mask fixture</title><script type="importmap">{"imports":{"three":"/node_modules/three/build/three.module.js","three/":"/node_modules/three/","polyclip-ts":"/node_modules/polyclip-ts/dist/esm/index.js"}}</script>');return;
  }
  const file=resolve(root,'.'+path);
  if(!file.startsWith(root+sep)){res.writeHead(403).end();return;}
  try{
    const source=readFileSync(file,'utf8');res.setHeader('Content-Type','text/javascript');
    res.end(extname(file)==='.ts'?ts.transpileModule(source.replaceAll('import.meta.env','({})'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText:source);
  }catch{res.writeHead(404).end();}
});
let browser;
try{
  await new Promise(r=>server.listen(0,'127.0.0.1',r));const port=server.address().port;
  browser=await chromium.launch({channel:'chrome',headless:true,args:gpuFlags()});const page=await browser.newPage();
  page.on('pageerror',e=>console.error(e));
  await page.goto(`http://127.0.0.1:${port}/__rust_reference__`);
  for(const c of cases)c.masks=await page.evaluate(async c=>{const {levelMask}=await import('/src/ground.ts');return c.structures.map(s=>[...levelMask(c.box,s.polys,s.level).cells]);},c);
  mkdirSync(join(root,'rust/tests/fixtures'),{recursive:true});
  const hashes=Object.fromEntries(['terrain.ts','magistrala.ts','ground.ts'].map(file=>[file,createHash('sha256').update(readFileSync(join(root,'src',file))).digest('hex')]));
  writeFileSync(join(root,'rust/tests/fixtures/levels.json.gz'),gzipSync(JSON.stringify({source:'terrain.ts decodeLevels/heightSampler/withRamps; magistrala.ts withMagistrala; ground.ts levelMask in Chrome',hashes,browser:browser.version(),platform:process.platform,cases})));
  console.log(`Exported ${cases.length} level cases, ${cases.reduce((n,c)=>n+c.samples.flat().length,0)} samples and ${cases.reduce((n,c)=>n+c.masks.length,0)} Canvas masks`);
}finally{await browser?.close();await new Promise(r=>server.close(r));slot.out();}

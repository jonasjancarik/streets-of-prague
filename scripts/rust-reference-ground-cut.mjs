// Complete indexed cutTerrainSteps observations; no browser, GPU or raster stub.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {TerrainStepIndex,cutTerrainSteps} from '../src/terrain-cut.ts';
import {stepSides} from '../src/stepEdges.ts';
const root=new URL('../',import.meta.url),scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const square=(a,b,c,d)=>[[[a,b],[c,b],[c,d],[a,d]]];
const shapes=[
 ['none',[]],
 ['vertical',[[2,square(0,-12,12,12)]]],
 ['diagonal',[[2,[[[-10,-12],[12,10],[12,12],[-12,12],[-12,-12]]]]]],
 ['narrow-island',[[2,square(-.025,-5,.025,5)]]],
 ['enclosed',[[2,square(-2,-2,2,2)]]],
 ['hole',[[2,[...square(-6,-6,6,6),...square(-2,-2,2,2)]]]],
 ['three-sides',[[2,square(-5,-5,0,5)],[3,square(0,-5,5,0)],[4,square(0,0,5,5)]]],
 ['touching',[[2,square(-5,-5,0,0)],[2,square(0,0,5,5)]]],
 ['overlapping',[[2,square(-6,-4,2,4)],[255,square(-2,-6,6,6)]]],
 ['boundary-only',[[2,square(8,-12,12,12)]]],
 ['remote',[[2,square(100,100,110,110)]]],
 ['rounded-key',[[2,square(-.00000005,-4,.00000004999999999999999,4)]]],
];
const cases=[];
for(const [name,regions]of shapes)for(const shift of [-18,0,34])for(const mode of ['none','finite','nonfinite']){
 const terraces=regions.map(([label,rings])=>({label,polys:[rings.map(r=>r.map(([x,y])=>[x+shift,y+shift]))]}));
 const sides=stepSides(terraces,[]),outlines=sides?.outlines??[],index=new TerrainStepIndex(outlines),jobs=[];
 const observedIndex={segments:index.segments.map(s=>({a:s.a.map(scalar),b:s.b.map(scalar),nx:scalar(s.nx),ny:scalar(s.ny)})),cells:[...index.cells].map(([key,ids])=>[key,[...ids]])};
 // Observe the real private stamp rollover as an explicit source-state fixture,
 // then reuse that same index for complete cuts. No replacement lookup exists.
 index.stamp=0xfffffffe;
 const near=[];
 for(const box of [[shift-8,shift-8,shift+8,shift+8],[shift,shift,shift,shift],[shift+100,shift+100,shift+110,shift+110]]){
  const found=index.near(...box);
  near.push({box,stamp:index.stamp,ids:found.map(s=>index.segments.indexOf(s))});
 }
 for(const repeat of [false,true]){
  const pos=[[-8,7,8],[8,8,8],[8,9,-8],[-8,10,-8],[-8,11,8]].map(([x,h,z])=>[x+shift,h,z-shift]);
  const idx=repeat?[4,1,2,3,2,0,2,1,0,0,0,1]:[0,1,2,0,2,3,4,1,2,2,1,0,0,0,1];
  const extra=mode==='none'?null:mode==='finite'?[-0,.2,.8,1,.3]:[NaN,-0,Infinity,-Infinity,.3],calls=[];
  const at=(x,y)=>{const value=sides?.at(x,y)??0;calls.push([scalar(x),scalar(y),value]);return value;};
  const out=cutTerrainSteps(pos.flat(),idx.slice(),extra?.slice()??null,at,index);
  jobs.push({input:{pos:pos.map(p=>p.map(scalar)),idx,extra:extra?.map(scalar)??null},pos:out.pos.map(scalar),idx:out.idx,side:out.side,extra:out.extra?.map(scalar)??null,calls});
 }
 cases.push({name:`${name}:${shift}:${mode}`,outlines,index:observedIndex,near,jobs});
}
const sourceHashes=Object.fromEntries(['src/terrain-cut.ts','src/stepEdges.ts','src/map/geo.ts','node_modules/three/src/extras/ShapeUtils.js','node_modules/three/src/extras/lib/earcut.js'].map(p=>[p,createHash('sha256').update(readFileSync(new URL(p,root))).digest('hex')]));
const bytes=Buffer.from(JSON.stringify({source:'Actual complete indexed cutTerrainSteps, TerrainStepIndex and original stepSides labels; index reused across consecutive jobs',source_hashes:sourceHashes,node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('cut fixture cap');
const dest=new URL('rust/tests/fixtures/ground-cut.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(dest))))throw Error('source cut fixture changed');}else writeFileSync(dest,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,jobs:cases.reduce((n,c)=>n+c.jobs.length,0),vertices:cases.reduce((n,c)=>n+c.jobs.reduce((s,j)=>s+j.pos.length/3,0),0),indices:cases.reduce((n,c)=>n+c.jobs.reduce((s,j)=>s+j.idx.length,0),0),calls:cases.reduce((n,c)=>n+c.jobs.reduce((s,j)=>s+j.calls.length,0),0),decoded_bytes:bytes.length}));

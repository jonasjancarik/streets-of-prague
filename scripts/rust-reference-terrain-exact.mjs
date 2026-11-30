import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {heightSampler,terraceAt,flatTerraces,stepLineIndex,lineReach,sampling,decodeHeights,pointLabels} from '../src/terrain.ts';
const root=new URL('../',import.meta.url),old=JSON.parse(readFileSync(new URL('rust/tests/fixtures/terrain-sampling.json',root))),cases=[];
if(sampling.plane!==false||sampling.lines!==true)throw Error('source defaults changed');
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:2},{kind:'label',value:3}];
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
function add(c,positions){
 const hm=Float32Array.from(c.heights),labels=c.labels===null?null:Uint8Array.from(c.labels),sample=heightSampler(hm,c.corner,c.n,c.step,labels,terraceAt(c.terraces),flatTerraces(c.terraces,c.ref),stepLineIndex(c.lines,c.ref,lineReach(c.step),c.unit));
 const queries=positions.flatMap(([x,y])=>sides.map(side=>({x,y,side,value:scalar(sample(x,y,sideValue(side)))})));
 cases.push({...c,heights:[...hm],queries,samples:undefined});
}
for(const c of old.cases){const unique=new Map(c.samples.map(([x,y])=>[`${x},${y}`,[x,y]]));add(c,[...unique.values()]);}
const square=[[[[0,0],[8,0],[8,8],[0,8]]]];
const positions=[];for(const x of [-.001,0,.000001,.15,1,3.999,4,4.000001,7.999,8,12])for(const y of [-.001,0,.15,1,4,8,12])positions.push([x,y]);
const base={name:'',n:3,step:4,corner:[0,0],heights:[10,11,12,13,14,15,16,17,18],labels:Array(9).fill(0),terraces:[],lines:[],unit:.1,ref:180};
add({...base,name:'explicit-all-zero-labels-with-step',lines:[{l:0,r:1,pts:[[4,0,194,180],[4,8,194,180]]}]},positions);
add({...base,name:'explicit-all-zero-labels-sliver',terraces:[{label:2,polys:square}],lines:[{l:2,r:0,pts:[[4,0,198,190],[4,8,198,190]]}]},positions);
add({...base,name:'degenerate-step-segment',labels:[0,1,1,0,1,1,0,1,1],lines:[{l:0,r:1,pts:[[4,4,195,180],[4,4,195,180]]}]},positions);
add({...base,name:'step-cell-key-alias',step:2,labels:[0,1,1,0,1,1,0,1,1],lines:[{l:0,r:1,pts:[[3,0,195,180],[3,1,195,180]]},{l:0,r:1,pts:[[0,196608,195,180],[0,196608,195,180]]}]},positions);
let seed=42;const random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
for(let k=0;k<64;k++){
 const lines=Array.from({length:4},(_,i)=>({l:i%3,r:(i+1)%3,pts:Array.from({length:3},()=>[(random()-.2)*18,(random()-.2)*18,random()<.1?null:185+random()*10,random()<.1?null:185+random()*10])}));
 const c={...base,name:`random:${k}`,n:4,heights:Array.from({length:16},()=>random()*30),labels:Array.from({length:16},()=>Math.floor(random()*4)),lines,terraces:k%2?[{label:3,h:201.234567,polys:square}]:[],unit:k%3?.1:.01};
 add(c,Array.from({length:64},()=>[(random()-.1)*15,(random()-.1)*15]));
}
const decodes=[];
for(const unit of [.1,.01,1/3])for(const labels of [null,Array(9).fill(0),[0,0,1,0,2,0,0,0,3]]){
 const words=new Uint16Array([0,1,2,123,999,10001,32767,32768,65535]),input=new Uint8Array(18+(labels?9:0));input.set(new Uint8Array(words.buffer));if(labels)input.set(labels,18);
 decodes.push({unit,n:3,reference:180,input:[...input],heights:[...decodeHeights(input.buffer,3,180,unit)],labels:pointLabels(input.buffer,3)?[...pointLabels(input.buffer,3)]:null});
}
const bytes=Buffer.from(JSON.stringify({source_sha256:createHash('sha256').update(readFileSync(new URL('src/terrain.ts',root))).digest('hex'),node:process.versions.node,cases,decodes}));
if(bytes.length>64*1024*1024)throw Error('terrain fixture cap');writeFileSync(new URL('rust/tests/fixtures/terrain-exact.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));

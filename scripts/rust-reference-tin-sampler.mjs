import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gunzipSync,gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {buildTin,tinSampler} from '../src/tin.ts';
const root=new URL('../',import.meta.url),old=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/tin/reference.json.gz',root)))),cases=[];
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sideRecord=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}];
function add(name,file,reference,recorded=[]){
 const mesh=buildTin(structuredClone(file)),[x0,y0,x1,y1]=file.box,positions=[];
 for(const x of [x0-1e-9,x0,x0+1e-9,(x0+x1)/2,x1-1e-9,x1,x1+1e-9])for(const y of [y0-1e-9,y0,(y0+y1)/2,y1,y1+1e-9])positions.push([x,y]);
 positions.push([x1+Number.EPSILON*Math.abs(x1),y0+1],[x0-Number.EPSILON*Math.max(1,Math.abs(x0)),y0+1]);
 for(const [x,y] of recorded.slice(0,600))positions.push([x,y]);
 for(const [a,b] of file.segs.slice(0,32)){
  const p=file.xy[a],q=file.xy[b],dx=q[0]-p[0],dy=q[1]-p[1],length=Math.hypot(dx,dy)||1;
  for(const u of [0,.1,.5,.9,1])for(const d of [-.500000000001,-.5,-.3,-.299999999999,0,.299999999999,.3,.5,.500000000001])positions.push([x0+p[0]+dx*u-d*dy/length,y0+p[1]+dy*u+d*dx/length]);
 }
 const unique=[...new Map(positions.map(p=>[`${p[0]},${p[1]}`,p])).values()].slice(0,1400),queries=[];
 let calls=[],mode='finite';
 const base=(x,y,s)=>{calls.push({x,y,side:sideRecord(s)});if(mode==='missing')throw Error('base');if(mode==='nan')return NaN;if(mode==='inf')return Infinity;return 2.5+x*.003-y*.007+(s===undefined?.75:typeof s==='number'?s*.125:s?.5:0);};
 const sample=tinSampler(mesh,reference,base);
 for(const [x,y] of unique)for(const side of sides)for(const queryMode of ['finite','missing','nan','inf']){
  calls=[];mode=queryMode;let value=null,error=false;try{value=scalar(sample.sample(x,y,sideValue(side)));}catch{error=true;}
  queries.push({x,y,side,mode,calls,value,error,label:sample.labelAt(x,y)});
 }
 cases.push({name,file,reference,triangles:[...mesh.tri],labels:[...mesh.labels],queries});
}
for(const c of old.cases)add(`recorded:${c.key}`,c.file,c.ref,c.samples);
const file=(box=[0,0,8,8],segs=[])=>({box,xy:[[0,0],[8,0],[8,8],[0,8]],h:[[[0,180.1],[1,178.2]],[[0,182.3],[1,177.4]],[[0,184.5],[1,176.6]],[[0,186.7],[1,175.8]]],segs});
add('square-unconstrained',file(),180);
add('square-two-sided-wall',file([0,0,8,8],[[0,2,0,1]]),180);
add('same-side-kerb',file([0,0,8,8],[[0,2,0,0]]),180);
add('cancelled-boundaries',file([-4,-4,4,4]),180);
const bytes=Buffer.from(JSON.stringify({source_sha256:createHash('sha256').update(readFileSync(new URL('src/tin.ts',root))).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('TIN sampler fixture cap');writeFileSync(new URL('rust/tests/fixtures/tin-sampler.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));

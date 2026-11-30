import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {edgeHeightSampler} from '../src/terrain-edges.ts';
const root=new URL('../',import.meta.url),scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sides=[undefined,false,true,0,1,2,255],side=s=>s===undefined?null:{kind:typeof s==='boolean'?(s?'true':'false'):'label',...(typeof s==='number'?{value:s}:{})};
const cases=[];
for(const [name,box] of [['origin',[0,0,4,4]],['fractional',[-1.125,-2.75,3.33,5.125]],['large',[123456.789,234567.123,123706.789,234817.123]],['collapsed-upload',[123456,234567,123456.001,234567.002]]])for(const spacing of [.5,2,4])for(const field of ['curve','nan','inf']){
 const rawCalls=[];
 const raw=(x,y,s)=>{const h=field==='nan'?NaN:field==='inf'?Infinity:Math.sin(x*.01)*3+(y-box[1])**2*.002+(s===true?1:typeof s==='number'?s*.01:0);rawCalls.push({x:scalar(x),y:scalar(y),side:side(s),h:scalar(h)});return h;};
 const sample=edgeHeightSampler(raw,box,spacing),queries=[];
 const [x0,y0,x1,y1]=box;
 const points=[];
 for(const t of [-1e-6,-1e-7,0,1e-8,.01,.25,.5,.75,1-1e-8,1,1+1e-7,1+1e-6]){
  const x=x0+(x1-x0)*t,y=y0+(y1-y0)*t;
  points.push([x0,y],[x1,y],[x,y0],[x,y1],[Math.fround(x0),y],[x0+1e-9,y],[x,y0+1e-9]);
 }
 points.push([x0+(x1-x0)*.5,y0+(y1-y0)*.5],[-0,-0],[0,0]);
 for(let repeat=0;repeat<2;repeat++)for(const [x,y]of points)for(const s of sides)queries.push({x:scalar(x),y:scalar(y),side:side(s),h:scalar(sample(x,y,s))});
 cases.push({name:`${name}:${spacing}:${field}`,box,spacing,queries,rawCalls});
}
const bytes=Buffer.from(JSON.stringify({source:'Actual terrain-edges.ts edgeHeightSampler',sha256:createHash('sha256').update(readFileSync(new URL('src/terrain-edges.ts',root))).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('edge-height fixture cap');const destination=new URL('rust/tests/fixtures/edge-height.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source edge height changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),raw_calls:cases.reduce((n,c)=>n+c.rawCalls.length,0),decoded_bytes:bytes.length}));

// Export the actual default TypeScript terrain sampler, not a second reference model.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {decodeHeights,pointLabels,flatTerraces,terraceAt,heightSampler,stepLineIndex,lineReach,sampling} from '../src/terrain.ts';
const root=new URL('../',import.meta.url),cases=[];
if(sampling.plane!==false||sampling.lines!==true)throw Error('reference sampling defaults changed; audit before exporting');
function add(name,{n,step,corner=[0,0],heights,labels=null,terraces=[],lines=[],unit=.1,ref=180},points){
  const hm=Float32Array.from(heights),lab=labels?.some(x=>x>0)?Uint8Array.from(labels):null;
  const sample=heightSampler(hm,corner,n,step,lab,terraceAt(terraces),flatTerraces(terraces,ref),stepLineIndex(lines,ref,lineReach(step),unit));
  cases.push({name,n,step,corner,heights:[...hm],labels:lab?[...lab]:null,terraces,lines,unit,ref,samples:points.map(([x,y,side=null])=>[x,y,side,sample(x,y,side===null?false:side)])});
}
const points=[];for(const x of [-.01,0,.15,1,3.99,4,5.85,6,6.15,7.99,8,10,12,12.01])for(const y of [-.01,0,3,5.9,8,11.9,12])for(const side of [null,0,1,2,3])points.push([x,y,side]);
add('plain-grid-and-edge-clamp',{n:3,step:4,heights:[0,1,2,3,4,5,6,7,8]},points);
const labels=Array.from({length:16},(_,i)=>i%4>=2?1:0),heights=labels.map((l,i)=>l===1?0:10+Math.floor(i/4)*.3);
const line={l:0,r:1,pts:[[6,-4,189.7,180],[6,4,190.3,180],[6,16,191.2,180]]};
for(const [name,unit,lineOffset]of [['bank',.1,0],['disagreeing-line',.1,20],['centimetre-scan-line',.01,20]]){
  add(name,{n:4,step:4,labels,heights,lines:[{...line,pts:line.pts.map(([x,y,l,r])=>[x,y,l+lineOffset,r])}],unit},points);
}
add('flat-terrace-priority',{n:4,step:4,labels:Array.from({length:16},(_,i)=>Math.floor(i/4)>=2?2:0),heights:Array.from({length:16},(_,i)=>Math.floor(i/4)>=2?20:10),terraces:[{label:2,polys:[[[[0,3],[12,3],[12,12],[0,12]]]]},{label:3,h:215,polys:[[[[4,4],[9,4],[9,9],[4,9]]]]}]},points);
const sliver=Array(16).fill(0);sliver[15]=3;
add('cornerless-sliver',{n:4,step:4,labels:sliver,heights:sliver.map(l=>l===3?30:10)},points);
add('line-ends-overlap-and-missing-heights',{n:4,step:4,labels,heights,lines:[line,{l:0,r:1,pts:[[6,4,191,null],[6,12,190,180]]},{l:1,r:0,pts:[[6,12,180,190],[6,12,180,190]]},{l:0,r:1,pts:[[4,0,null,180],[8,8,190,180]]}]},points);
const map=new URL('public/data/ujezd_now/',root),index=JSON.parse(readFileSync(new URL('index.json',map)));
for(const key of ['1_2','2_1','2_2']){
  const t=JSON.parse(readFileSync(new URL(`tiles/${key}.json`,map))),b=gunzipSync(readFileSync(new URL(`tiles/${key}.height.bin.gz`,map)));
  const ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),n=index.terrain.n,step=index.terrain.step,ref=index.iprRef??180,unit=index.terrain.unit??.1;
  const query=[];
  for(let j=0;j<12;j++)for(let i=0;i<12;i++)for(const side of [null,0,1])query.push([t.box[0]+(i+.17)*step*5,t.box[1]+(j+.41)*step*5,side]);
  for(const l of (t.stepLines??[]).slice(0,24))for(const p of l.pts.slice(0,4))for(const d of [-.3,0,.3])query.push([p[0]+d,p[1]+d,l.l],[p[0]+d,p[1]+d,l.r]);
  add(`ujezd-${key}`,{n,step,corner:t.box.slice(0,2),ref,unit,heights:[...decodeHeights(ab,n,ref,unit)],labels:pointLabels(ab,n),terraces:t.terraces??[],lines:t.stepLines??[]},query);
}
writeFileSync(new URL('rust/tests/fixtures/terrain-sampling.json',root),JSON.stringify({source:'src/terrain.ts heightSampler; plane=false, lines=true',built:index.built,tolerance_m:1e-8,cases})+'\n');
console.log(`Exported ${cases.length} cases, ${cases.reduce((n,c)=>n+c.samples.length,0)} samples`);

// Record source TIN decode/constraint behavior for independent Rust comparison.
import './offline-city.mjs';
import {readFileSync,writeFileSync,copyFileSync,mkdirSync} from 'node:fs';
import {gunzipSync,gzipSync} from 'node:zlib';
import {decodeTin,buildTin,tinSampler} from '../src/tin.ts';
import Delaunator from 'delaunator';
const root=new URL('../',import.meta.url),folder=new URL('rust/tests/fixtures/tin/',root);
mkdirSync(folder,{recursive:true});
const index=JSON.parse(readFileSync(new URL('public/data/praha_now/index.json',root)));
const cases=[];
for(const key of ['0_0','69_52','69_64']){
  const prefix=new URL(`public/data/praha_now/tiles/${key}`,root);
  const meta=JSON.parse(readFileSync(new URL(`${prefix}.json`)));
  const path=new URL(`${prefix}.tin.bin.gz`),b=gunzipSync(readFileSync(path)),ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);
  const file=decodeTin(ab,meta.box),mesh=buildTin(file),ref=index.iprRef??180;
  const {sample,labelAt}=tinSampler(mesh,ref,()=>NaN),samples=[];
  for(let j=0;j<20;j++)for(let i=0;i<20;i++){
    const x=meta.box[0]+(i+.371)/20*(meta.box[2]-meta.box[0]),y=meta.box[1]+(j+.219)/20*(meta.box[3]-meta.box[1]);
    samples.push([x,y,null,sample(x,y),labelAt(x,y)]);
  }
  for(const [a,b,l,r]of file.segs)for(const t of [.1,.5,.9]){
    const p=file.xy[a],q=file.xy[b],x=meta.box[0]+p[0]+(q[0]-p[0])*t,y=meta.box[1]+p[1]+(q[1]-p[1])*t;
    for(const side of [l,r])samples.push([x,y,side,sample(x,y,side),labelAt(x,y)]);
    const length=Math.hypot(q[0]-p[0],q[1]-p[1])||1;
    for(const d of [-.01,.01]){const xx=x-(q[1]-p[1])/length*d,yy=y+(q[0]-p[0])/length*d;samples.push([xx,yy,null,sample(xx,yy),labelAt(xx,yy)]);}
  }
  copyFileSync(path,new URL(`${key}.tin.bin.gz`,folder));
  cases.push({key,file,initial:[...new Delaunator(Float64Array.from(file.xy.flat())).triangles],final_triangles:[...mesh.tri],final_labels:[...mesh.labels],final_segments:[...mesh.segs],triangles:mesh.tri.length/3,kept:mesh.kept,lost:mesh.lost,ref,samples});
  console.log(`${key}: ${file.xy.length} points, ${mesh.tri.length/3} triangles, constraints ${mesh.kept}/${mesh.lost}`);
}
writeFileSync(new URL('reference.json.gz',folder),gzipSync(JSON.stringify({source:'src/tin.ts decodeTin/buildTin/tinSampler',built:index.built,cases})+'\n'));

// Actual source queries on uploaded survey faces. Generated facades/roof details
// and landmark meshes are explicitly outside this raw-IPR checkpoint.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gunzipSync,gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import * as T from 'three';
const {roofLookup}=await import('../src/roofSurface.ts'),{openWater}=await import('../src/river.ts');
const root=new URL('../',import.meta.url),roof=[],water=[];
function addRoof(name,positions,index=null,transform=null){
 const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute(positions.flat(),3));
 if(index)g.setIndex(index);
 const m=new T.Mesh(g);if(transform)m.matrixWorld.fromArray(transform);
 const p=new T.Vector3(),expanded=[];
 for(let i=0;i<(index?.length??positions.length);i++){p.fromBufferAttribute(g.attributes.position,index?.[i]??i).applyMatrix4(m.matrixWorld);expanded.push(Array.from(Float32Array.from(p)));}
 const at=roofLookup(m),samples=[],b=new T.Box3().setFromBufferAttribute(g.attributes.position).applyMatrix4(m.matrixWorld);
 const points=[];
 for(let i=0;i<=32;i++)for(let j=0;j<=32;j++)points.push([b.min.x+(b.max.x-b.min.x)*i/32,-b.max.z+(b.max.z-b.min.z)*j/32]);
 for(let i=0;i<expanded.length;i+=3){const a=expanded[i],b=expanded[i+1],c=expanded[i+2];points.push([a[0],-a[2]],[(a[0]+b[0]+c[0])/3,-(a[2]+b[2]+c[2])/3]);}
 for(const [x,y] of points){const z=at(x,y);samples.push([x,y,Number.isFinite(z)?z:null]);}
 roof.push({name,positions:expanded,samples});g.dispose();m.material.dispose();
}
addRoof('overlap-negative-bins-ridge',[[ -24,3,24],[24,6,24],[-24,4,-24],[24,6,24],[24,7,-24],[-24,4,-24],[-12,12,12],[12,12,12],[-12,12,-12],[-12,30,12],[-12,30,-12],[12,30,12],[0,40,0],[0,41,-1],[0,42,-2]]);
const matrix=new T.Matrix4().compose(new T.Vector3(-13,5,8),new T.Quaternion().setFromEuler(new T.Euler(.13,.46,.1)),new T.Vector3(1.7,.8,1.2));
addRoof('indexed-transformed',[[0,1,0],[12,2,0],[12,4,-12],[0,3,-12]],[0,1,2,0,2,3],matrix.toArray());
const map=new URL('public/data/ujezd_now/',root);
for(const key of ['2_1','2_2','4_2']){
 const meta=JSON.parse(readFileSync(new URL(`tiles/${key}.json`,map))),bytes=gunzipSync(readFileSync(new URL(`tiles/${key}.ipr.bin.gz`,map))),n=bytes.readUInt32LE(0),color=(8+n*18+3)&~3,material=bytes.length===color+n*4?bytes.subarray(color+n*3):null,positions=[];
 for(let i=0;i<n;i++){
   if(material&&[10,11].includes(material[i]&15))continue;
   for(let v=0;v<3;v++){const k=8+i*18+v*6;positions.push([meta.box[0]+bytes.readInt16LE(k)/100,bytes.readInt16LE(k+2)/100,-(meta.box[1]+bytes.readInt16LE(k+4)/100)]);}
 }
 if(positions.length)addRoof(`raw-ipr-${key}`,positions);
 addWater(`mapped-${key}`,meta.areas.water??[],meta.weirs??[],meta.box);
}
function addWater(name,polygons,weirs,box){
 const tile={water:polygons.map(rings=>({rings,box:[Math.min(...(rings[0]??[]).map(p=>p[0])),Math.min(...(rings[0]??[]).map(p=>p[1])),Math.max(...(rings[0]??[]).map(p=>p[0])),Math.max(...(rings[0]??[]).map(p=>p[1]))]})),weirs},samples=[];
 for(let i=0;i<=45;i++)for(let j=0;j<=45;j++){const x=box[0]+(box[2]-box[0])*i/45,y=box[1]+(box[3]-box[1])*j/45;samples.push([x,y,openWater(tile,x,y)]);}
 for(const [x,y] of [[0,5],[0,4.999999999999999],[0,5.000000000000001],[3,4],[3,4.000000000000001]])samples.push([x,y,openWater(tile,x,y)]);
 water.push({name,polygons,weirs,samples});
}
const square=(a,b,c,d)=>[[a,b],[c,b],[c,d],[a,d]];
addWater('nested-evenodd-island-and-zero-weir',[[square(-24,-24,24,24),square(-12,-12,12,12),square(-6,-6,6,6)]],[[[0,0],[0,0]]],[-25,-25,25,25]);
addWater('diagonal-strict-weir',[[square(-24,-24,24,24)]],[[[-12,-9],[12,9]]],[-25,-25,25,25]);
const files=['src/roofSurface.ts','src/river.ts','src/tileWorker.ts'],hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/surfaces.json.gz',root),gzipSync(JSON.stringify({source:'actual roofLookup/openWater; raw survey faces exclude material10/11; generated facade/roof detail and landmarks pending',hashes,roof,water})));
console.log(`Exported ${roof.length} roof and ${water.length} water cases; ${roof.reduce((n,c)=>n+c.samples.length,0)} roof and ${water.reduce((n,c)=>n+c.samples.length,0)} water queries`);

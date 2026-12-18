// Actual Source constructor, routes and simple/close geometry. CPU only.
import './offline-city.mjs';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {createHash} from 'node:crypto';
import * as THREE from 'three';
import proj4 from 'proj4';
const {Funicular}=await import('../src/funicular.ts');
const root=resolve(import.meta.dirname,'..'),data=resolve(root,process.argv.find(a=>a.startsWith('--data='))?.slice(7)??'public/data/praha_now'),indexRaw=readFileSync(join(data,'index.json')),index=JSON.parse(indexRaw),out=resolve(root,process.argv.slice(2).find(a=>!a.startsWith('--'))??'.codex-attachments/cache/funicular-v1.bin');
const hash=b=>createHash('sha256').update(b).digest('hex'),codeHash=p=>hash(Buffer.from(readFileSync(join(root,p),'utf8').replace(/\r\n/g,'\n')));
const [west,south,east,north]=index.bbox_wgs84,crs=`+proj=tmerc +lat_0=${(south+north)/2} +lon_0=${(west+east)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
const service=new Funicular(index.rails,new THREE.Scene(),{clock:{t:0},terrain:()=>null,toLocal:(lon,lat)=>lon>west&&lon<east&&lat>south&&lat<north?proj4('EPSG:4326',crs,[lon,lat]):null});
assert.equal(service.lines.length,2);assert.equal(service.cars.length,3);
const vertices=[],indices=[],pages=[],cars=[];
function page(car,kind,close,mesh){const g=mesh.geometry,p=g.attributes.position,n=g.attributes.normal,c=g.attributes.color,glow=g.attributes.streetGlow;
 assert(g.index&&p.count===n.count&&p.count<12000);const first=vertices.length/10,index_offset=indices.length;
 for(let i=0;i<p.count;i++){const colour=c?[c.getX(i),c.getY(i),c.getZ(i)]:[1,1,1],v=[p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),...colour,glow?.getX(i)??0];assert(v.every(Number.isFinite));vertices.push(...v);}
 for(const i of g.index.array){assert(i<p.count);indices.push(i);}
 g.computeBoundingBox();const id=pages.length;pages.push({car,kind,close,vertex_offset:first,vertices:p.count,index_offset,indices:g.index.count,groups:kind==='frame'?[]:g.groups,bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()]});return id;
}
for(const [id,c]of service.cars.entries()){const simple=page(id,'body',false,c.body);c.body.showDetail(true);const close=page(id,'body',true,c.body),frame=c.frame?page(id,'frame',false,c.frame):null;
 cars.push({id,line:service.lines.indexOf(c.line),flip:c.flip,path:{pts:c.path.pts,cum:c.path.cum,length:c.path.length},simple,close,frame,body_scale:c.body.scale.toArray()});}
assert.equal(pages.length,7);assert(vertices.length*4+indices.length*4<2*1024*1024);
const vb=Buffer.alloc(vertices.length*4),ib=Buffer.alloc(indices.length*4);vertices.forEach((v,i)=>vb.writeFloatLE(v,i*4));indices.forEach((v,i)=>ib.writeUInt32LE(v,i*4));const payload=Buffer.concat([vb,ib]);
const metadata={format:'source_funicular_v1',map:'praha_now',three:THREE.REVISION,index_sha256:hash(indexRaw),sources:['src/funicular.ts','src/petrinCar.ts','src/vehicleFittings.ts','src/tramStreet.ts','src/wear.ts'].map(path=>({path,sha256:codeHash(path)})),generator_sha256:codeHash('scripts/rust-generate-funicular.mjs'),vertex_bytes:vb.length,index_bytes:ib.length,payload_sha256:hash(payload),pages,cars,lines:service.lines.map(l=>({spec:l.spec,length:l.length,mid:l.mid,stops:l.stops})),qualification:'Actual original Source two-line/three-car routes and both LODs. CPU geometry only; no terrain, gameplay or device acceptance.'};
const json=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(12);header.write('SOPFUNI1');header.writeUInt32LE(json.length,8);const bank=Buffer.concat([header,json,payload]);assert(bank.length<4*1024*1024);mkdirSync(dirname(out),{recursive:true});writeFileSync(out,bank,{flag:'wx'});
const arr=s=>'['+[...Buffer.from(s,'hex')].join(',')+']';if(!process.argv.includes('--bank-only'))writeFileSync(join(root,'rust/crates/sop-world/src/models/funicular_descriptor.rs'),'// Actual Source procedural funicular bank.\n'+`pub const BANK_SHA:[u8;32]=${arr(hash(bank))};\n`+`pub const INDEX_SHA:[u8;32]=${arr(metadata.index_sha256)};\n`);
console.log(JSON.stringify({passed:true,output:out,bytes:bank.length,sha256:hash(bank),index_sha256:metadata.index_sha256,lines:2,cars:3,pages:7,vertices:vertices.length/10,indices:indices.length,gpu:false},null,2));

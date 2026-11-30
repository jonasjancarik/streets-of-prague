// Actual dropped boxGeometry and CycleCranks unit box; original CPU factories.
import {carModule as C,three} from './offline-city.mjs';
const {CycleCranks}=await import('../src/cycleCranks.ts');
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
const digest=b=>createHash('sha256').update(b).digest(),u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};
const files=['src/car.ts','src/bags.ts','src/cycleCranks.ts','src/figures.ts'],sources=files.map(file=>({file,sha256:digest(readFileSync(new URL('../'+file,import.meta.url))).toString('hex')}));
const scene=new three.Scene(),cranks=new CycleCranks(scene);cranks.begin();cranks.add(new three.Matrix4(),.25,1);cranks.end();
const geometries=[...C.COURIER_BOXES.map(colour=>C.boxGeometry('ground',colour)),scene.children[0].geometry];
const parts=[Buffer.from('SOPCYP01'),u32(4),u32(4),...sources.map(s=>Buffer.from(s.sha256,'hex'))],records=[];
for(const [id,g]of geometries.entries()){
 const p=g.attributes.position,n=g.attributes.normal,c=g.attributes.color,a=g.attributes.painted,ix=g.index,stride=id===3?24:40;
 if(!ix||p.count!==(id===3?24:48)||ix.count!==(id===3?36:72)||n.count!==p.count||g.groups.length!==(id===3?6:0))throw Error('original part layout changed');
 const data=Buffer.alloc(p.count*stride+ix.count*4);
 for(let i=0;i<p.count;i++){const values=[p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),...(id===3?[]:[c.getX(i),c.getY(i),c.getZ(i),a.getX(i)])];values.forEach((v,j)=>{if(!Number.isFinite(v))throw Error('part nonfinite');data.writeFloatLE(v,i*stride+j*4);});}
 for(let i=0;i<ix.count;i++)data.writeUInt32LE(ix.getX(i),p.count*stride+i*4);
 parts.push(u32(id),u32(p.count),u32(ix.count),u32(stride),data);records.push({id,colour:C.COURIER_BOXES[id]??null,vertices:p.count,indices:ix.count,stride,sha256:digest(data).toString('hex')});
}
const crankColours=scene.children[0].instanceColor.array.slice(0,6);const colourBytes=Buffer.alloc(24);crankColours.forEach((v,i)=>colourBytes.writeFloatLE(v,i*4));parts.push(colourBytes);
const bytes=Buffer.concat(parts),all=Buffer.concat([bytes,digest(bytes)]),manifest=JSON.stringify({schema:'SOPCYP01',sourceScale:1.35,producer:'actual boxGeometry(ground,couriercolour); actual CycleCranks geometry',sources,records,crankColours:[...crankColours],bytes:all.length,sha256:digest(all).toString('hex')},null,2)+'\n';
const descriptor='// Original-source CPU parts; scripts/rust-reference-cycle-parts.mjs.\n#[rustfmt::skip]\npub(super) const HASH:[u8;32]='+JSON.stringify([...digest(all)])+';\n';
const out=new URL('../rust/assets/',import.meta.url);mkdirSync(out,{recursive:true});
for(const [url,b]of [[new URL('cycle-parts-v1.bin',out),all],[new URL('cycle-parts-v1.json',out),Buffer.from(manifest)],[new URL('../rust/crates/sop-world/src/models/cycles_parts_descriptor.rs',import.meta.url),Buffer.from(descriptor)]]){if(process.argv.includes('--check')){if(!readFileSync(url).equals(b))throw Error('stale part '+url.pathname);}else writeFileSync(url,b);}
console.log((process.argv.includes('--check')?'Checked':'Exported')+' actual3bags+crankbox: '+all.length+' bytes');

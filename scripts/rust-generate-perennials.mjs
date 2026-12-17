// Exact indexed park meshes unpacked into the native canopy vertex layout.
import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
registerHooks({load(url,ctx,next){
 const out=next(url,ctx);
 if(url.endsWith('/parkPerennials.ts'))return {...out,source:out.source+'\nexport {plantShape};'};
 return out;
}});
const {plantShape}=await import('../src/map/parkPerennials.ts');
const parts=[],vertices=[];
for(const spires of [false,true])for(const mesh of plantShape(spires)){
 const first=vertices.length/11;
 const {position:p,normal:n,color:c,uv}=mesh.toNonIndexed().attributes;
 for(let i=0;i<p.count;i++)vertices.push(p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),c.getX(i),c.getY(i),c.getZ(i),uv?.getX(i)??0,1-(uv?.getY(i)??0));
 parts.push([first,p.count]);
}
if(!vertices.every(Number.isFinite))throw Error('nonfinite Source plant');
const raw=Buffer.from(Float32Array.from(vertices).buffer),path='rust/assets/park-perennials-v1.bin';
if(process.argv.includes('--check')){
 if(!readFileSync(path).equals(raw))throw Error('changed park geometry');
}else writeFileSync(path,raw,{flag:'wx'});
console.log({parts,bytes:raw.length,sha:createHash('sha256').update(raw).digest('hex')});

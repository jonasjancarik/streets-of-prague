import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {tunnelPrisms,TunnelIndex,splitTunnelEarth} from '../src/map/tunnelEarth.ts';
const root=new URL('../',import.meta.url),cases=[];
const square=(a,b,c,d)=>[[[a,b],[c,b],[c,d],[a,d]]];
function add(name,polys,box,height=0){
 const floor=(x,y)=>.013*x+.019*y,prisms=tunnelPrisms(polys,floor),index=new TunnelIndex(prisms);
 const position=[],normal=[],color=[],uv=[],ids=[],cx=(box[0]+box[2])/2;
 const at=(x,y)=>{const i=position.length/3;position.push(x, floor(x,y)+height+.02*(x-cx)**2, -y);normal.push(.2+.003*x,.8,.1+.004*y);color.push(.3+.001*x,.4+.002*y,.7);uv.push(x/4.8,y/5.15);return i;};
 for(let x=box[0];x<box[2];x+=8)for(let y=box[1];y<box[3];y+=8){const u=Math.min(box[2],x+8),v=Math.min(box[3],y+8);ids.push(at(x,y),at(u,y),at(x,v),at(u,y),at(u,v),at(x,v));}
 const g={position:Float32Array.from(position),normal:Float32Array.from(normal),color:Float32Array.from(color),uv:Float32Array.from(uv),index:Uint32Array.from(ids)},input=[...g.index].map(i=>[...g.position.slice(i*3,i*3+3),...g.normal.slice(i*3,i*3+3),...g.color.slice(i*3,i*3+3),...g.uv.slice(i*2,i*2+2)]);
 const outside=splitTunnelEarth(g,index);
 const vertices=[...g.index].map((i,k)=>[k>=(outside??Infinity)?1:0,...g.position.slice(i*3,i*3+3),...g.normal.slice(i*3,i*3+3),...g.color.slice(i*3,i*3+3),...g.uv.slice(i*2,i*2+2)]);
 cases.push({name,polys,input,vertices});
}
add('straight', [square(-6,-18,6,18)],[-24,-24,24,24]);
add('closed-ring-with-hole', [[...square(-15,-15,15,15).map(r=>[...r,r[0]]),...square(-3,-3,3,3)]],[-24,-24,24,24]);
add('overlap-and-diagonal', [square(-8,-18,4,18),[[[-17,-15],[19,17],[18,18],[-18,-14]]]],[-24,-24,24,24],1.2);
add('above-bore', [square(-6,-18,6,18)],[-24,-24,24,24],9);
add('below-bore', [square(-6,-18,6,18)],[-24,-24,24,24],-18);
add('thin-and-near-plane', [square(-.0000001,-18,.0000001,18),square(-8,-4,8,4)],[-24,-24,24,24],-1.00000001);
const tile=JSON.parse(readFileSync(new URL('public/data/ujezd_now/tiles/4_2.json',root)));
add('ujezd-4_2',tile.structures.filter(s=>s.kind==='tunnel').flatMap(s=>s.polys),tile.box,2);
const files=['src/map/tunnelEarth.ts','node_modules/three/src/extras/ShapeUtils.js'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/tunnel-earth.json.gz',root),gzipSync(JSON.stringify({source:'actual tunnelEarth.ts prisms/index/split; Float32 input, double intersections, arbitrary attached attributes',hashes,cases})));
console.log(`Exported ${cases.length} bore cases and ${cases.reduce((n,c)=>n+c.vertices.length/3,0)} triangles`);

import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {tunnelInterior} from '../src/map/tunnelInterior.ts';
registerHooks({load(url,context,next){
 if(!url.endsWith('/src/ground.ts?rust-reference-tunnel-floor'))return next(url,context);
 const source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})')+`
export function rustTunnelFloor(polys,H){groundHeight=H;groundMax=2;flatMax=0;groundBox=null;sideOf=null;kerbField=null;roadBoxes=null;afloat=false;try{return polygons(polys);}finally{groundHeight=null;groundMax=8;}}
`;
 return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {rustTunnelFloor}=await import('../src/ground.ts?rust-reference-tunnel-floor');
const root=new URL('../',import.meta.url),cases=[];
const square=(a,b,c,d)=>[[[a,b],[c,b],[c,d],[a,d]]];
function add(name,polys,box,lines,depth=8){
 const H=(x,y)=>.013*x+.019*y,cx=(box[0]+box[2])/2,cy=(box[1]+box[3])/2,T=(x,y)=>H(x,y)+depth+.02*(y-cy)+.001*(x-cx)**2;
 const floor=rustTunnelFloor(polys,H),shell=tunnelInterior(polys,floor,lines,box,T,H);
 const flat=g=>[...g.index].map(i=>[...g.position.slice(i*3,i*3+3),...g.normal.slice(i*3,i*3+3),...(g.uv?.slice(i*2,i*2+2)??[0,0])]);
 cases.push({name,polys,box,lines,depth,floor:flat(floor),roof:flat(shell.roof),walls:flat(shell.walls)});
}
const box=[-24,-24,24,24],polys=[square(-6,-18,6,18)];
for(const depth of [0,2.8,3.05,8])add('depth-'+depth,polys,box,[[[0,-18],[0,18]]],depth);
add('offset-guide',polys,box,[[[4,-18],[4,0],[3,18]]]);
add('fallback-no-network',polys,box,[]);
add('continued-at-tile-edge',[square(-6,-24,6,24)],box,[[[0,-24],[0,24]]]);
add('hole-in-cross-section',[[...square(-12,-18,12,18),...square(-2,-5,2,5)]],box,[[[-6,-18],[-6,18]],[[6,-18],[6,18]]]);
const tile=JSON.parse(readFileSync(new URL('public/data/ujezd_now/tiles/4_2.json',root)));
const tunnel=tile.structures.find(s=>s.kind==='tunnel');
add('ujezd-4_2',tunnel.polys,tile.box,tile.drive.filter(e=>e.tunnel&&(e.level===undefined||e.level===tunnel.level)).map(e=>e.pts));
const files=['src/map/tunnelInterior.ts','src/ground.ts'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/tunnel-interior.json.gz',root),gzipSync(JSON.stringify({source:'actual tunnelInterior.ts; source ground.ts 2m floor; analytic sloped floor and variable cover',hashes,cases})));
console.log(`Exported ${cases.length} lining cases and ${cases.reduce((n,c)=>n+(c.roof.length+c.walls.length)/3,0)} triangles with UVs`);

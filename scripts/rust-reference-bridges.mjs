// Execute the actual private ground.ts bridge builders without modifying the
// shipped module. Chrome level masks are retained from rust-reference-levels.
import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {Color} from 'three';
registerHooks({load(url,context,next){
  if(!url.endsWith('/src/ground.ts?rust-reference-bridges'))return next(url,context);
  const source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})')+`
export function rustReferenceBridge(polys,box,cells,H,T,stone,surveyed){
 groundHeight=H;groundMax=2;flatMax=0;groundBox=null;sideOf=null;kerbField=null;roadBoxes=null;afloat=false;
 try{return deckSlab(polys,box,{box,w:Math.ceil((box[2]-box[0])*2),h:Math.ceil((box[3]-box[1])*2),cells},H,T,1,stone,surveyed);}
 finally{groundHeight=null;groundMax=8;}
}
`;
  return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {rustReferenceBridge}=await import('../src/ground.ts?rust-reference-bridges');
const root=new URL('../',import.meta.url),cases=[];
const square=(a,b,c,d)=>[[[a,b],[c,b],[c,d],[a,d]]];
function add(name,polys,box,cells,stone=false,surveyed=null,joined=false){
  const H=(x,y)=>8+.02*x+.01*y+.003*x*x,T=joined?(x,y)=>H(x,y)-.4:()=>0;
  const meshes=rustReferenceBridge(polys,box,cells,H,T,stone,surveyed);
  const vertices=meshes.flatMap(m=>{const c=new Color(m.color).toArray();return [...m.geometry.index].map(i=>[...m.geometry.position.slice(i*3,i*3+3),...m.geometry.normal.slice(i*3,i*3+3),...c]);});
  cases.push({name,polys,box,cells,stone,surveyed,joined,vertices});
}
const box=[-12,-12,12,12],polys=[square(-8,-6,8,6)];
const cells=Array.from({length:48*48},(_,i)=>{const x=-12+(i%48+.5)/2,y=12-(Math.floor(i/48)+.5)/2;return x>-8&&x<8&&y>-6&&y<6?255:0;});
add('plain-curved',polys,box,cells);
add('stone-balusters',polys,box,cells,true);
add('surveyed-low-lip-and-steel',polys,box,cells,false,{road:[square(-8,-6,8,6)],pavement:[]});
add('join-suppresses-side',polys,box,cells,false,null,true);
const hole=[...square(-8,-6,8,6),...square(-2,-2,2,2)];
const holeCells=cells.map((v,i)=>{const x=-12+(i%48+.5)/2,y=12-(Math.floor(i/48)+.5)/2;return Math.abs(x)<2&&Math.abs(y)<2?0:v;});
add('surveyed-lightwell', [hole],box,holeCells,false,{road:[hole],pavement:[]});
add('surveyed-reversed-lightwell', [hole.map(r=>r.toReversed())],box,holeCells,false,{road:[hole],pavement:[]});
const source=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/levels.json.gz',root))));
for(const c of source.cases)for(const [i,s] of c.structures.entries())if(s.kind==='bridge'){
  add(c.name+'-plain',s.polys,c.box,c.masks[i]);
  if(c.name==='ujezd-3_2')add(c.name+'-stone',s.polys,c.box,c.masks[i],true);
  if(s.deckSurface)add(c.name+'-surveyed',s.polys,c.box,c.masks[i],false,s.deckSurface);
}
const files=['src/ground.ts','node_modules/three/src/extras/ShapeUtils.js','node_modules/three/src/extras/Earcut.js'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/bridges.json.gz',root),gzipSync(JSON.stringify({source:'actual ground.ts deckSlab/finish, 2m refinement; recorded Chrome level masks; analytic heights',hashes,cases})));
console.log(`Exported ${cases.length} bridge cases and ${cases.reduce((n,c)=>n+c.vertices.length/3,0)} oriented triangles`);

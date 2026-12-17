// Reference-only exports. The test bridge runs the actual private stepWalls and
// quad helpers without changing the shipped TypeScript file or its defaults.
import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import {stepEdges,stampEdges,parapetArrays,stepSides} from '../src/stepEdges.ts';
import {byLevel,bridgeApproaches} from '../src/roadLevels.ts';
import {clipLine} from '../src/map/geo.ts';
import {shortenInto} from '../src/stepEdges.ts';
import {edgeHeightSampler} from '../src/terrain-edges.ts';
import {TerrainStepIndex,cutTerrainSteps} from '../src/terrain-cut.ts';
import {wallArrays} from '../src/map/buildings.ts';
import {Color} from 'three';
registerHooks({load(url,context,next){
  if(!url.endsWith('/src/ground.ts?rust-reference-walls'))return next(url,context);
  const source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})')+`
export function rustReferenceWalls(steps,water,box,height,door){
 const sides=stepSides(steps,water);if(!sides)return {quay:null,dry:null,fill:null};
 const [x0,y0,x1,y1]=box;
 const border=(a,b)=>[[0,x0],[0,x1],[1,y0],[1,y1]].some(([k,v])=>Math.abs(a[k]-v)<.05&&Math.abs(b[k]-v)<.05);
 const lines=[],owners=[];
 sides.outlines.forEach((poly,o)=>{for(const ring of poly){let cur=[];for(let i=0;i<ring.length;i++){const a=ring[i],b=ring[(i+1)%ring.length];if(border(a,b)){if(cur.length>1){lines.push(cur);owners.push(sides.owners[o]);}cur=[];continue;}if(!cur.length)cur.push(a);cur.push(b);}if(cur.length>1){lines.push(cur);owners.push(sides.owners[o]);}}});
 groundHeight=edgeHeightSampler(height,box,STEP_FINE);terraceSides=sides;stepIndex=new TerrainStepIndex(sides.outlines);
 doorAt=door;doorFill=door?{dark:quads(),frame:quads(true),uv:[]}:null;
 try{return {...stepWalls(lines,owners),frame:doorFill?{...joined(polygons([]),doorFill.frame),uv:new Float32Array(doorFill.uv)}:null,fill:doorFill?joined(polygons([]),doorFill.dark):null};}
 finally{groundHeight=terraceSides=stepIndex=doorAt=doorFill=null;}
}
`;
  return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {rustReferenceWalls}=await import('../src/ground.ts?rust-reference-walls');
const root=new URL('../',import.meta.url),cases=[];
const square=(a,b,c,d)=>[[[a,b],[c,b],[c,d],[a,d]]];
function add(name,terraces,water,ways=[],height=[0,0,3,7],box=[-20,-20,20,20],curve=0,door=null){
  const raw=(x,y,side=0)=>(height[side]??height[0])+.02*x+.01*y+curve*x*x;
  const edges=stepEdges(terraces??undefined,water,raw,box,ways),parapets=parapetArrays(edges),w=Math.ceil((box[2]-box[0])*2),h=Math.ceil((box[3]-box[1])*2),cells=new Uint8Array(w*h);
  stampEdges(edges,cells,w,h,(x,y)=>[(x-box[0])*2,(y-box[1])*2]);
  const {quay,dry,frame,fill}=rustReferenceWalls(terraces??undefined,water,box,raw,door===null?null:()=>({floor:door,height:4.4,rail:false,wx:0,wy:0}));
  const triangles=(g,uv=false)=>g?[...g.index].flatMap(i=>[...g.position.slice(i*3,i*3+3),...g.normal.slice(i*3,i*3+3),...(uv?g.uv.slice(i*2,i*2+2):[])]):[];
  const flat=a=>[...a.position].flatMap((_,i)=>i%3?[]:[...a.position.slice(i,i+3),...a.normal.slice(i,i+3)]);
  const sample=[];const edgeSample=edgeHeightSampler(raw,box,2);
  for(const p of [[box[0],box[1]+.13],[box[2],box[3]-.19],[box[0]+.01,box[1]+.13],[0,0]])for(const side of [null,0,1,2])sample.push([...p,side,edgeSample(...p,side===null?false:side)]);
  const sides=stepSides(terraces??undefined,water),cuts=[];
  if(sides){
    const stepIndex=new TerrainStepIndex(sides.outlines);
    const inputs=[[[-19,-19],[19,-19],[0,19]],[[-19,-19],[0,19],[19,-19]],[[-20,0],[20,0],[0,.001]]];
    for(let x=box[0];x<box[2];x+=8)for(let y=box[1];y<box[3];y+=8){const u=Math.min(x+8,box[2]),v=Math.min(y+8,box[3]);inputs.push([[x,y],[u,y],[x,v]],[[u,y],[u,v],[x,v]]);}
    for(const input of inputs){
      const extra=input.map(([x,y])=>.1+.001*x+.002*y);
      const cut=cutTerrainSteps(input.flatMap(([x,y])=>[x,0,-y]),[0,1,2],extra,sides.at,stepIndex);
      cuts.push({input,extra,triangles:cut.idx.map(i=>[cut.side[i],cut.pos[i*3],-cut.pos[i*3+2],cut.extra[i]])});
    }
  }
  cases.push({name,terraces,water,ways,height,box,curve,door,edges,parapets:flat(parapets),quay:triangles(quay,true),dry:[...triangles(dry,true),...triangles(frame,true)],fills:triangles(fill),solid:[...cells].flatMap((v,i)=>v?[i]:[]),edge_samples:sample,cuts});
}
add('missing-steps',null,[square(-8,-8,8,8)]);
add('island-hole',[{label:2,polys:[[...square(-8,-8,8,8),...square(-2,-2,2,2)]]}],[]);
add('adjacent-and-flat-water',[{label:2,polys:[square(-8,-8,0,8)]},{label:3,polys:[square(0,-8,8,8)]},{label:4,h:189,polys:[square(-3,-3,3,3)]},{label:1,polys:[square(-12,-12,12,12)]}],[],[],[0,-2,3,7,9]);
for(const drop of [.7999,.8,2.4999,2.5])add('water-drop-'+drop,[{label:1,polys:[square(-8,-8,8,8)]}],[],[],[drop,0]);
add('awash-bank',[{label:1,polys:[square(-8,-8,8,8)]}],[],[],[0,2]);
add('crossing-and-parallel',[{label:2,polys:[square(-8,-8,8,8)]}],[],[{pts:[[-15,0],[15,0]],half:2,hw:'drive'},{pts:[[-15,4],[15,4]],half:null,hw:'legacy'},{pts:[[-8,-15],[-8,15]],half:2,hw:'parallel'}]);
add('boundary-and-curved-edge',[{label:2,polys:[square(-20,-12,10,12)]}],[],[],[0,0,3],[-20,-20,20,20],.003);
add('portal-lintel',[{label:2,polys:[square(-8,-8,8,8)]}],[],[],[0,0,8],[-20,-20,20,20],0,0);
// Real outline topology with the same analytic side-height model. Actual map
// height sampling is checked independently by rust-reference-terrain.mjs.
for(const key of ['1_2','2_2']){
  const tile=JSON.parse(readFileSync(new URL(`public/data/ujezd_now/tiles/${key}.json`,root)));
  add(`ujezd-${key}-outlines`,tile.terraces,tile.areas.water??[],[],Array.from({length:256},(_,i)=>i===1?0:i*3),tile.box);
}
const road={pts:[[-30,0],[0,0],[30,0]],bridge:true,level:1,levels:[[0,0],[10,1],[40,0]],width:8};
const topology=[{edge:road,spans:byLevel(road),approaches:bridgeApproaches(road),clipped:clipLine(road.pts,[-20,-10,20,10]),shortened:shortenInto(road.pts,[[-30,0],[30,0]],4)}];
const garden_walls=[
  [{pts:[[-3,-2],[3,4]],h:2,kind:'wall'},{pts:[[2,4],[4,3]],kind:'wall'}],
  [{pts:[[-4,4],[4,-4]],kind:'city_wall'},{pts:[[4,-4],[8,-4]],kind:'castle_wall',h:7}],
  [{pts:[[0,0],[0,4]],h:0},{pts:[[-1.0000001,2.0000002],[-1.0000001,2.0000002]],h:1}],
].map(walls=>{
  const a=wallArrays({walls},(x,y)=>(x<0?3:8)+.02*x+.01*y+.003*x*x);
  return {walls,vertices:[...a.position].flatMap((_,i)=>i%3?[]:[...a.position.slice(i,i+3),...a.normal.slice(i,i+3)])};
});
writeFileSync(new URL('rust/tests/fixtures/steps-e0af0444.json.gz',root),gzipSync(JSON.stringify({source:'src/stepEdges.ts; ground.ts stepWalls via test-only in-memory bridge; map/buildings.ts wallArrays',cases,topology,garden_walls,dry_color:new Color('#9d988c').toArray(),quay_color:new Color('#7c776c').toArray()})));
console.log(`Exported ${cases.length} step cases, ${cases.reduce((n,c)=>n+c.edges.length,0)} collision edge pieces, ${cases.reduce((n,c)=>n+c.cuts.length,0)} triangle cuts`);

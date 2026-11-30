// Actual source Car.move/collideGrid with already-qualified raster cells and
// retained TreeEscape objects. No native registry, alternate handling or actors.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
new C.CarPool(new three.Scene()).prepare(['hatch','sedan','van'].map(type=>({type})));
const {TreeEscape}=await import('../src/treeEscape.ts'),{Geo,Grid}=await import('../src/map/geo.ts'),{PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts');
const input=readFileSync(new URL('rust/tests/fixtures/tree-escape.json.gz',root)),base=JSON.parse(gunzipSync(input)),objects=base.objects.map(t=>({...t})),id=t=>t?objects.indexOf(t):null;
const snapshot=t=>t?{ignored:id(t.ignored),direction:t.direction,tree:id(t.tree),touched:id(t.touched),time:t.time,gap:t.gap,x:t.x,y:t.y,seeking:t.seeking}:null;
const A=base.ownership[0].owners[0][1],B=base.ownership[1].owners[0][1];
const scenarios=[
 {name:'fresh',escape:'none'}, {name:'seeking',escape:'seeking'},
 {name:'ignored',escape:'ignored'}, {name:'equal-shape-distinct',escape:'other'},
 {name:'absent-callback',escape:'ignored',absent:true},
 {name:'loose',escape:'ignored',role:'other'}, {name:'police',escape:'seeking',role:'police'},
 {name:'player-touch',escape:'seeking',touch:true}, {name:'loose-touch',escape:'seeking',role:'other',touch:true},
 {name:'upper-level',escape:'ignored',level:1}, {name:'undefined-level',escape:'ignored',level:null},
 {name:'freed-raw-stale-trunks',escape:'seeking',raw_clear:true},
 {name:'overlap-ownerless',escape:'ignored',raster:3},
 {name:'wall-ownerless',escape:'ignored',raster:4},
 {name:'rim-clear',escape:'seeking',rim:'clear'},
 {name:'rim-air',escape:'seeking',rim:'air'},
 {name:'rim-high',escape:'seeking',rim:'high'},
 {name:'rim-low',escape:'seeking',rim:'low'},
 {name:'ignored-before-rim',escape:'ignored',rim:'high'},
];
const runs=[];
for(const kind of ['hatch','sedan','van'])for(const h of [0,.71])for(const method of ['collideGrid','move'])for(const scenario of scenarios){
 const def={kind,h,method,role:'player',level:0,raster:0,...scenario},c=new C.Car(kind,()=>.5,.61,.27,h);c.spec=C.TYPES[kind];c.variant=null;c.mass=c.spec.mass;c.mode=def.role==='player'?'player':def.role==='police'?'police':'loose';c.vx=4;c.vy=-.2;c.w=.3;
 if(def.level===null)delete c.level;else c.level=def.level;c.gz=0;c.touchDriving=!!def.touch;
 if(def.rim)c.physics=new PhysicalHandling(c,drivingSpec(c.spec),C.axlesOf(c),()=>0);
 if(def.escape!=='none'){
  const t=c.treeEscape=new TreeEscape(),trunk=objects[def.escape==='other'?B:A];t.begin(c,1);t.hit(trunk);t.end(c,0);
  if(def.escape!=='seeking'){t.begin(c,1);t.hit(trunk);t.end(c,1);}else t.begin(c,1);
 }
 const init=snapshot(c.treeEscape),source=base.ownership[def.raster],cells=new Uint8Array(1600);for(const[i,v]of source.raw)cells[i]=v;
 if(def.raw_clear)cells.fill(0);const grid=new Grid(new Geo({size:[20,20],origin:[10,10]}),2,null,cells),owners=new Map(source.owners.map(([i,n])=>[i,objects[n]])),queries=[];
 const record=(kind,x,y,value)=>queries.push({kind,x,y,value,touched:id(c.treeEscape?.touched)});
 const view={at(x,y){const value=grid.at(x,y);record('at',x,y,value);return value;}};
 if(!def.absent)view.trunkAt=(x,y)=>{const value=c.level===0?owners.get(grid.indexAt(x,y)):undefined;record('trunk',x,y,id(value));return value;};
 if(def.rim)view.rim=(x,y)=>{const value=def.rim==='air'?'air':def.rim==='clear'?null:{top:def.rim==='high'?4:-4,foot:-5,nx:-1,ny:0};record('rim',x,y,value==='air'?{kind:'air'}:value?{kind:'wall',...value}:{kind:'clear'});return value;};
 const impact=c[method](...(method==='move'?[1/30,view]:[view]));
 runs.push({definition:def,initial:init,queries,impact,body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage],escape:snapshot(c.treeEscape),damage:{blows:c.blows,version:c.dentVersion,broken:c.broken,ram:!!c.ram}});
}
const hashes=Object.fromEntries(['src/car.ts','src/treeEscape.ts','src/map/geo.ts','src/physicalHandling.ts','public/cars.glb'].map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
hashes['rust/tests/fixtures/tree-escape.json.gz']=createHash('sha256').update(input).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/trunk-motion.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.move/collideGrid/TreeEscape and actual Grid over source stampTrunks data; certified empty dynamic registries, no native provider admission',hashes,objects:base.objects,ownership:base.ownership,primary:A,other:B,runs}),{level:9}));
console.log(JSON.stringify({runs:runs.length,queries:runs.reduce((n,r)=>n+r.queries.length,0),trunk_queries:runs.reduce((n,r)=>n+r.queries.filter(q=>q.kind==='trunk').length,0),rim_queries:runs.reduce((n,r)=>n+r.queries.filter(q=>q.kind==='rim').length,0)}));

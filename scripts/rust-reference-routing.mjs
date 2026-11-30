// Golden outputs execute the actual TypeScript Route, findWay, walkingSearch and Heap.
import './offline-city.mjs';
import {City} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const N=await import('../src/network.ts'), S=await import('../src/satnav.ts'), W=await import('../src/walkingDirections.ts'), P=await import('../src/pathfinding.ts');
const root=new URL('../',import.meta.url), source=readFileSync(new URL('src/tiles.ts',root),'utf8'), ast=ts.createSourceFile('tiles.ts',source,ts.ScriptTarget.Latest,true);
const cls=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld'), method=cls?.members.find(n=>n.name?.getText(ast)==='around');
if(!method)throw Error('actual TileWorld.around moved');
const Around=new Function(ts.transpileModule(`class Around { ${method.getText(ast)} }; return Around;`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)();
const city=new City('centrum'),keys=['8_4','8_5','8_6'];
const edge=(id,u,v,pts,patch={})=>({id,u,v,pts,hw:'residential',width:8,...patch});
const e=(id,u,v,a,b,patch={})=>edge(id,u,v,[a,b],patch);
const drive=[e('ab','a','b',[0,0],[100,0],{name:'First'}),e('ba','b','a',[100,0],[0,0]),e('bc','b','c',[100,0],[100,100],{name:'Steps Road',levels:[[0,0],[50,2]]}),e('cb','c','b',[100,100],[100,0]),e('cd','c','d',[100,100],[200,100],{name:'Upper',level:2}),e('de','d','e',[200,100],[300,130],{bridge:true}),e('bf','b','f',[100,0],[200,0],{hw:'primary',maxspeed:60,name:'Fast'}),e('fd','f','d',[200,0],[200,100],{hw:'primary',name:'Fast'}),e('bd','b','d',[100,0],[200,100],{hw:'service',width:4}),e('xy','x','y',[1000,0],[1100,0],{oneway:true}),e('ties1','b','t',[100,0],[200,20]),e('ties2','b','tt',[100,0],[200,-20])];
const walk=[e('ab','a','b',[0,0],[100,0],{hw:'footway',width:2}),e('bc','b','c',[100,0],[100,100],{hw:'steps',width:2,name:'Stairs',levels:[[0,0],[50,2]]}),e('cd','c','d',[100,100],[200,100],{hw:'footway',width:2,level:2,name:'Upper'}),e('de','d','e',[200,100],[300,130],{hw:'footway',width:2,bridge:true}),e('bf','b','f',[100,0],[200,0]),e('fd','f','d',[200,0],[200,100]),e('bd','b','d',[100,0],[200,100],{hw:'footway',width:2}),e('xy','x','y',[1000,0],[1100,0],{hw:'footway',width:2}),e('over','o','p',[0,0],[100,0],{hw:'footway',width:2,level:2}),e('under','u','v',[0,0],[100,0],{hw:'footway',width:2,tunnel:true}),e('zero','z','zz',[0,50],[0,50],{hw:'footway',width:2})];
drive.push(e('tie1join','t','z',[200,20],[300,0]),e('tie2join','tt','z',[200,-20],[300,0]),e('tiegoal','z','zg',[300,0],[400,0]));
// A road and an almost equally long pavement: later roadside legs cost 1.08,
// while the first partial edge and final projection deliberately do not.
walk.push(e('road','b','rb',[100,0],[200,-1]),e('pavement1','b','pb',[100,0],[150,-10],{hw:'footway',width:2}),e('pavement2','pb','rb',[150,-10],[200,-1],{hw:'footway',width:2}),e('walkgoal','rb','wg',[200,-1],[300,-1],{hw:'footway',width:2}));
const datasets=[{name:'source-boundaries',batches:[{key:'all',drive,walk}]},{name:'centrum-source-tile-neighbours',batches:keys.map(key=>({key,drive:city.tile(key).drive??[],walk:city.tile(key).walk??[]}))}];
// Long chain qualifies actual 32-pop yield points and the 7,000-pop source cap.
datasets.push({name:'walking-yield-and-cap',batches:[{key:'all',drive:[],walk:Array.from({length:7105},(_,i)=>e('chain'+i,'n'+i,'n'+(i+1),[i,0],[i+1,0],{hw:'footway',width:2}))}]});
const path=p=>({pts:p.pts,cum:p.cum,angs:p.angs,length:p.length});
const driveWay=w=>w&&({edges:w.edges.map(e=>e.n),line:path(w.line),levels:w.lv,turns:w.turns,reached:w.reached});
const walkWay=w=>w&&({line:path(w.line),turns:w.turns,reached:w.reached,streets:w.streets,nearest_path:w.nearestPath});
for(const d of datasets){
 d.driving=[]; d.walking=[];d.routes=[];
 const build=kind=>{const graph=new N[kind==='drive'?'DriveGraph':'WalkGraph'](),batches=new Map(d.batches.map(b=>[b.key,graph.add(b[kind])]));return {graph,batches};};
 const nearFor=({graph,batches},kind,record)=>(x,y,r)=>{
  let list;
  if(d.name==='centrum-source-tile-neighbours'){
   const host=new Around();Object.assign(host,{T:city.T,ox:city.ox,oy:city.oy,has:(i,j)=>city.available.has(`${i}_${j}`)});
   list=host.around(x,y,r).flatMap(k=>batches.get(k)??[]);
  }else list=graph.edges;
  record.push({point:[x,y],radius:r,edges:list.map(e=>e.n)});return list;
 };
 const driveInputs=d.name==='source-boundaries' ? [[10,0,0,80,0],[10,0,0,180,100],[80,0,Math.PI,10,0],[10,0,0,1050,0],[10,0,0,5000,5000],[9999,9999,0,80,0],[100,70,Math.PI/2,180,100],[200,100,0,290,128],[1000,0,Math.PI,1010,0],[10,0,0,200,20],[10,0,0,380,0]] : d.name==='centrum-source-tile-neighbours' ? [[0,-184,0,100,-400],[0,-184,Math.PI/2,200,-100],[-50,-300,0,0,150],[0,-184,0,10000,10000]] : [];
 for(const [x,y,h,gx,gy] of driveInputs){const host=build('drive'),near=[];const from={x,y,h},goal={x:gx,y:gy};d.driving.push({from,goal,near,expected:driveWay(S.findWay(host.graph,nearFor(host,'drive',near),from,goal))});}
 const walkInputs=d.name==='source-boundaries' ? [
  [{x:10,y:1},{x:80,y:1},'all'],[{x:80,y:1},{x:10,y:1},'all'],[{x:10,y:0},{x:180,y:100,level:2},'all'],
  [{x:10,y:0},{x:1050,y:0},'all'],[{x:10,y:0},{x:5000,y:5000},'all'],[{x:9999,y:9999},{x:10,y:0},'all'],
  [{x:10,y:1,level:2},{x:80,y:1,level:2},'all'],[{x:10,y:1,level:-1},{x:80,y:1,level:-1},'all'],
  [{x:10,y:1,level:0},{x:80,y:10},'pin-wall'],[{x:10,y:0},{x:10,y:10},'pin-wall'],
  [{x:100,y:70,level:2},{x:200,y:110},'raw-level'],[{x:10,y:1},{x:80,y:1},'none'],
  [{x:10,y:1},{x:80,y:1},'all',2,true],
  [{x:10,y:0},{x:280,y:-1},'all'],[{x:110,y:-.1},{x:280,y:-1},'all'],
  [{x:100,y:70,level:2},{x:110,y:80,level:2},'raw-level'],
  [{x:1,y:0},{x:-70,y:0},'all'],[{x:2,y:0},{x:-70,y:0},'all'],[{x:3,y:0},{x:-70,y:0},'all'],
 ] : d.name==='centrum-source-tile-neighbours' ? [[{x:0,y:-184,level:0},{x:100,y:-400},'all',2],[{x:0,y:-184,level:0},{x:200,y:-100},'all'],[{x:-50,y:-300},{x:0,y:150},'pin-wall'],[{x:0,y:-184},{x:10000,y:10000},'all',2]] : [[{x:.2,y:0},{x:180,y:0},'all',2],[{x:.2,y:0},{x:7104.8,y:0},'all',0],[{x:.2,y:0},{x:7104.8,y:0},'all',2]];
 for(const [from,goal,policy,clock_step=0,reload=false] of walkInputs){
  const host=build('walk'),near=[],access=[],clock=[],steps=[];let time=0;
  const accessible=(a,b,level)=>{const result=policy==='none'?false:policy==='pin-wall'?b[1]<5:policy==='raw-level'?level===2:true;access.push({a,b,level,result});return result;};
  Object.defineProperty(performance,'now',{value:()=>{time+=clock_step;clock.push(time);return time;},configurable:true});
  const search=W.walkingSearch({graph:host.graph,near:nearFor(host,'walk',near),accessible},from,goal);let expected;
  for(let i=0;i<1000;i++){const step=search.next();steps.push(step.done?'complete':'yield');if(step.done){expected=walkWay(step.value);break;}if(reload&&i===0){for(const b of d.batches){host.graph.remove(host.batches.get(b.key));host.batches.set(b.key,host.graph.add(b.walk));}}}
  if(expected===undefined)throw Error('unbounded source search');
  d.walking.push({from,goal,policy,clock_step,reload,near,access,clock,steps,expected});
 }
 if(d.name!=='walking-yield-and-cap'){
  const {graph}=build('drive');d.turns=[];
  for(const edge of graph.edges.slice(0,100))for(const next of graph.out.get(edge.v)??[])d.turns.push({edge:edge.n,next:next.n,kind:S.turnAt(graph,edge,next)});
 }
 if(d.name!=='walking-yield-and-cap')for(const options of [{main:false,lean:false,pick:null},{main:true,lean:true,pick:null},{main:false,lean:true,pick:'last'},{main:false,lean:false,pick:'none'}]){
  const host=build('drive');if(!host.graph.edges.length)continue;
  const start=host.graph.edges[0],random=[],picks=[];let n=0;
  const rng=()=>{const value=[0,.75,.2,.999999999][n++%4];random.push(value);return value;};
  const pick=options.pick?(edge,opts)=>{const chosen=options.pick==='last'?opts.at(-1)??null:null;picks.push({edge:edge.n,opts:opts.map(e=>e.n),chosen:chosen?.n??null});return chosen;}:undefined;
  const r=new N.Route(host.graph,start,3,rng,options.main,pick,options.lean),events=[];
  const snapshot=()=>{const out=Array(10).fill(12345),pieces=r.ahead(6,150,out);return {s:r.s,dead:r.dead,ended:r.ended,head:r.head.n,plan:r.plan?.map(e=>e.n)??null,legs:r.legs.map(l=>({edge:l.edge?.n??null,s0:l.s0,s1:l.s1,turn:l.turn??null,speed:l.speed??null,path:path(l.path)})),looks:[-1,0,4,40,400].map(d=>({d,...r.lookahead(d)})),to:host.graph.edges.slice(0,8).flatMap(e=>[-1,0,5,e.path.length].map(s=>({edge:e.n,s,d:r.to(e,s)}))),pieces,out,random:random.length,picks:picks.length};};
  events.push({op:'start',expected:snapshot()});
  const planned=[];let next=r.head;for(let i=0;i<3;i++){next=(host.graph.out.get(next.v)||[]).find(e=>e!==next.twin);if(!next)break;planned.push(next);}
  r.follow([...planned]);events.push({op:'follow',plan:planned.map(e=>e.n),expected:snapshot()});
  const corner=r.advance(Math.max(0,r.legs[0].s1-r.s)+1);events.push({op:'advance',ds:Math.max(0,events.at(-1).expected.legs[0].s1-events.at(-1).expected.s)+1,point:corner,expected:snapshot()});
  const continuation=(host.graph.out.get(r.head.v)||[]).slice(0,1);r.follow([...continuation]);events.push({op:'follow',plan:continuation.map(e=>e.n),expected:snapshot()});
  r.follow(null);events.push({op:'follow',plan:null,expected:snapshot()});
  for(const ds of [50,44,10,-2,180]){const point=r.advance(ds);events.push({op:'advance',ds,point,expected:snapshot()});}
  r.follow([]);events.push({op:'follow',plan:[],expected:snapshot()});
  const point=r.advance(10000);events.push({op:'advance',ds:10000,point,expected:snapshot()});
  r.follow(null);events.push({op:'follow',plan:null,expected:snapshot()});
  if(d.name==='source-boundaries'){
   const head=r.head,receipt=host.batches.get('all');host.graph.remove(receipt);host.batches.set('all',host.graph.add(d.batches[0].drive));
   r.follow(null);events.push({op:'reload',retained:head.n,expected:snapshot()});
   const point=r.advance(150);events.push({op:'advance',ds:150,point,expected:snapshot()});
  }
  d.routes.push({options,start:start.n,random,picks,events});
 }
}
const heap=new P.Heap(),heapInput=[[3,'a'],[1,'b'],[1,'c'],[1,'d'],[2,'e'],[1,'f'],[3,'g']],heapOutput=[];for(const x of heapInput)heap.push(x);while(heap.size)heapOutput.push(heap.pop());
const aheadBoundaries=[];
const captureAhead=(name,r,back,fwd)=>{const out=[];const pieces=r.ahead(back,fwd,out);aheadBoundaries.push({name,s:r.s,legs:r.legs.map(l=>({pts:l.path.pts,s0:l.s0,s1:l.s1})),back,fwd,pieces,out});};
const boundaryGraph=new N.DriveGraph(),be=boundaryGraph.add([e('in','p','q',[0,0],[60,0],{width:9,oneway:true}),e('out','q','r',[60,0],[60,-100],{width:9,oneway:true}),e('after','r','s',[60,-100],[200,-100],{width:9,oneway:true})]);
const boundaryRoute=new N.Route(boundaryGraph,be[0],0,()=>.5);boundaryRoute.follow([be[1],be[2]]);boundaryRoute.advance(54);boundaryRoute.s=1.9540685707643197;
for(const fwd of [12.625018470616205,12.625018470616206])captureAhead('junction one-ulp horizon',boundaryRoute,4.95,fwd);
for(const origin of [0,1e12]){const g=new N.DriveGraph(),[edge]=g.add([e('tiny','p','q',[origin,0],[origin+100,0],{oneway:true})]),r=new N.Route(g,edge,0,()=>0);for(const fwd of [1e-12,.0001220703125])captureAhead('tiny emitted world piece',r,0,fwd);}
if(aheadBoundaries[1].pieces!==9||aheadBoundaries[2].pieces!==1||aheadBoundaries[4].pieces!==0||aheadBoundaries[5].pieces!==1)throw Error('exact-zero/nonzero ahead boundary changed');
const files=['src/network.ts','src/satnav.ts','src/walkingDirections.ts','src/pathfinding.ts','src/assist.ts','src/roadLevels.ts','src/tiles.ts',...keys.map(k=>`public/data/centrum_now/tiles/${k}.json`)];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/routing.json',root),JSON.stringify({source:'actual Route/findWay/turnAt/walkingSearch/Heap, actual AST-extracted TileWorld.around for streamed centrum query candidates; explicit test access/RNG/clock callbacks; no actors',hashes,datasets,heapInput,heapOutput,aheadBoundaries}));
console.log(`Exported ${datasets.reduce((n,d)=>n+d.driving.length,0)} drive ways, ${datasets.reduce((n,d)=>n+d.walking.length,0)} walking searches and ${datasets.reduce((n,d)=>n+d.routes.length,0)} route traces`);

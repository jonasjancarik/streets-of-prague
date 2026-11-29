// Actual source network/roadLevels/assist/pathfinding functions and graph lifetimes.
import './offline-city.mjs';
import {City} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const N=await import('../src/network.ts'),R=await import('../src/roadLevels.ts'),A=await import('../src/assist.ts'),P=await import('../src/pathfinding.ts'),{startOn}=await import('../src/satnav.ts');
const root=new URL('../',import.meta.url),walking=readFileSync(new URL('src/walkingDirections.ts',root),'utf8'),ast=ts.createSourceFile('walkingDirections.ts',walking,ts.ScriptTarget.Latest,true);
const fn=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='nearest');if(!fn)throw Error('source nearest moved');
const nearest=new Function('project',ts.transpileModule(fn.getText(ast)+'\nreturn nearest;',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)(A.project);
const edge=(id,u,v,pts,patch={})=>({id,u,v,pts,hw:'residential',width:8,...patch});
const ab=edge('ab','a','b',[[0,0],[10,0],[15,5]],{name:'street',levels:[[0,0],[10,1]]}),ba=edge('ba','b','a',[[15,5],[10,0],[0,0]],{level:1}),bc=edge('bc','b','c',[[15,5],[15,20]],{oneway:true,lanes:3,width:9,hw:'primary',maxspeed:30}),bd=edge('bd','b','d',[[15,5],[25,5]],{hw:'service',width:4,kerb:[1.5,2]}),dc=edge('dc','d','c',[[25,5],[15,20]],{hw:'footway',width:2}),loop=edge('loop','s','s',[[50,0],[50,0]],{hw:'steps',width:2,levels:[]}),parallel=edge('parallel','b','a',[[15,5],[0,0]],{hw:'secondary',bridge:true});
const scenarios=[{name:'seams-order-twins-levels',events:[{add:'one',drive:[ab,ba,bc,bd,dc,loop],walk:[ab,ba,bc,bd,dc,loop]},{add:'two',drive:[{...ab,width:12},parallel,ab],walk:[ab,parallel]},{remove:'one'},{add:'three',drive:[bc,ba],walk:[bc,ba]},{remove:'two'},{remove:'three'},{add:'again',drive:[ab,ba,loop],walk:[ab,ba,loop]},{remove:'again'}]}];
const city=new City('centrum'),keys=['8_4','8_5','8_6'],tiles=keys.map(k=>city.tile(k));
scenarios.push({name:'actual-centrum-tile-stream',tiles:keys,events:[...tiles.map((t,i)=>({add:keys[i],drive:t.drive??[],walk:t.walk??[]})),{remove:keys[1]},{remove:keys[0]},{add:'reload',drive:tiles[1].drive??[],walk:tiles[1].walk??[]},{remove:keys[2]},{remove:'reload'}]});
function raw(e){return {id:e.id,u:e.u,v:e.v,hw:e.hw,pts:e.pts,width:e.width,name:e.name??null,lanes:e.lanes??null,oneway:!!e.oneway,maxspeed:e.maxspeed??null,bridge:!!e.bridge,tunnel:!!e.tunnel,level:e.level??null,levels:e.levels??null,surface:e.surface??null,park:e.park??null,kerb:e.kerb??null,deck:e.deck??null};}
const path=p=>({pts:p.pts,cum:p.cum,angs:p.angs,length:p.length});
const de=e=>({raw:raw(e),n:e.n,refs:e.refs,twin:e.twin?.n??null,lane_offset:e.laneOffset,lane_levels:e.laneLevels??null,speed:e.speed,path:path(e.path),hint:[-1,0,5,10,20,1e4].map(s=>({s,level:R.levelOnLane(e,s)??null,hint:R.roadHint(e,s)}))});
const we=e=>({raw:raw(e),n:e.n,refs:e.refs,side:e.side,path:path(e.path)});
for(const scenario of scenarios){
 const dg=new N.DriveGraph(),wg=new N.WalkGraph(),db=new Map(),wb=new Map(),retiredD=[],retiredW=[];
 for(const event of scenario.events){let goneD=[],goneW=[],fresh=[];
  if(event.add){const d=dg.add(event.drive),w=wg.add(event.walk);db.set(event.add,d);wb.set(event.add,w);fresh=wg.fresh;}
  else{goneD=dg.remove(db.get(event.remove));goneW=wg.remove(wb.get(event.remove));db.delete(event.remove);wb.delete(event.remove);retiredD.push(...goneD);retiredW.push(...goneW);}
  const choices=[];for(const e of [...dg.edges.slice(0,12),...retiredD.slice(-3)])for(const random of [0,.2,.5,.999999999])for(const main of [false,true])for(const lean of [false,true])choices.push({edge:e.n,random,main,lean,next:N.nextEdge(dg,e,()=>random,main,lean)?.n??null});
  const starts=[],walks=[];
  for(const [x,y] of [[0,0],[12,2],[15,12],[30,0],[0,-184]])for(const h of [0,Math.PI/2,Math.PI]){const hit=startOn(dg.edges,x,y,h);starts.push({point:[x,y],h,edge:hit?.e.n??null,s:hit?.s??null});}
  for(const point of [[0,0],[12,2],[15,12],[30,0],[0,-184]])for(const level of [null,-1,0,1])for(const blocked of [false,true]){const p={x:point[0],y:point[1],...(level===null?{}:{level})},hit=nearest(()=>[...wg.edges,...wg.edges.slice(0,3)],p,30,(_a,b)=>!blocked||b[0]<13);walks.push({point,level,blocked,edge:hit?.e.n??null,s:hit?.s??null,d:hit?.d??null});}
  event.expected={drive:dg.edges.map(de),walk:wg.edges.map(we),drive_count:dg.count,walk_count:wg.count,drive_out:[...dg.out].sort(([a],[b])=>a<b?-1:a>b?1:0).map(([node,es])=>[node,es.map(e=>e.n)]),walk_adj:[...wg.adj].sort(([a],[b])=>a<b?-1:a>b?1:0).map(([node,es])=>[node,es.map(o=>[o.e.n,o.fwd])]),gone_drive:goneD.map(e=>e.n),gone_walk:goneW.map(e=>e.n),fresh:fresh.map(e=>e.n),retired_drive:retiredD.map(de),retired_walk:retiredW.map(we),choices,starts,walks};
 }
}
const polylines=[[[0,0],[10,0],[15,5]],[[0,0],[0,0],[4,0]],[[2,3],[2,3]],[[100,-50],[102,-47],[99,-40]]].map(pts=>{const p=new N.Polyline(pts);return {pts,path:path(p),at:[-5,0,1,p.length/2,p.length,p.length+5].map(s=>({s,p:p.at(s)})),projects:[[0,0,0,p.length],[7,2,0,p.length],[2,2,1,3],[1,1,p.length+5,p.length+10]].map(([x,y,s0,s1])=>({x,y,s0,s1,result:A.project(p,x,y,s0,s1)})),slices:[[0,p.length],[p.length,0],[1,p.length/2],[-5,p.length+5]].map(([s0,s1])=>({s0,s1,result:P.slicePath(p,s0,s1)}))};});
const curves=[];for(const a of [{x:0,y:0,ang:0},{x:1,y:2,ang:.7}])for(const b of [{x:10,y:10,ang:Math.PI/2},{x:10,y:1,ang:0},{x:-1,y:-2,ang:3}])curves.push({a,b,result:path(N.junctionCurve(a,b))});
const files=['src/network.ts','src/roadLevels.ts','src/assist.ts','src/pathfinding.ts','src/satnav.ts','src/walkingDirections.ts',...keys.map(k=>'public/data/centrum_now/tiles/'+k+'.json')];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/network.json',root),JSON.stringify({source:'actual DriveGraph/WalkGraph add/remove/nextEdge, Polyline/lane/junction geometry, roadLevels, assist.project, satnav.startOn, pathfinding.slicePath and AST-extracted walking nearest; synthetic lifecycle cases plus actual centrum tile stream; no actors/movement/A* invented',hashes,scenarios,polylines,curves}));
console.log(`Exported ${scenarios.length} graph streams /${scenarios.reduce((n,s)=>n+s.events.length,0)} lifecycle transitions`);

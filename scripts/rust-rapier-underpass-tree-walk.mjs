// Western review only: ordinary local walking around a real standing obstacle.
// This is an external driver maneuver, never a WalkingWay/access certificate.
import assert from 'node:assert/strict';
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Observer allowance only: authored tree centres beside THIS genuine route.
// This does not certify a clear corridor; every encountered obstacle still
// needs the ordinary five-probe maneuver below.
export function authoredRouteTrees(index,way,load){
 assert(index.origin?.length===2&&index.origin.every(Number.isFinite)&&Number.isFinite(index.tile)&&index.tile>0);
 assert(way?.state==='ready'&&way.points?.length>=2&&way.points.length<=8192);
 const points=way.points;assert(points.every(p=>p.length===2&&p.every(Number.isFinite)));
 const lo=[0,1].map(k=>Math.min(...points.map(p=>p[k]))-2),hi=[0,1].map(k=>Math.max(...points.map(p=>p[k]))+2),trees=[];
 const nearby=index.tiles.filter(t=>{const box=t.slice(0,2).map((v,k)=>v*index.tile-index.origin[k]);return box.every((v,k)=>v<=hi[k]&&v+index.tile>=lo[k]);});
 assert(nearby.length<=64,'bounded actual bank-route tile inputs');
 for(const [i,j]of nearby){
  const d=load(i,j),box=[i*index.tile-index.origin[0],j*index.tile-index.origin[1]];
  assert(d.i===i&&d.j===j&&d.box?.length===4&&d.box.every((v,k)=>Math.abs(v-(box[k%2]+(k>=2?index.tile:0)))<1e-6),'foreign route tree tile');
  for(const p of d.trees??[]){
   assert(p.length>=2&&p.slice(0,2).every(Number.isFinite),'invalid authored tree');
   if(points.some((b,k)=>{if(!k)return false;const a=points[k-1],dx=b[0]-a[0],dy=b[1]-a[1],n=dx*dx+dy*dy,
    t=n?Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/n)):0;return Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy)<=2;})){
    if(!trees.some(t=>t.tile[0]===i&&t.tile[1]===j&&distance(t.point,p)===0))trees.push({tile:[i,j],point:p.slice(0,2)});
   }
  }
 }
 assert(trees.length<=64,'bounded unique authored bank-route trees');return trees;
}
export function claimAuthoredTree(trees,tree,claimed){
 const i=trees.findIndex(t=>t.tile.every((v,k)=>v===tree.tile[k])&&tree.root?.length===3&&distance(t.point,[tree.root[0],tree.root[2]])<.002);
 assert(i>=0,'standing obstacle is outside the actual authored route tree allowance');
 assert(!claimed.has(i),'same authored standing tree obstructed again after its completed maneuver');
 claimed.add(i);return i;
}
export function alternatives(from,previous,next,{reach=4,row=false}={}){
  assert(row?reach>9&&reach<=18:reach===4||reach===9,'fixed local tree/doorstep rejoin envelopes');
  const d=distance(from,next),length=distance(previous,next);
  assert(d>.5&&length>0,'actual current WalkingWay segment required');
  const along=next.map((v,a)=>(v-previous[a])/length),normal=[-along[1],along[0]],
    projected=Math.max(0,Math.min(length,(from[0]-previous[0])*along[0]+(from[1]-previous[1])*along[1])),
    at=Math.min(length,projected+reach),rejoin=previous.map((v,i)=>v+along[i]*at),advance=Math.min(reach-1,at-projected-.25);
  assert(advance>0&&distance(from,rejoin)<=reach+2,'bounded on-segment rejoin unavailable');
  const out=[];
  // Keep the original six candidates first. Near a real segment corner their
  // sideways vector can enter a trunk cell before clearing it. Two short
  // retreats along THIS actual segment offer a separate, fully probed exit.
  for(const retreat of [0,.6,.9])for(const offset of [.9,1.3,1.7])for(const side of [1,-1]){
    if(retreat>projected)continue;
    const back=from.map((v,i)=>v-along[i]*retreat),
      a=back.map((v,i)=>v+normal[i]*offset*side),
      b=a.map((v,i)=>v+along[i]*(advance+retreat)),points=retreat?[back,a,b,rejoin]:[a,b,rejoin];
    const joined=[from,...points],length=points.reduce((n,p,i)=>n+distance(joined[i],p),0);
    if(length<=(row?20:14))out.push({side:side===1?'left':'right',offset,retreat,points,length,rejoin:{previous,next,fraction:at/distance(previous,next),point:rejoin}});
  }
  return out;
}
// Several entrances on one facade can cover the old rejoin. Project the
// actual same-ticket row onto this segment, then try returning to the
// path past the last step. The entire walk still needs five clear probes
// every 20 cm. A wall's bounds alone never establish safe footing.
function doorstepPaths(from,previous,next,flight,active){
  const paths=alternatives(from,previous,next,{reach:9});
  const len=distance(previous,next),dx=(next[0]-previous[0])/len,dy=(next[1]-previous[1])/len;
  let end=0;
  for(const other of active){
    if(!other.descriptor_alive||other.source?.wall!==flight.source.wall||
      other.ticket?.generation!==flight.ticket.generation||
      !flight.source.tile.every((n,i)=>other.ticket.tile[i]===n&&other.source.tile[i]===n))continue;
    for(const [x,,z] of other.bounds){
      const along=(x-from[0])*dx+(-z-from[1])*dy,across=(x-from[0])*dy-(-z-from[1])*dx;
      if(Math.abs(across)<2&&along>0&&along<len&&along<17)end=Math.max(end,along);
    }
  }
  return end>8?[...alternatives(from,previous,next,{reach:Math.min(18,end+1.6),row:true}),...paths]:paths;
}
export function doorstepDetours(){return treeDetours({doorsteps:true});}
export function treeDetours({doorsteps=false,authoredTrees=null}={}){
 assert(authoredTrees===null||(!doorsteps&&Array.isArray(authoredTrees)&&authoredTrees.length<=64));
 const receipts=[],claimed=new Set(),identities=new Set();
 async function onObstruction({call,advance,status,check,mark,way,index}){
  let s=status();const w=s.game.walker,level=s.game.walker_support.level,
    from=[w.x,w.y],next=way.points[index],previous=index?way.points[index-1]:[way.from.x,way.from.y];
  if(level!==0||w.down>0||w.flight!==null||w.perch>.05||Math.abs(w.z)>.05)return false;
  const tree=doorsteps?null:s.standing_trees?.nearest?.find(t=>t.tile?.length===2&&Number.isInteger(t.ordinal)&&t.distance<=2);
  const flight=doorsteps?s.physics?.doorsteps?.active?.find(f=>f.descriptor_alive&&f.source?.tile?.length===2&&Number.isInteger(f.source.ordinal)&&f.ticket?.tile?.every((v,i)=>v===f.source.tile[i])&&f.bounds?.length===2&&
    Math.hypot(Math.max(f.bounds[0][0]-w.x,0,w.x-f.bounds[1][0]),Math.max(f.bounds[0][2]+w.y,0,-w.y-f.bounds[1][2]))<=1&&
    s.game.walker_support.gz>=f.bounds[0][1]-.6&&s.game.walker_support.gz<=f.bounds[1][1]+.6):null;
  if(!(tree||flight))return false;
  if(flight){
    // The real current five-point body stencil must actually meet a blocking
    // surface. A nearby descriptor alone cannot authorize an invented bypass.
    const h=Math.atan2(next[1]-w.y,next[0]-w.x),ahead=[w.x+Math.cos(h)*.1,w.y+Math.sin(h)*.1];let blocked=false;
    for(const [dx,dy]of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){
      check();const p=await call({op:'surface',x:ahead[0]+dx,y:ahead[1]+dy,level});
      if(!(p.ready&&p.level===level&&Number.isFinite(p.height)))return false;
      blocked ||= p.cell!==0;
    }
    if(!blocked)return false;
  }
  assert(receipts.length<(authoredTrees?.length??4),authoredTrees===null?'bounded Western local-tree detour count exhausted':'bounded authored bank-route tree allowance exhausted');
  const sourceTree=authoredTrees===null?null:claimAuthoredTree(authoredTrees,tree,claimed);
  const identity=tree&&`${tree.tile.join(',')}:${tree.ordinal}`;
  if(authoredTrees!==null&&identity){assert(!identities.has(identity),'same standing tree identity obstructed again after its completed maneuver');identities.add(identity);}
  const receipt={kind:'ordinary local walking; not a WalkingWay/access certificate',...(flight?{source_step:structuredClone(flight)}:{tree:structuredClone(tree)}),
    ...(sourceTree===null?{}:{authored_tree:authoredTrees[sourceTree],authored_tree_allowance:authoredTrees.length}),
    source_way:{revision:way.revision,index,previous,next},from,level,candidates:[],selected:null,
    surface_queries:0,steps:0,controls:[],finish:null};
  receipts.push(receipt);const until=Date.now()+30000;
  try{
  const paths=flight?doorstepPaths(from,previous,next,flight,s.physics.doorsteps.active):alternatives(from,previous,next);
  for(const candidate of paths){
    let a=from,refusal=null,lastHeight=null;
    for(const b of candidate.points){const n=Math.max(1,Math.ceil(distance(a,b)/.2));
      for(let i=0;i<=n&&!refusal;i++){
        const at=a.map((v,k)=>v+(b[k]-v)*i/n);let height=null;
        for(const [dx,dy]of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){
          check();assert(Date.now()<until&&receipt.surface_queries<2400,'bounded local foot-surface preflight exhausted');receipt.surface_queries++;
          const p=await call({op:'surface',x:at[0]+dx,y:at[1]+dy,level});
          if(!(p.ready&&p.level===level&&p.cell===0&&Number.isFinite(p.height))){refusal={point:[at[0]+dx,at[1]+dy],surface:p};break;}
          if(dx===0&&dy===0)height=p.height;
        }
        if(height!==null&&lastHeight!==null&&Math.abs(height-lastHeight)>.4)refusal??={point:at,height,previous_height:lastHeight,reason:'local conservative height discontinuity'};
        lastHeight=height;
      }
      if(refusal)break;a=b;
    }
    receipt.candidates.push({...candidate,refusal});
    if(!refusal){receipt.selected=candidate;break;}
  }
  assert(receipt.selected,'no real supported local foot corridor around the standing obstacle');
  // Use the actual immutable source level throughout. A changed actor phase or
  // a real runtime obstruction is a refusal, never a forced nudge/level switch.
  for(let i=0;i<receipt.selected.points.length;i++){
    const target=receipt.selected.points[i];let best=Infinity,stalled=0;
    while(distance([status().game.walker.x,status().game.walker.y],target)>.12){
      check();s=status();const w=s.game.walker,d=distance([w.x,w.y],target);
      assert(s.game.walker_support.level===level&&w.down<=0&&w.flight===null&&w.perch<.05&&Math.abs(w.z)<.05,'local maneuver lost actual grounded source level');
      assert(Date.now()<until&&receipt.steps<1200,'bounded ordinary local detour exhausted');
      await call({op:'orbit',yaw:wrap(Math.atan2(target[1]-w.y,target[0]-w.x)-w.h),pitch:0});
      const input={throttle:Math.min(.4,d*1.5/3.6)},before=[w.x,w.y];s=await advance(input,1);receipt.steps++;
      if(receipt.controls.length<32&&(receipt.steps%15===0||d<.3))receipt.controls.push({step:receipt.steps,index:i,target,input,before,after:[s.game.walker.x,s.game.walker.y]});
      receipt.last_control={step:receipt.steps,index:i,target,input,before,after:[s.game.walker.x,s.game.walker.y],heading:s.game.walker.h};
      if(d<best-.02){best=d;stalled=0;}else stalled++;assert(stalled<180,'actual local tree maneuver is obstructed');
    }
  }
  receipt.finish=[status().game.walker.x,status().game.walker.y];receipt.finish_clock=status().progress.clock;
  // The host invalidates the old route and obtains a NEW genuine Core route
  // from the actual reached point to its exact unchanged source goal.
  return true;
  }finally{mark(flight?'funicular-local-source-doorstep':'western-local-standing-obstacle',{...status(),courier_walk:{[flight?'local_step_detour':'local_tree_detour']:receipt}});}
 }
 return{receipts,onObstruction};
}
export async function selfTest(){
 const from=[-4506.346719449094,2271.1201765664823],previous=[-4514.97,2229.44],next=[-4505.09,2278.06],a=alternatives(from,previous,next);
 assert.equal(a.length,18);assert(a.every(a=>a.length<=14&&a.rejoin.fraction>0&&a.rejoin.fraction<=1&&distance(a.points.at(-1),a.rejoin.point)<1e-10));
 assert(a[0].points[0][0]<from[0]&&a[1].points[0][0]>from[0],'real footway side ordering');
 const reverse=alternatives(from,next,previous);assert.equal(reverse.length,18);assert(reverse.every(a=>a.rejoin.fraction>0&&a.rejoin.fraction<1));
 const cornerFrom=[-4496.9263234431,2322.6502743167275],cornerPrevious=[-4505.09,2278.06],cornerNext=[-4496.92,2323.39],corner=alternatives(cornerFrom,cornerPrevious,cornerNext);
 assert.equal(corner.length,18);assert(corner.every(c=>c.length<=14));
 assert(corner.slice(0,6).every(c=>c.retreat===0&&c.points.length===3));
 for(const c of corner.slice(6)){
  assert([.6,.9].includes(c.retreat)&&c.points.length===4);
  assert(Math.abs(distance(cornerFrom,c.points[0])-c.retreat)<1e-9);
  assert(c.points[0][1]<cornerFrom[1]&&c.points[1][1]<cornerFrom[1],'retreat clears northward corner before lateral move');
  assert.deepEqual(c.rejoin.point,cornerNext);assert.equal(c.rejoin.fraction,1);
 }
 assert.throws(()=>alternatives(from,previous,from));
 let advanced=0,marked=null;const driver=treeDetours(),state={game:{walker:{x:from[0],y:from[1],h:0,z:0,perch:0,down:0,flight:null},walker_support:{level:0}},standing_trees:{nearest:[{tile:[51,61],ordinal:855,distance:.85}]}};
 await assert.rejects(driver.onObstruction({status:()=>state,check:()=>{},way:{points:[previous,next],revision:85},index:1,
   call:async c=>{assert.equal(c.op,'surface');return{ready:true,level:0,cell:1,height:53.};},advance:()=>{advanced++;throw Error('refused preflight moved actor');},
   mark:(_label,s)=>{marked=s.courier_walk;}}),/no real supported local foot corridor/);
 assert.equal(advanced,0);assert.equal(driver.receipts[0].candidates.length,18);assert(marked.local_tree_detour.candidates.every(c=>c.refusal));
 const stepFrom=[-4212.677601398647,2393.4733081868226],stepPrevious=[-4211.23,2393.8],stepNext=[-4251.69,2391.61],
   flight={descriptor_alive:true,source:{tile:[52,61],wall:1024,ordinal:0},ticket:{generation:1,tile:[52,61]},bounds:[[-4215.316910233805,13.35195654644987,-2393.8695295787834],[-4213.038538732124,13.850394067541588,-2392.938849211524]]},
   stepState={game:{walker:{x:stepFrom[0],y:stepFrom[1],h:3.189318333830694,z:0,perch:0,down:0,flight:null},walker_support:{level:0,gz:13.414742350312736}},physics:{doorsteps:{active:[flight]}}};
 const paths=alternatives(stepFrom,stepPrevious,stepNext,{reach:9});assert(paths.length===18&&paths.every(c=>c.length<=14&&c.rejoin.fraction>0&&c.rejoin.fraction<=1));
 // 52_61, wall 871. A route refresh can start right beside the first
 // step. Retreat is unavailable and the old endpoint is on another step.
 const rowStart=[-4234.725888513442,2392.4746521362727],rowPrev=[-4234.7287798370735,2392.528069010302];
 const last={...flight,bounds:[[-4248.96,13.09,-2392.39],[-4246.46,13.63,-2391.45]]};
 const row=doorstepPaths(rowStart,rowPrev,stepNext,flight,[last]);
 assert(row.every(c=>c.length<=20&&c.retreat===0&&c.rejoin.fraction>0&&c.rejoin.fraction<=1));
 assert(row.some(c=>c.side==='right'&&c.rejoin.point[0]<-4250));
 last.ticket={...flight.ticket,generation:2};
 assert.deepEqual(doorstepPaths(rowStart,rowPrev,stepNext,flight,[last]),alternatives(rowStart,rowPrev,stepNext,{reach:9}));
 let probes=0;const stepContext={status:()=>stepState,check:()=>{},way:{points:[stepPrevious,stepNext],revision:25},index:1,mark:()=>{},
   call:async c=>{assert.equal(c.op,'surface');probes++;return{ready:true,level:0,cell:0,height:13.4};},advance:()=>assert.fail('unblocked/dead source step cannot move walker')};
 assert.equal(await doorstepDetours().onObstruction(stepContext),false);assert.equal(probes,5);
 flight.descriptor_alive=false;probes=0;assert.equal(await doorstepDetours().onObstruction(stepContext),false);assert.equal(probes,0);
 flight.descriptor_alive=true;stepContext.call=async c=>{assert.equal(c.op,'surface');return{ready:true,level:0,cell:255,height:13.4};};
 await assert.rejects(doorstepDetours().onObstruction(stepContext),/no real supported local foot corridor/);
}

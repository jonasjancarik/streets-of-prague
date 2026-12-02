// Western review only: ordinary local walking around a real standing obstacle.
// This is an external driver maneuver, never a WalkingWay/access certificate.
import assert from 'node:assert/strict';
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function alternatives(from,previous,next){
  const d=distance(from,next),length=distance(previous,next);
  assert(d>.5&&length>0,'actual current WalkingWay segment required');
  const along=next.map((v,a)=>(v-previous[a])/length),normal=[-along[1],along[0]],
    projected=Math.max(0,Math.min(length,(from[0]-previous[0])*along[0]+(from[1]-previous[1])*along[1])),
    at=Math.min(length,projected+4),rejoin=previous.map((v,i)=>v+along[i]*at),advance=Math.min(3,at-projected-.25);
  assert(advance>0&&distance(from,rejoin)<=6,'bounded on-segment rejoin unavailable');
  const out=[];
  for(const offset of [.9,1.3,1.7])for(const side of [1,-1]){
    const a=from.map((v,i)=>v+normal[i]*offset*side),b=a.map((v,i)=>v+along[i]*advance),points=[a,b,rejoin];
    const joined=[from,...points],length=points.reduce((n,p,i)=>n+distance(joined[i],p),0);
    if(length<=14)out.push({side:side===1?'left':'right',offset,points,length,rejoin:{previous,next,fraction:at/distance(previous,next),point:rejoin}});
  }
  return out;
}
export function treeDetours(){
 const receipts=[];
 async function onObstruction({call,advance,status,check,mark,way,index}){
  let s=status();const w=s.game.walker,level=s.game.walker_support.level,
    from=[w.x,w.y],next=way.points[index],previous=index?way.points[index-1]:[way.from.x,way.from.y];
  if(level!==0||w.down>0||w.flight!==null||w.perch>.05||Math.abs(w.z)>.05)return false;
  const tree=s.standing_trees?.nearest?.find(t=>t.tile?.length===2&&Number.isInteger(t.ordinal)&&t.distance<=2);
  if(!tree)return false;
  assert(receipts.length<4,'bounded Western local-tree detour count exhausted');
  const receipt={kind:'ordinary local walking; not a WalkingWay/access certificate',tree:structuredClone(tree),
    source_way:{revision:way.revision,index,previous,next},from,level,candidates:[],selected:null,
    surface_queries:0,steps:0,controls:[],finish:null};
  receipts.push(receipt);const until=Date.now()+30000;
  try{
  for(const candidate of alternatives(from,previous,next)){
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
  }finally{mark('western-local-standing-obstacle',{...status(),courier_walk:{local_tree_detour:receipt}});}
 }
 return{receipts,onObstruction};
}
export async function selfTest(){
 const from=[-4506.346719449094,2271.1201765664823],previous=[-4514.97,2229.44],next=[-4505.09,2278.06],a=alternatives(from,previous,next);
 assert.equal(a.length,6);assert(a.every(a=>a.length<=14&&a.rejoin.fraction>0&&a.rejoin.fraction<=1&&distance(a.points.at(-1),a.rejoin.point)<1e-10));
 assert(a[0].points[0][0]<from[0]&&a[1].points[0][0]>from[0],'real footway side ordering');
 const reverse=alternatives(from,next,previous);assert.equal(reverse.length,6);assert(reverse.every(a=>a.rejoin.fraction>0&&a.rejoin.fraction<1));
 assert.throws(()=>alternatives(from,previous,from));
 let advanced=0,marked=null;const driver=treeDetours(),state={game:{walker:{x:from[0],y:from[1],h:0,z:0,perch:0,down:0,flight:null},walker_support:{level:0}},standing_trees:{nearest:[{tile:[51,61],ordinal:855,distance:.85}]}};
 await assert.rejects(driver.onObstruction({status:()=>state,check:()=>{},way:{points:[previous,next],revision:85},index:1,
   call:async c=>{assert.equal(c.op,'surface');return{ready:true,level:0,cell:1,height:53.};},advance:()=>{advanced++;throw Error('refused preflight moved actor');},
   mark:(_label,s)=>{marked=s.courier_walk;}}),/no real supported local foot corridor/);
 assert.equal(advanced,0);assert.equal(driver.receipts[0].candidates.length,6);assert(marked.local_tree_detour.candidates.every(c=>c.refusal));
}

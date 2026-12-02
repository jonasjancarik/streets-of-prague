// Observer-only ordinary controls around an actual PersonContacts car push.
// Surface probes qualify ground only; runtime vehicle collision remains active.
import assert from 'node:assert/strict';
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function alternatives(from,previous,next){
  const length=distance(previous,next);assert(length>.1);
  const along=next.map((v,i)=>(v-previous[i])/length),normal=[-along[1],along[0]],
    projected=Math.max(0,Math.min(length,(from[0]-previous[0])*along[0]+(from[1]-previous[1])*along[1])),
    at=Math.min(length,projected+7),rejoin=previous.map((v,i)=>v+along[i]*at);
  if(at-projected<.5)return[];
  const out=[];
  for(const offset of [3,4])for(const side of [1,-1]){
    const back=from.map((v,i)=>v-along[i]*.9),a=back.map((v,i)=>v+normal[i]*offset*side),
      b=rejoin.map((v,i)=>v+normal[i]*offset*side),points=[back,a,b,rejoin];
    const joined=[from,...points],cost=points.reduce((n,p,i)=>n+distance(joined[i],p),0);
    if(cost<=22)out.push({offset,side,points,length:cost,rejoin});
  }
  return out;
}
export function trafficDetours({controlBatch=1}={}){
  assert(Number.isInteger(controlBatch)&&controlBatch>=1&&controlBatch<=6,'bounded ordinary bypass control sampling');
  const receipts=[];
  async function onObstruction({call,advance,status,check,mark,way,index}){
    const s=status(),w=s.game.walker,level=s.game.walker_support.level,
      push=s.crowd?.person_contacts?.mutation_records?.find(m=>m.PlayerPush?.car?.City)?.PlayerPush;
    if(!push||level!==0||w.down>0||w.flight!==null||w.perch>.05||Math.abs(w.z)>.05)return false;
    assert(receipts.length<4,'bounded bus local-car detour count exhausted');
    const from=[w.x,w.y],previous=index?way.points[index-1]:[way.from.x,way.from.y],next=way.points[index],
      receipt={kind:'ordinary local walking; not a WalkingWay/access certificate',push:structuredClone(push),from,level,
        source_way:{revision:way.revision,index,previous,next},control_batch_max:controlBatch,candidates:[],selected:null,surface_queries:0,steps:0};
    receipts.push(receipt);const until=Date.now()+30000;
    try{
      for(const candidate of alternatives(from,previous,next)){
        let a=from,lastHeight=null,refusal=null;
        for(const b of candidate.points){const n=Math.max(1,Math.ceil(distance(a,b)/.2));
          for(let i=0;i<=n&&!refusal;i++){
            const at=a.map((v,k)=>v+(b[k]-v)*i/n);let height=null;
            for(const [dx,dy]of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){
              check();assert(Date.now()<until&&receipt.surface_queries<2400,'bounded car-bypass surface preflight exhausted');receipt.surface_queries++;
              const p=await call({op:'surface',x:at[0]+dx,y:at[1]+dy,level});
              if(!(p.ready&&p.level===level&&p.cell===0&&Number.isFinite(p.height))){refusal={point:[at[0]+dx,at[1]+dy],surface:p};break;}
              if(dx===0&&dy===0)height=p.height;
            }
            if(height!==null&&lastHeight!==null&&Math.abs(height-lastHeight)>.4)refusal??={point:at,height,previous_height:lastHeight};
            lastHeight=height;
          }
          if(refusal)break;a=b;
        }
        receipt.candidates.push({...candidate,refusal});if(!refusal){receipt.selected=candidate;break;}
      }
      assert(receipt.selected,'no supported local foot corridor around actual traffic contact');
      for(const target of receipt.selected.points){let best=Infinity,stalled=0;
        while(distance([status().game.walker.x,status().game.walker.y],target)>.12){
          check();const s=status(),w=s.game.walker,d=distance([w.x,w.y],target);
          assert(s.game.walker_support.level===level&&w.down<=0&&w.flight===null&&w.perch<.05&&Math.abs(w.z)<.05,'car bypass lost grounded source level');
          assert(Date.now()<until&&receipt.steps<1200,'bounded ordinary car bypass exhausted');
          await call({op:'orbit',yaw:wrap(Math.atan2(target[1]-w.y,target[0]-w.x)-w.h),pitch:0});
          const count=d>.5?controlBatch:1;assert(receipt.steps+count<=1200,'bounded ordinary car bypass exhausted');
          const input={throttle:Math.min(.4,d*1.5/3.6)},after=await advance(input,count);receipt.steps+=count;
          receipt.last_control={target,input,count,before:[w.x,w.y],after:[after.game.walker.x,after.game.walker.y]};
          if(d<best-.02){best=d;stalled=0;}else stalled+=count;assert(stalled<180,'ordinary car bypass remains obstructed');
        }
      }
      receipt.finish=[status().game.walker.x,status().game.walker.y];return true;
    }finally{mark('bus-local-traffic-obstruction',{...status(),courier_walk:{local_traffic_detour:receipt}});}
  }
  return{receipts,onObstruction};
}
export async function selfTest(){
  const from=[-4200.97529789949,2211.9033218112613],previous=[-4201.08,2212.49],next=[-4200.69,2208.05],paths=alternatives(from,previous,next);
  assert.equal(paths.length,4);assert(paths.every(p=>p.length<=22&&distance(p.rejoin,next)<1e-8));
  assert(paths[0].points[0][1]>from[1]&&paths[0].points[1][0]>from[0]&&paths[1].points[1][0]<from[0]);
  const state={game:{walker:{x:from[0],y:from[1],z:0,h:0,down:0,flight:null,perch:0},walker_support:{level:0}},crowd:{person_contacts:{mutation_records:[]}}},driver=trafficDetours();let moved=0,probed=0;
  const context={status:()=>state,check:()=>{},way:{points:[previous,next],revision:25},index:1,mark:()=>{},advance:()=>{moved++;assert.fail('refused surface moved walker');},call:async c=>{assert.equal(c.op,'surface');probed++;return{ready:true,level:0,cell:1,height:12};}};
  assert.equal(await driver.onObstruction(context),false);assert.equal(probed,0);
  state.crowd.person_contacts.mutation_records=[{PlayerPush:{car:{City:{slot:53,generation:1}},from,to:from}}];
  await assert.rejects(driver.onObstruction(context),/no supported local foot corridor/);assert.equal(moved,0);assert.equal(probed,4);
}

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
// A street entrance projected from the driver's door can lie inside the
// very car we just left. Walk beside it to the end facing the next leg.
// Returning to the original projection would walk straight back into it.
// The caller requests a fresh WalkingWay from the genuine resulting pose.
export function besideForeground(from,car,way,index){
  if(index!==0||way.points.length<2||Math.hypot(car.vx,car.vy)>.1)return [];
  const {length,width}=car.interaction_geometry??{};
  if(![car.x,car.y,car.h,length,width].every(Number.isFinite)||length<=0||width<=0)return [];
  const along=[Math.cos(car.h),Math.sin(car.h)],side=[-along[1],along[0]];
  const project=(point,axis)=>(point[0]-car.x)*axis[0]+(point[1]-car.y)*axis[1];
  const [first,next]=way.points;
  if(Math.abs(project(first,along))>length/2+.4||Math.abs(project(first,side))>width/2+.4)return [];
  const lateral=project(from,side);
  if(Math.abs(lateral)<width/2||Math.abs(lateral)>width/2+1)return [];
  const sign=Math.sign(project(next,along)-project(first,along));
  if(!sign)return [];
  const ahead=sign*(length/2+1.25)-project(from,along);
  if(sign*ahead<.5||Math.abs(ahead)>8)return [];
  // A wall can leave only the strip the walker already occupies. Try a
  // tangent at that clearance as well, never cutting closer to the car.
  // Both paths must pass the same centre and four footprint probes.
  return [.2,0].map(clearance=>{
    const offset=clearance*Math.sign(lateral);
    const a=from.map((v,i)=>v+side[i]*offset);
    const end=a.map((v,i)=>v+along[i]*ahead);
    return {points:clearance?[a,end]:[end],length:clearance+Math.abs(ahead),offset,along:sign,fresh_route:true};
  });
}
// A route point inside a stationary car is not a valid place to rejoin.
// Walk around an end of this exact vehicle, then request a new WalkingWay
// from the resulting position. All normal surface and step checks still run.
export function aroundTraffic(s,push,next){
  const id=push.car?.City;
  if(!id)return [];
  const matches=p=>p.id?.slot===id.slot&&p.id.generation===id.generation;
  const car=s.traffic?.poses?.find(matches),shape=s.traffic?.state?.profiles?.find(matches)?.entry_geometry;
  if(!car||!shape||car.level!==s.game.walker_support.level||Math.hypot(car.vx,car.vy)>.1)return [];
  const {x,y,h}=car,{length,width}=shape,w=s.game.walker;
  if(![x,y,h,length,width,car.vx,car.vy].every(Number.isFinite)||length<=0||width<=0)return [];
  const c=Math.cos(h),b=Math.sin(h);
  const local=([i,j])=>[(i-x)*c+(j-y)*b,(j-y)*c-(i-x)*b];
  const world=([i,j])=>[x+i*c-j*b,y+i*b+j*c];
  const [u,v]=local([w.x,w.y]),[a,z]=local(next);
  if(Math.abs(a)>length/2+.4||Math.abs(z)>width/2+.4)return [];
  const lateral=Math.abs(v)-width/2,front=Math.abs(u)-length/2;
  const side=lateral>=front,clearance=Math.max(lateral,front);
  if(clearance<0||clearance>1)return [];
  const along=side?u:v,normal=side?v:u,half=(side?length:width)/2;
  const across=Math.sign(normal)*((side?width:length)/2+1);
  const result=[];
  for(const sign of [-1,1]){
    const end=sign*(half+1);
    const points=[[along,across],[end,across],[end,-across]].map(([i,j])=>world(side?[i,j]:[j,i]));
    const cost=Math.abs(normal-across)+Math.abs(end-along)+2*Math.abs(across);
    if(cost<=22)result.push({points,length:cost,actor:id,side,sign,fresh_route:true});
  }
  return result.sort((l,r)=>l.length-r.length);
}
export function trafficDetours({controlBatch=1,foreground=false}={}){
  assert(Number.isInteger(controlBatch)&&controlBatch>=1&&controlBatch<=6,'bounded ordinary bypass control sampling');
  const receipts=[];
  async function onObstruction({call,advance,status,check,mark,way,index,defer=()=>{}}){
    const s=status(),w=s.game.walker,level=s.game.walker_support.level,
      push=s.crowd?.person_contacts?.mutation_records?.find(m=>m.PlayerPush?.car?.City||(foreground&&m.PlayerPush?.car==='Foreground'))?.PlayerPush;
    if(!push||level!==0||w.down>0||w.flight!==null||w.perch>.05||Math.abs(w.z)>.05){defer();return false;}
    assert(receipts.length<4,'bounded bus local-car detour count exhausted');
    const from=[w.x,w.y],previous=index?way.points[index-1]:[way.from.x,way.from.y],next=way.points[index],
      receipt={kind:'ordinary local walking; not a WalkingWay/access certificate',push:structuredClone(push),from,level,
        source_way:{revision:way.revision,index,previous,next},control_batch_max:controlBatch,candidates:[],selected:null,surface_queries:0,steps:0};
    receipts.push(receipt);const until=Date.now()+30000;
    try{
      let paths=push.car==='Foreground'?besideForeground(from,s.game.car,way,index):aroundTraffic(s,push,next);
      if(!paths.length&&push.car!=='Foreground')paths=alternatives(from,previous,next);
      if(!paths.length)return false;
      for(const candidate of paths){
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
  function contactBlocked(s,way,index){
    const w=s.game.walker;
    return foreground&&index===0&&s.game.walker_support.level===0&&w.down<=0&&w.flight===null&&
      w.perch<=.05&&Math.abs(w.z)<=.05&&
      s.crowd?.person_contacts?.mutation_records?.some(m=>m.PlayerPush?.car==='Foreground')&&
      besideForeground([w.x,w.y],s.game.car,way,index).length>0;
  }
  return{receipts,onObstruction,contactBlocked};
}
export async function selfTest(){
  // Summer guide, R541. The third point of the old detour was 9 cm
  // beyond the bumper. The rejoin itself was inside actor 38.
  const id={slot:38,generation:1},car={id,level:0,x:-2630.47443,y:2348.79121,h:.75394,vx:0,vy:0};
  const witness={game:{walker:{x:-2632.00103,y:2349.00095},walker_support:{level:0}},
    traffic:{poses:[car],state:{profiles:[{id,entry_geometry:{length:3.9,width:1.75}}]}}};
  const pathsFor=()=>aroundTraffic(witness,{car:{City:id}},[-2631.09,2348.04]);
  assert.equal(pathsFor().length,2);
  for(const path of pathsFor()){
    assert(path.fresh_route&&path.length<=22);
    const [x,y]=path.points[1];
    assert(Math.abs((x-car.x)*Math.cos(car.h)+(y-car.y)*Math.sin(car.h))>2.9);
  }
  car.vx=.2;assert.deepEqual(pathsFor(),[]);car.vx=0;
  car.id={...id,generation:2};assert.deepEqual(pathsFor(),[]);

  const parked={x:-4244.64488,y:2781.05913,h:-1.57153,vx:0,vy:0,interaction_geometry:{length:3.9,width:1.75}};
  const route={points:[[-4243.63348,2781.05621],[-4244.06,2811.08]]},door=[-4245.88988,2781.05769];
  const blocked={game:{walker:{x:door[0],y:door[1],z:0,perch:0,flight:null,down:0},walker_support:{level:0},car:parked},
    crowd:{person_contacts:{mutation_records:[{PlayerPush:{car:'Foreground'}}]}}};
  const travel=trafficDetours({foreground:true});
  assert.equal(trafficDetours().contactBlocked(blocked,route,0),false);
  assert(travel.contactBlocked(blocked,route,0));
  assert.equal(travel.contactBlocked(blocked,route,1),false);
  blocked.crowd.person_contacts.mutation_records.length=0;
  assert.equal(travel.contactBlocked(blocked,route,0),false);
  const [back,tangent]=besideForeground(door,parked,route,0);
  assert.equal(tangent.points.length,1);
  assert(Math.abs(tangent.offset)===0&&tangent.length<back.length);
  const wall=-4246.374982291055;
  assert(back.points[0][0]-.3<wall&&tangent.points[0][0]-.3>wall);
  const corridor=tangent.points[0];
  const normal=[-Math.sin(parked.h),Math.cos(parked.h)];
  assert(Math.abs((corridor[0]-door[0])*normal[0]+(corridor[1]-door[1])*normal[1])<1e-8);
  assert(back.fresh_route&&back.length<4&&back.points.every(([x])=>x<door[0]));
  assert(back.points.at(-1)[1]>parked.y+3);
  const reverse={points:[route.points[0],[parked.x,parked.y-20]]};
  assert(besideForeground(door,parked,reverse,0)[0].points.at(-1)[1]<parked.y-3);
  assert.deepEqual(besideForeground(door,{...parked,vx:1},route,0),[]);
  assert.deepEqual(besideForeground(door,parked,route,1),[]);
  assert.deepEqual(besideForeground(door,parked,{points:route.points.slice().reverse()},0),[]);
  const from=[-4200.97529789949,2211.9033218112613],previous=[-4201.08,2212.49],next=[-4200.69,2208.05],paths=alternatives(from,previous,next);
  assert.equal(paths.length,4);assert(paths.every(p=>p.length<=22&&distance(p.rejoin,next)<1e-8));
  assert(paths[0].points[0][1]>from[1]&&paths[0].points[1][0]>from[0]&&paths[1].points[1][0]<from[0]);
  const state={game:{walker:{x:from[0],y:from[1],z:0,h:0,down:0,flight:null,perch:0},walker_support:{level:0}},crowd:{person_contacts:{mutation_records:[]}}},driver=trafficDetours();let moved=0,probed=0;
  const context={status:()=>state,check:()=>{},way:{points:[previous,next],revision:25},index:1,mark:()=>{},advance:()=>{moved++;assert.fail('refused surface moved walker');},call:async c=>{assert.equal(c.op,'surface');probed++;return{ready:true,level:0,cell:1,height:12};}};
  assert.equal(await driver.onObstruction(context),false);assert.equal(probed,0);
  state.crowd.person_contacts.mutation_records=[{PlayerPush:{car:{City:{slot:53,generation:1}},from,to:from}}];
  let deferred=0;
  state.game.walker.down=.01;
  assert.equal(await driver.onObstruction({...context,defer:()=>deferred++}),false);
  assert.equal(deferred,1);assert.equal(probed,0);assert.equal(driver.receipts.length,0);
  state.game.walker.down=0;
  await assert.rejects(driver.onObstruction(context),/no supported local foot corridor/);assert.equal(moved,0);assert.equal(probed,4);
}

// Real standAtStart stock -> genuine WalkingWay -> ordinary E. No actor writer.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const id=p=>`${p?.slot}:${p?.generation}`;
export function startup(s,{context,populated=false}={}){
  const a=s.startup_stock;
  assert(a?.committed&&a.profile==='source_stand_at_start'&&a.hold===null,'actual Source startup transaction incomplete');
  if(context)assert.equal(a.context,context);
  assert.equal(s.game.driving,false);assert.equal(s.player_vehicle.controlled,false);
  assert(a.foot?.length===2&&a.selected?.pose?.length===3&&a.starter?.pose?.length===3);
  assert.equal(a.starter.omitted,null,'Source legitimately omitted starter; this scenario cannot qualify mount');
  assert(a.starter.id&&a.starter.constructor_draws[1]===a.starter.constructor_draws[0]+1,'actual one Source paint draw/City lease absent');
  const bike=s.motion?.cycle_poses?.find(p=>id(p.id)===id(a.starter.id));
  assert(bike&&bike.kind==='bike'&&bike.loose,'same real starter absent from loose presentation');
  assert(Math.hypot(bike.x-a.starter.pose[0],bike.y-a.starter.pose[1])<.03,'starter pose changed before ordinary control');
  if(!populated){assert.equal(s.traffic?.poses?.length??0,0);assert.equal(s.traffic?.cycle_poses?.length??0,0);assert.equal(s.crowd?.ambient??s.crowd?.state?.ambient??0,0);}
  return {stock:a,bike};
}
export async function mountStarter({call,step,mark,recordWalkRoute},{populated=false}={}){
  let s=await call({op:'status'});const {stock,bike}=startup(s,{populated});
  const full=id(bike.id),goal=[bike.x,bike.y];
  const result=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'source-starter-bike',endpointGap:2,
    guard:s=>{assert.equal(s.presentation_error,null);assert(s.ground_ready&&!s.blocked);assert(s.motion?.cycle_poses?.some(p=>id(p.id)===full),'actual starter disappeared');},
    arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<=1.35});
  s=await call({op:'interact'});
  assert(s.game.driving&&s.player_vehicle.controlled&&s.player_vehicle.kind==='bike','ordinary E selected another actual target/refused starter');
  assert.equal(id(s.player_vehicle.id),full,'mount replaced genuine startup lease');
  assert(!s.game.boarding.play,'Bike invented a door boarding phase');
  mark('source-starter-ordinary-mounted',s);
  return {id:stock.starter.id,paint:stock.starter.paint,walk:result};
}
export function selfTest(){
  const a={committed:true,profile:'source_stand_at_start',hold:null,context:'fresh_foot',foot:[0,0],selected:{pose:[-2.3,0,0]},starter:{pose:[3,0,0],omitted:null,id:{slot:0,generation:1},constructor_draws:[0,1]}};
  const s={startup_stock:a,game:{driving:false},player_vehicle:{controlled:false},motion:{cycle_poses:[{id:a.starter.id,kind:'bike',loose:true,x:3,y:0}]}};
  startup(s,{context:'fresh_foot'});assert.throws(()=>startup({...s,startup_stock:{...a,starter:{...a.starter,constructor_draws:[0,0]}}}));
  assert.throws(()=>startup({...s,motion:{cycle_poses:[{...s.motion.cycle_poses[0],id:{slot:0,generation:2}}]}}));
}

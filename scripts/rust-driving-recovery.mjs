import {pursuit} from './rust-driving-controls.mjs';

// Observer controls only. All support, bodies, clocks and movement stay with
// the existing game. A retreat must use a recently traversed actual pose.
export function rememberDrivePose(trail,s){
 const c=s.game.car,p=[c.x,c.y];
 if(!trail.length||Math.hypot(p[0]-trail.at(-1)[0],p[1]-trail.at(-1)[1])>=.25){trail.push(p);if(trail.length>64)trail.shift();}
}
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export class DrivingRecoveryRefusal extends Error{
 constructor(classification,message){super(classification+': '+message);this.classification=classification;}
}
const refuse=(kind,message)=>{throw new DrivingRecoveryRefusal(kind,message);};
function bodies(s){
 const rows=new Map(),add=(id,x,y,kind)=>{if(Number.isFinite(x)&&Number.isFinite(y))rows.set(JSON.stringify(id),{id,x,y,kind});};
 for(const a of s.streaming.traffic?.actors??[])add(a.id,a.x,a.y,a.class??a.type);
 // Includes the genuine Source loose cars absent from ordinary Traffic.agents.
 for(const a of [...(s.streaming.physics?.r2?.nearby_four_wheel??[]),...(s.streaming.physics?.r2?.ridden_bikes??[])])add(a.id,a.readback.model[3][0],-a.readback.model[3][2],a.class??'bike');
 for(const a of s.streaming.physics?.r2?.proxies??[])if(a.key.Person)add(['person',a.key.Person],a.matrix[3][0],-a.matrix[3][2],'person');
 for(const a of s.streaming.traffic?.crowd?.poses??[])add(['person',a.id],a.x,a.y,'person');
 return [...rows.values()];
}
export function retreatTarget(s,trail,playable){
 const c=s.game.car,cos=Math.cos(c.h),sin=Math.sin(c.h);
 if(!s.game.driving||s.game.paused||s.game.boarding?.play||!Number.isFinite(c.h)||speed(s)>.5)
  refuse('observer-setup','recovery requires a seated, nearly stopped ordinary driver');
 const wheels=s.streaming.physics?.r2?.readback?.motion?.wheel_contact;
 if(!wheels?.length||!wheels.every(Boolean))refuse('observer-setup','retreat requires current real wheel support');
 // Prefer the least retreat that meets the same3m lower bound. Picking the
 // farthest5m pose needlessly spends the short maneuver on extra reversing.
 const candidates=trail.filter(p=>{
  const dx=p[0]-c.x,dy=p[1]-c.y,d=Math.hypot(dx,dy);
  return d>=3&&d<=5&&-(dx*cos+dy*sin)/d>.8&&playable(p);
 }).sort((a,b)=>Math.hypot(a[0]-c.x,a[1]-c.y)-Math.hypot(b[0]-c.x,b[1]-c.y));
 for(const target of candidates)if(clearRetreat(s,target))return target;
 refuse('observer-setup','no recent traversed rear pose has current vehicle/person clearance and a playable page');
}
export function retreatObstruction(s,target){
 const c=s.game.car,dx=target[0]-c.x,dy=target[1]-c.y,d=Math.hypot(dx,dy),ux=dx/d,uy=dy/d;
 // Same conservative observer clearance, not a replacement collision model.
 if(!(d>0))return {kind:'invalid-target'};
 for(const o of bodies(s)){
  const x=o.x-c.x,y=o.y-c.y,along=x*ux+y*uy;
  if(along<0)continue;
  const pad=o.kind==='person'?2.5:/bus|truck|fire|tram/.test(o.kind??'')?12:4;
  const gap=Math.hypot(x-ux*Math.min(d,along),y-uy*Math.min(d,along));
  if(gap<=pad)return {...o,gap,pad};
 }
 return null;
}
const clearRetreat=(s,target)=>retreatObstruction(s,target)===null;
export async function recoverDriving({state,trail,playable,waiting,step,audit,geometry,withinBudget=()=>true}){
 const target=retreatTarget(state,trail,playable),start=[state.game.car.x,state.game.car.y],first=state.fixed_steps;
 const receipt={start,target,first,phases:[],ordinary_controls:true,actors_preserved:true};
 try{
 const advance=async input=>{if(!state.game.driving||state.game.paused||state.game.boarding?.play)refuse('observer-setup','driver transitioned during recovery');if(state.fixed_steps-first>=480)refuse('observer-recovery-blocked','retreat fixed-step budget exhausted');if(!withinBudget(state))refuse('observer-recovery-blocked','existing outer route deadline exhausted');state=await step(input);audit(state);if(state.fixed_steps-first>480)refuse('observer-recovery-blocked','retreat fixed-step budget exhausted');return state;};
 const brake=async phase=>{receipt.phases.push(phase);for(let n=0;n<9;n++){await advance({throttle:0,brake:true});if(waiting(state))return false;if(speed(state)<.12)return true;}refuse('observer-recovery-blocked','ordinary brake did not settle the vehicle');};
 if(!await brake('brake'))return {state,receipt:{...receipt,outcome:'source-wait'}};
 receipt.phases.push('reverse');let reached=false;
 for(let n=0;n<30;n++){
  receipt.reverse_calls=n;
  if(waiting(state))return {state,receipt:{...receipt,outcome:'source-wait'}};
  const c=state.game.car;
  if(Math.hypot(c.x-target[0],c.y-target[1])<.7){reached=true;break;}
  // Recheck actual moving traffic before each short ordinary reverse input.
  if(!playable(target)||!clearRetreat(state,target)){
   const event={step:state.fixed_steps,blocker:retreatObstruction(state,target),wait_calls:0};
   (receipt.yields??=[]).push(event);
   if(!await brake('clearance-stop'))return {state,receipt:{...receipt,outcome:'source-wait'}};
   // A real walker may enter a previously clear rear corridor. Yield under
   // ordinary brake, keeping the SAME target and all existing step/deadline
   // bounds. Never reverse through it or retry a changed vehicle obstruction.
   let blocker=retreatObstruction(state,target);
   while(playable(target)&&blocker?.kind==='person'&&event.wait_calls<9){
    await advance({throttle:0,brake:true});event.wait_calls++;
    if(waiting(state))return {state,receipt:{...receipt,outcome:'source-wait'}};
    blocker=retreatObstruction(state,target);
   }
   event.last=state.fixed_steps;event.remaining=blocker;
   if(!playable(target)||blocker)refuse('observer-recovery-blocked','rear clearance or playable page remained unavailable after ordinary brake/yield');
   receipt.phases.push('reverse');
  }
  const ctl=pursuit(state,0,start,[target],{...geometry,reverse:true,cruise:1.2,turnSpeed:1,arrival:.5,lookahead:3});
  if(ctl.reached){reached=true;break;}
  receipt.last_input=ctl.input;await advance(ctl.input);receipt.reverse_calls=n+1;
  // The last permitted call is a real accepted step too. Test its result before
  // classifying a failure; there is no31st call or larger arrival tolerance.
  if(Math.hypot(state.game.car.x-target[0],state.game.car.y-target[1])<.7){reached=true;break;}
 }
 if(!reached){await brake('blocked-stop');refuse('observer-recovery-blocked','ordinary reverse did not reach its recent clear pose');}
 if(!await brake('settle'))return {state,receipt:{...receipt,outcome:'source-wait'}};
 const moved=Math.hypot(state.game.car.x-start[0],state.game.car.y-start[1]);
 if(moved<2)refuse('observer-recovery-blocked','reverse produced insufficient actual clearance');
 return {state,receipt:{...receipt,outcome:'retreated',moved,last:state.fixed_steps}};
 }catch(error){
  // Failure-only bounded evidence from THIS actual attempt; do not reconstruct
  // its chosen target/controls later from a different final pose or road line.
  error.recovery={...receipt,last:state.fixed_steps,point:[state.game.car.x,state.game.car.y],
   moved:Math.hypot(state.game.car.x-start[0],state.game.car.y-start[1]),remaining:Math.hypot(state.game.car.x-target[0],state.game.car.y-target[1])};
  throw error;
 }
}

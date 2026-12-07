import assert from 'node:assert/strict';
import {stepControlFrames} from './fixed-steps.mjs';
function fixture(){
 const s={world:24n,nominal:0n,pending:null,serial:0,scale:1,fraction:.37,paused:false,holds:0,begins:0,edges:0,log:[],now:0,receipt:{serial:0,completed:0,complete:false,mode:'preparing',real_dt:0,world_before:24,world_due:0,world_accepted:0,world_remaining:0,remainder:0}};
 const game={completed_steps:()=>s.world,completed_control_frames:()=>s.nominal,control_frame_pending:()=>!!s.pending,frame_receipt:()=>JSON.stringify(s.receipt)};
 const advance=(dt,throttle,steer,brake,run,strafe)=>{
  if(!s.pending){
   if(s.holds-->0){s.receipt={...s.receipt,complete:false,completed:Number(s.nominal),world_before:Number(s.world),world_accepted:0,world_due:0,world_remaining:0};return;}
   s.begins++;s.edges++;const total=s.fraction+(s.paused?0:dt*60*s.scale),due=Math.floor(total+1e-12);s.fraction=total-due;
   s.pending={serial:++s.serial,input:{throttle,steer,brake,run,strafe},before:Number(s.world),due,left:due,real_dt:s.paused?0:dt};
  }
  const p=s.pending;
  if(s.preludeLeft>0){s.preludeLeft--;s.receipt={serial:p.serial,completed:Number(s.nominal),complete:false,mode:'preparing',real_dt:p.real_dt,scale:1,world_before:p.before,world_due:0,world_accepted:0,world_remaining:0,remainder:s.fraction/60};return;}
  const n=s.holdTail&&p.left>1?1:p.left;
  for(let i=0;i<n;i++){s.log.push({serial:p.serial,input:p.input,tick:Number(++s.world)});p.left--;}
  s.receipt={serial:p.serial,completed:Number(s.nominal),complete:false,mode:s.paused?'paused':'world',real_dt:p.real_dt,scale:s.scale,world_before:p.before,world_due:p.due,world_accepted:p.due-p.left,world_remaining:p.left,remainder:s.fraction/60};
  if(!p.left){s.pending=null;s.receipt.complete=true;s.receipt.completed=Number(++s.nominal);}
 };
 const ports={ready:async()=>{s.readyCalls=(s.readyCalls||0)+1;},advance,advanceBatch:(count,...controls)=>{s.batchCalls=(s.batchCalls||0)+1;for(let i=0;i<count;i++){const before=s.nominal;ports.advance(1/60,...controls);if(s.pending||s.nominal===before)break;}},pollPad:()=>{},stopped:()=>false,message:()=>'',now:()=>s.now,sleep:async()=>{s.now++;}};
 return {s,game,ports};
}
for(const scale of [1,1.275,12]){
 const {s,game,ports}=fixture();s.scale=scale;s.holds=2;s.holdTail=true;let total=0;
 for(const count of [1,5,6,8]){const r=await stepControlFrames(game,count,{throttle:.65,brake:true},ports);total+=count;assert.equal(r.completed_frames,count);assert.equal(r.warm_frames,0);assert(r.commanded_world_steps>=count);}
 assert.equal(s.begins,20);assert.equal(s.edges,20);assert.equal(Number(s.nominal),total);
 assert.equal(Number(s.world)-24,Math.floor(.37+20*scale+1e-10));
 assert(s.log.every((r,i)=>r.tick===25+i&&r.input.throttle===.65&&r.input.brake));
}
{
 const {s,game,ports}=fixture();s.scale=12;s.holdTail=true;
 ports.advance(1/60,-.4,0,false,false,false);assert(s.pending);
 const r=await stepControlFrames(game,5,{throttle:.8},ports);
 assert.equal(r.warm_frames,1);assert.equal(r.warm_world_steps,11);assert.equal(r.commanded_world_steps,60);assert.equal(r.accepted_world_steps,71);
 assert(s.log.slice(0,12).every(r=>r.input.throttle===-.4));assert(s.log.slice(12).every(r=>r.input.throttle===.8));
}
{
 const {s,game,ports}=fixture();s.paused=true;const r=await stepControlFrames(game,6,{},ports);assert.equal(r.accepted_world_steps,0);assert.equal(r.completed_frames,6);
}
{
 const {s,game,ports}=fixture();ports.advance=()=>{s.world++;s.receipt.complete=true;};
 await assert.rejects(stepControlFrames(game,1,{},ports),/counter\/receipt mismatch/);
}
{
 const {s,game,ports}=fixture();s.scale=12;s.preludeLeft=3;
 const r=await stepControlFrames(game,6,{brake:true},ports);
 assert.equal(r.completed_frames,6);assert.equal(r.commanded_world_steps,72);assert.equal(s.begins,6);assert.equal(s.edges,6);
}
{
 const {s,game,ports}=fixture();s.scale=12;s.holdTail=true;const original=ports.advance;
 ports.advance=(...args)=>{if(s.pending){s.pending=null;s.receipt.serial++;}original(...args);};
 await assert.rejects(stepControlFrames(game,1,{},ports),/cancelled or replaced/);
}
{
 const {s,game,ports}=fixture();s.scale=12;const r=await stepControlFrames(game,600,{brake:true},ports);
 assert.equal(r.completed_frames,600);assert.equal(r.commanded_world_steps,7200);assert.equal(s.batchCalls,75);assert.equal(s.readyCalls,76);assert.equal(s.begins,600);
}
console.log('PASS nominal1/5/6/8, Source1/1.275/12x, warm RAF input/fraction, partial holds, paused frames, prelude readiness, cancellation and strict receipt/event ordering; CPU adapter model only.');

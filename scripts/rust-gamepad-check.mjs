// Input-only standard-pad observer through the actual native action/simulation path.
import assert from 'node:assert/strict';
import {observeOverheadZoom} from './rust-overhead-zoom-check.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const axis=v=>v===0?0:Math.sign(v)*(.18+.82*Math.min(1,Math.abs(v)));
export function padStepper({call,validate}) {
  const stats={completed:0,requests:0,command_wall_ms:0,simulated_seconds:0};
  async function step(raw={},count=1) {
    let remaining=count,s;const until=Date.now()+60000;
    while(remaining) {
      assert(Date.now()<until,'bounded standard-pad stepping deadline');
      const request=Math.min(120,remaining),at=performance.now();
      s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:0,triggers:[0,0],...raw,count:request});
      stats.command_wall_ms+=performance.now()-at;stats.requests++;
      const n=s.batch?.completed;assert(Number.isInteger(n)&&n>=0&&n<=request,'missing genuine pad batch receipt');
      stats.completed+=n;remaining-=n;stats.simulated_seconds+=s.batch.simulation_seconds;
      if(['ground','preparing'].includes(s.batch.reason)){await sleep(2);continue;}
      assert(n>0&&['complete','yield'].includes(s.batch.reason),'controller lifecycle changed during ordinary input');
      validate(s);
    }
    return s;
  }
  return{step,stats};
}
export async function observePadFoot({call,pad,capture,record}) {
  let s=await call({op:'status'});assert(!s.game.driving&&!s.game.paused);
  const initial={point:[s.game.walker.x,s.game.walker.y],heading:s.game.walker.h,money:s.progress.money};
  await call({op:'view',view:'eye'});s=await pad({},30);
  const heading=s.game.walker.h+s.game.orbit_yaw;
  s=await pad({axes:[0,0,1,0]},12);
  assert(Math.abs(wrap(s.game.walker.h+s.game.orbit_yaw-heading))>.1,'right stick did not look');
  s=await pad({axes:[0,-.55,0,0]},24);
  assert(Math.hypot(s.game.walker.x-initial.point[0],s.game.walker.y-initial.point[1])>.1,'left stick did not walk');
  s=await pad({},30);record('gamepad-real-walk-and-look',s);
  const epoch=s.pause_menu.scene_epoch,point=[s.game.walker.x,s.game.walker.y];
  s=await pad({buttons:1<<10},1);s=await pad({},1);
  assert.equal(s.pause_menu.scene_epoch,epoch,'on-foot L3 incorrectly invoked native keyboard reset');
  assert(Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<.02);
  s=await pad({buttons:1<<9},1);assert(s.pause_menu.state.open&&s.game.paused);
  const clock=s.progress.clock;await capture('gamepad-pause-menu');
  s=await pad({buttons:1},1);assert(!s.pause_menu.state.open&&!s.game.paused,'A did not activate Resume');
  s=await pad({buttons:1},24);assert.equal(s.game.walker.z,0,'held menu A leaked into jump');
  assert.notEqual(s.game.walker.animation.name,'jump','held menu A started a captured jump');
  assert(s.progress.clock>=clock);s=await pad({},1);
  s=await pad({focused:false,buttons:1},12);s=await pad({buttons:1},12);
  assert.equal(s.game.walker.z,0,'focus-resume held A leaked into jump');
  assert.notEqual(s.game.walker.animation.name,'jump','focus-resume held A started a captured jump');
  s=await pad({},1);s=await pad({buttons:1},6);
  assert.equal(s.game.walker.animation.name,'jump','fresh A did not start the real captured jump');
  const preparation=s.game.walker.animation.t;
  // Source's captured clip has a grounded takeoff preparation; .1s is not airborne.
  s=await pad({buttons:1},12);assert(s.game.walker.z>0,'captured jump did not reach its actual airborne phase');
  const jump={preparation_t:preparation,airborne_t:s.game.walker.animation.t,airborne_z:s.game.walker.z};
  s=await pad({},90);assert.equal(s.game.walker.z,0);assert.equal(s.progress.money,initial.money);
  // Return with ordinary stick input, preserving the base route's real spawn.
  for(let n=0;n<600;n++) {
    const w=s.game.walker,dx=initial.point[0]-w.x,dy=initial.point[1]-w.y,d=Math.hypot(dx,dy);
    if(d<.015)break;
    const speed=Math.min(1.2,d*1.8),forward=(dx*Math.cos(w.h)+dy*Math.sin(w.h))*speed/d,side=(-dx*Math.sin(w.h)+dy*Math.cos(w.h))*speed/d;
    s=await pad({axes:[axis(-side/3),axis(-forward/(forward>=0?3.6:2)),0,0]},1);
  }
  s=await pad({},30);assert(Math.hypot(s.game.walker.x-initial.point[0],s.game.walker.y-initial.point[1])<.04,'ordinary controller return missed spawn');
  await call({op:'orbit',yaw:wrap(initial.heading-s.game.walker.h),pitch:0});s=await pad({},30);
  await capture('gamepad-returned-third','third');await capture('gamepad-returned-eye','eye');await capture('gamepad-returned-top','overhead');
  record('gamepad-focus-menu-jump-return',s);
  const zoom=await observeOverheadZoom({call,pad,capture,record});
  return{zoom,input_path:'native standard pad -> existing key actions and Controls',hardware_qualified:false,foot:true,menu_latch:true,focus_latch:true,jump};
}
export async function observePadDriving({call,pad,record}) {
  let s=await call({op:'status'});assert(s.game.driving&&!s.game.boarding.play);
  const start=[s.game.car.x,s.game.car.y];s=await pad({buttons:1<<7,triggers:[0,.7]},18);
  assert(Math.hypot(s.game.car.vx,s.game.car.vy)>.15,'RT did not accelerate Physical car');
  s=await pad({buttons:1},30);assert(Math.hypot(s.game.car.vx,s.game.car.vy)<.1,'held A did not handbrake');
  assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])<3,'bounded pedal probe left ordinary lane');
  s=await pad({connected:false},1);assert.equal(s.gamepad.connected,null);assert.equal(s.gamepad.controls.throttle,0);
  record('gamepad-physical-pedals-brake-disconnect',s);return{pedals:true,handbrake:true,disconnect_release:true};
}

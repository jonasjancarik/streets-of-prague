// Ordinary wheel + existing standard-pad path. No placement or camera assignment.
import assert from 'node:assert/strict';
const close=(a,b)=>assert(Number.isFinite(a)&&Math.abs(a-b)<1e-8,`${a} != ${b}`);
function identity(s){return {epoch:s.pause_menu.scene_epoch,origin:s.game.car.origin,class:s.game.car.class,variant:s.game.car.variant??null,driving:s.game.driving,money:s.progress.money};}
export function neutralTicks(before,after,count){
  assert.deepEqual(identity(after),identity(before),'pad zoom changed actual ownership/profile/Wallet');
  assert.deepEqual([after.game.walker.x,after.game.walker.y,after.game.walker.h],[before.game.walker.x,before.game.walker.y,before.game.walker.h],'neutral right stick moved the walker');
  const c=after.gamepad.controls;assert(c.throttle===0,'neutral throttle');assert(c.steer===0,'neutral steer');assert.equal(c.jump,false);assert.equal(c.handbrake,false);assert.equal(c.run,false);assert.equal(c.strafe,false);
  close(after.game.elapsed-before.game.elapsed,count/60);assert(Math.abs(after.progress.clock-before.progress.clock-count/60)<1e-6,'pad did not preserve actual fixed Source time');
  return {ticks:count,dt:1/60,car_from:[before.game.car.x,before.game.car.y],car_to:[after.game.car.x,after.game.car.y],velocity_from:[before.game.car.vx,before.game.car.vy],velocity_to:[after.game.car.vx,after.game.car.vy]};
}
function actors(s){return {car:[s.game.car.x,s.game.car.y,s.game.car.h],walker:[s.game.walker.x,s.game.walker.y,s.game.walker.h],driving:s.game.driving,money:s.progress.money};}
export function frame(s,factor){const z=s.overhead_zoom;assert(z&&z.profile==='native_100m_source_input'&&z.error===null);close(z.factor,factor);close(z.height,100*factor);
  assert(z.factor>=.5&&z.factor<=4&&z.source_camera_parity===false);
  if(s.game.view==='overhead'){close(s.camera.eye[1]-s.camera.target[1],z.height);close(s.camera.fov,55);}
  return z;
}
export async function observeOverheadZoom({call,pad,capture,record}){
  let s=await call({op:'view',view:'overhead'});assert(!s.game.driving&&!s.game.paused);frame(s,1);
  const start={actors:actors(s),identity:identity(s),clock:s.progress.clock},views=[];
  async function wheel(delta){const before=await call({op:'status'});const next=await call({op:'wheel',delta_y:delta});
    assert.deepEqual(actors(next),actors(before),'wheel moved an actual actor/Wallet');assert.equal(next.progress.clock,before.progress.clock,'wheel advanced Source time');s=next;return next;}
  await wheel(-Math.log(2)/.0012);frame(s,.5);await capture('zoom-close-overhead','overhead');views.push({factor:.5,height:50});
  await wheel(5000);frame(s,4);await capture('zoom-far-overhead','overhead');views.push({factor:4,height:400});
  await wheel(-Math.log(4)/.0012);frame(s,1);await capture('zoom-normal-100m','overhead');views.push({factor:1,height:100});
  const beforePad=await call({op:'status'});s=await pad({axes:[0,0,0,1]},18);frame(s,Math.exp(.36));
  const neutral_coast=neutralTicks(beforePad,s,18);
  const retained=s.overhead_zoom.factor;
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);await wheel(5000);frame(s,retained);
  const held=s.progress.clock;s=await pad({axes:[0,0,0,1]},6);frame(s,retained);assert.equal(s.progress.clock,held);
  await call({op:'pause_menu',action:'close'});s=await pad({focused:false,axes:[0,0,0,1]},6);frame(s,retained);
  s=await pad({},1);
  for(const view of ['third','eye']){
    await call({op:'view',view});s=await pad({},30);const camera=structuredClone(s.camera),old=s.overhead_zoom.factor;
    await wheel(100);frame(s,Math.min(4,old*Math.exp(.12)));
    assert.deepEqual(s.camera,camera,'latent overhead wheel changed the street camera');
    views.push({view,latent_factor:s.overhead_zoom.factor,camera:s.camera});
  }
  await wheel(-Math.log(s.overhead_zoom.factor)/.0012);frame(s,1);
  await capture('zoom-returned-pedestrian-eye','eye');await capture('zoom-restored-normal-overhead','overhead');
  s=await call({op:'view',view:'third'});s=await pad({},30);frame(s,1);
  assert.deepEqual(identity(s),start.identity,'zoom/input review changed actual actors/ownership/Wallet');
  assert.deepEqual(actors(s).walker,start.actors.walker,'zoom/input review moved the neutral walker');
  record('ordinary-wheel-and-source-pad-overhead-zoom',s);
  return{wheel:true,pad:true,neutral_coast,clamps:[.5,4],normal_height:100,views,hardware_qualified:false,
    source_camera_parity:false,residency_policy:'unchanged radius2; high zoom/ultrawide may reveal unavailable geometry',
    clock_policy:'wheel commands do not step; pad_step advances real fixed1/60 game time',started_clock:start.clock};
}
export function selfTest(){const s={game:{view:'overhead'},camera:{eye:[3,137.5,-4],target:[3,37.5,-4],fov:55},overhead_zoom:{profile:'native_100m_source_input',error:null,factor:1,height:100,source_camera_parity:false}};
  const before={pause_menu:{scene_epoch:1},progress:{clock:12,money:10000},game:{elapsed:1,driving:false,car:{class:'hatch',origin:[0,0,0],x:0,y:0,vx:0,vy:-.008},walker:{x:1,y:2,h:3}}};
  const after=structuredClone(before);after.game.elapsed+=.3;after.progress.clock+=.3;after.game.car.y=-.0024;after.gamepad={controls:{throttle:0,steer:0,jump:false,handbrake:false,run:false,strafe:false}};neutralTicks(before,after,18);after.gamepad.controls.throttle=-0;after.gamepad.controls.steer=-0;neutralTicks(before,after,18);
  const moving=structuredClone(after);moving.gamepad.controls.throttle=1;assert.throws(()=>neutralTicks(before,moving,18));
  const wrong=structuredClone(after);wrong.game.car.origin=[8,0,0];assert.throws(()=>neutralTicks(before,wrong,18));
  frame(s,1);const bad=structuredClone(s);bad.camera.eye[1]=100;assert.throws(()=>frame(bad,1));const ignored=structuredClone(s);ignored.overhead_zoom.factor=2;assert.throws(()=>frame(ignored,1));
}

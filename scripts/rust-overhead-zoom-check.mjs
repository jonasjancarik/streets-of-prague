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
// main.ts zoomBy changes the target only. The overhead camera keeps
// easing through street views, once per completed 60 Hz scripted frame.
function ease(height,factor) {
  const target=100*factor;
  return height+(target-height)*Math.min(1,(target>height?1.6:.9)/60);
}
export function frame(s,factor,height=100*factor){const z=s.overhead_zoom;assert(z&&z.profile==='native_100m_source_input'&&z.error===null);close(z.factor,factor);close(z.height,height);
  assert(z.factor>=.5&&z.factor<=4&&z.source_camera_parity===false);
  if(s.game.view==='overhead'){close(s.camera.eye[1]-s.camera.target[1],z.height);close(s.camera.fov,38);close(s.camera.near,1);
    assert.deepEqual(s.camera.up,[0,0,-1]);assert.equal(z.heading_up,false);assert.deepEqual(z.screen_up,[0,-1]);}
  return z;
}
export async function observeOverheadZoom({call,pad,capture,record}){
  let s=await call({op:'view',view:'overhead'});assert(!s.game.driving&&!s.game.paused);frame(s,1);
  const start={actors:actors(s),identity:identity(s),clock:s.progress.clock},views=[];
  let height=100;
  async function advance(raw,count,factor,zooming=false){
    s=await pad(raw,count);
    for(let i=0;i<count;i++){
      if(zooming)factor=Math.min(4,factor*Math.exp(1.2/60));
      height= ease(height,factor);
    }
    frame(s,factor,height);
  }
  async function settle(factor) {
    // Capture the actual endpoint to the original tolerance. Check every
    // batch against the independent spring, including the first frame.
    frame(s,factor,height);
    let ticks=0;
    while(Math.abs(height-100*factor)>=1e-9) {
      assert(ticks<1921,'overhead camera failed to converge');
      const count=ticks===0?1:120;
      await advance({},count,factor);
      ticks+=count;
    }
    frame(s,factor);
  }
  async function wheel(delta){const before=await call({op:'status'});const next=await call({op:'wheel',delta_y:delta});
    assert.deepEqual(actors(next),actors(before),'wheel moved an actual actor/Wallet');assert.equal(next.progress.clock,before.progress.clock,'wheel advanced Source time');close(next.overhead_zoom.height,before.overhead_zoom.height);s=next;return next;}
  await wheel(-Math.log(2)/.0012);await settle(.5);await capture('zoom-close-overhead','overhead');views.push({factor:.5,height:50});
  await wheel(5000);await settle(4);await capture('zoom-far-overhead','overhead');views.push({factor:4,height:400});
  await wheel(-Math.log(4)/.0012);await settle(1);await capture('zoom-normal-100m','overhead');views.push({factor:1,height:100});
  const beforePad=await call({op:'status'});await advance({axes:[0,0,0,1]},18,1,true);frame(s,Math.exp(.36),height);
  const neutral_coast=neutralTicks(beforePad,s,18);
  const retained=s.overhead_zoom.factor;
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);await wheel(5000);frame(s,retained,height);
  const held=s.progress.clock;s=await pad({axes:[0,0,0,1]},6);frame(s,retained,height);assert.equal(s.progress.clock,held);
  await call({op:'pause_menu',action:'close'});await advance({focused:false,axes:[0,0,0,1]},6,retained);
  await advance({},1,retained);
  for(const view of ['third','eye']){
    await call({op:'view',view});await advance({},30,s.overhead_zoom.factor);const camera=structuredClone(s.camera),old=s.overhead_zoom.factor;
    await wheel(100);frame(s,Math.min(4,old*Math.exp(.12)),height);
    assert.deepEqual(s.camera,camera,'latent overhead wheel changed the street camera');
    views.push({view,latent_factor:s.overhead_zoom.factor,camera:s.camera});
  }
  await wheel(-Math.log(s.overhead_zoom.factor)/.0012);await settle(1);
  await capture('zoom-returned-pedestrian-eye','eye');await capture('zoom-restored-normal-overhead','overhead');
  s=await call({op:'view',view:'third'});s=await pad({},30);frame(s,1);
  assert.deepEqual(identity(s),start.identity,'zoom/input review changed actual actors/ownership/Wallet');
  assert.deepEqual(actors(s).walker,start.actors.walker,'zoom/input review moved the neutral walker');
  record('ordinary-wheel-and-source-pad-overhead-zoom',s);
  return{wheel:true,pad:true,neutral_coast,clamps:[.5,4],normal_height:100,views,hardware_qualified:false,
    source_camera_parity:false,residency_policy:'unchanged radius2; high zoom/ultrawide may reveal unavailable geometry',
    clock_policy:'wheel commands do not step; pad_step advances real fixed1/60 game time',started_clock:start.clock};
}
export function selfTest(){const s={game:{view:'overhead'},camera:{eye:[3,137.5,-4],target:[3,37.5,-4],fov:38,near:1,up:[0,0,-1]},overhead_zoom:{heading_up:false,screen_up:[0,-1],profile:'native_100m_source_input',error:null,factor:1,height:100,source_camera_parity:false}};
  const before={pause_menu:{scene_epoch:1},progress:{clock:12,money:10000},game:{elapsed:1,driving:false,car:{class:'hatch',origin:[0,0,0],x:0,y:0,vx:0,vy:-.008},walker:{x:1,y:2,h:3}}};
  const after=structuredClone(before);after.game.elapsed+=.3;after.progress.clock+=.3;after.game.car.y=-.0024;after.gamepad={controls:{throttle:0,steer:0,jump:false,handbrake:false,run:false,strafe:false}};neutralTicks(before,after,18);after.gamepad.controls.throttle=-0;after.gamepad.controls.steer=-0;neutralTicks(before,after,18);
  const moving=structuredClone(after);moving.gamepad.controls.throttle=1;assert.throws(()=>neutralTicks(before,moving,18));
  const wrong=structuredClone(after);wrong.game.car.origin=[8,0,0];assert.throws(()=>neutralTicks(before,wrong,18));
  frame(s,1);close(ease(100,.5),99.25);close(ease(100,4),108);
  const mid=structuredClone(s);mid.overhead_zoom.factor=.5;mid.camera.eye[1]=136.75;mid.overhead_zoom.height=99.25;
  frame(mid,.5,ease(100,.5));assert.throws(()=>frame(mid,.5));
  const oldLens=structuredClone(s);oldLens.camera.fov=55;assert.throws(()=>frame(oldLens,1));
  const bad=structuredClone(s);bad.camera.eye[1]=100;assert.throws(()=>frame(bad,1));const ignored=structuredClone(s);ignored.overhead_zoom.factor=2;assert.throws(()=>frame(ignored,1));
}

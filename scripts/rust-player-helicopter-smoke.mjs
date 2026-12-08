// Ordinary Source walk -> authored helipad -> flight -> landed exit/save.
// Root owns the one serialized device run. No placement or state mutation API.
import assert from 'node:assert/strict';
import {sourceDetailPolicy} from './rust-source-detail-reach.mjs';
import {readFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {projection} from './rust-courier-smoke.mjs';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';

const padGeo=[14.4147706,50.0722078]; // Source helipads.ts: Zítkovy sady.
const distance=(p,q)=>Math.hypot(p[0]-q[0],p[1]-q[1]);
function guard(s){
  checkLocalR2(s);
  sourceDetailPolicy(s,'player_air',60);
  assert(s.player_air?.requested&&!s.player_air.error,'actual player aircraft prerequisite fault');
  assert(!s.fire?.error&&!s.fire?.gpu_error,'actual shared Source effects prerequisite fault');
}
export function approach(tile,pad){
  const choices=[];
  for(const edge of tile.walk)for(let i=1;i<edge.pts.length;i++){
    const a=edge.pts[i-1],b=edge.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],d=dx*dx+dy*dy;
    if(!d)continue;
    const t=Math.max(0,Math.min(1,((pad[0]-a[0])*dx+(pad[1]-a[1])*dy)/d));
    const point=[a[0]+t*dx,a[1]+t*dy];choices.push({id:edge.id,point,gap:distance(point,pad)});
  }
  choices.sort((a,b)=>a.gap-b.gap||a.id.localeCompare(b.id));
  assert(choices[0]?.gap<20,'authored pad has no bounded real walking approach');
  return choices[0];
}
export const scenario={
  profile:'r2',initialFoot:true,savedFootStart:true,linkedNewFoot:true,flags:['--rapier-r2','--traffic','--crowd','--cycles','--player-helicopters'],
  source_paths:['src/streetQuality.ts','scripts/rust-source-detail-reach.mjs','src/helicopter.ts','src/helipads.ts','public/helicopters.glb',
    'rust/crates/sop-core/src/helicopter.rs','rust/crates/sop-native/src/native_player_air_main.rs',
    'rust/crates/sop-physics/src/engine/player_air.rs','rust/crates/sop-native/src/native_player_air_flight.rs','rust/crates/sop-core/src/flight.rs','src/people.ts','scripts/rust-player-helicopter-smoke.mjs'],
  check:guard,validate:guard,
  async observe(context){
    const {call,step,shot,mark,ready,data,index,walkTo,recordWalkRoute,saved,menuReload,bailout=false}=context;
    let s=await call({op:'status'});guard(s);const money=s.progress.money;
    const pad=proj4('EPSG:4326',projection(index),padGeo);
    const home=pad.map((v,i)=>Math.floor((v+index.origin[i])/index.tile));
    assert.deepEqual(home,[54,57]);
    const tile=JSON.parse(readFileSync(join(data,'tiles/54_57.json'),'utf8')),way=approach(tile,pad);
    // Continue the unchanged genuine Source Foot save; no unrelated car trip.
    assert(!s.game.driving&&!s.game.boarding.play&&!s.game.walker.flight);
    const walking=await walkSourceRoute(context,{goal:way.point,label:'authored-helipad',endpointGap:1,
      guard,arrived:s=>distance([s.game.walker.x,s.game.walker.y],way.point)<1,
      stepAllowance:w=>({profile:'actual_helipad_walking_way',max_steps:Math.min(36000,Math.max(7200,Math.ceil(w.length*60/2.5)+2400))})});
    s=await call({op:'status'});
    // Only the final authored grass connector is direct, with real support.
    const from=[s.game.walker.x,s.game.walker.y],n=Math.ceil(distance(from,pad)/.5);
    assert(n<=42);for(let i=1;i<=n;i++){
      const point=from.map((v,k)=>v+(pad[k]-v)*i/n),surface=await call({op:'surface',x:point[0],y:point[1],level:0});
      assert(surface.ready&&surface.cell===0&&surface.level===0&&Number.isFinite(surface.height),'actual pad connector is obstructed');
    }
    s=await walkTo(pad,'authored-pad-foot-arrival');
    for(let n=0;n<120&&!s.player_air.entries?.some(e=>distance(e.state.point,pad)<1);n++)s=await step({},1);
    assert(s.player_air.hull_ready&&s.player_air.entries.some(e=>distance(e.state.point,pad)<1),'authored pad aircraft did not admit');
    await shot('player-air-parked-eye','eye');await shot('player-air-parked-top','overhead');
    s=await call({op:'interact'});const key=s.player_air.active?.key;assert(key,'ordinary E did not board the real pad aircraft');
    const initial=s.player_air.active.state,hidden=structuredClone(s.game.walker);
    await assert.rejects(call({op:'save',slot:'hand:99'}),{message:'Get out of the helicopter before saving'},'Source forbids save even aboard a landed aircraft');
    for(let n=0;n<600&&s.player_air.active.state.z<initial.z+8;n++)s=await step({handbrake:true},1);
    assert.deepEqual(s.player_air.active.key,key);assert(s.player_air.active.state.spin>.85&&s.player_air.active.state.z>initial.z+7);
    assert.deepEqual(s.game.walker,hidden,'boarding Walker must not become a second moving aircraft');
    s=await step({steer:.25},30);s=await step({throttle:.3},12);s=await step({},120);
    assert(Math.abs(s.player_air.active.state.heading-initial.heading)>.01,'ordinary airborne turn did not reach Source policy');
    const flying=await shot('player-air-flying-third','third');await shot('player-air-flying-top','overhead');
    await call({op:'pause',value:true});s=await call({op:'status'});
    const held={state:s.player_air.active,game:s.game,clock:s.progress.clock,steps:s.physics.scene.steps},generation=s.graphics.generation;
    await call({op:'gpu_destroy'});s=await ready('player-air-paused-recovery');
    assert.equal(s.graphics.generation,generation+1);assert.deepEqual({state:s.player_air.active,game:s.game,clock:s.progress.clock,steps:s.physics.scene.steps},held);
    await call({op:'pause',value:false});
    let departure;
    if(bailout){
      // Ordinary Source climb supplies room to open the existing canopy. No
      // aircraft/Walker placement, timer edit or synthetic landing is used.
      for(let n=0;n<600&&s.player_air.active.state.z<initial.z+16;n++)s=await step({handbrake:true},1);
      assert(s.player_air.active.state.z>=initial.z+16&&s.canopy_ready,'actual bailout height/canopy unavailable');
      for(let n=0;n<120&&s.player_air.active;n++){s=await call({op:'interact'});if(s.player_air.active)s=await step({},1);}
      assert.equal(s.player_air.active,null,'ordinary airborne E did not release the aircraft');
      const jump=s.game.walker.flight;assert(jump?.helicopter&&!jump.open,'E must use the real Source helicopter bailout');
      assert.equal(jump.from_x,hidden.x);assert.equal(jump.from_y,hidden.y);
      assert(s.player_air.entries.some(e=>e.key.epoch===key.epoch&&e.key.serial===key.serial),'bailout replaced the actual aircraft owner');
      s=await step({jump:true},1);assert(s.game.walker.flight?.open&&s.game.walker.flight_pose.canopy_visible,'ordinary Space did not open the Source canopy');
      await shot('player-air-bailout-canopy-third','third');await shot('player-air-bailout-canopy-top','overhead');s=await call({op:'status'});
      assert(s.game.walker.flight?.open&&!s.player_air.active,'Source bailout ended before its save observation');
      // Source settled() forbids saves aboard a Chopper, but permits the real
      // visible Walker after bailout. Its existing schema stores Foot geography.
      s=await saved('hand:1');const savedFlight={point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock};
      for(let n=0;n<1800&&s.game.walker.flight;n+=6)s=await step({throttle:-1},6);
      assert(!s.game.walker.flight&&!s.game.walker.flight_pose.canopy_visible&&!s.game.driving,'ordinary canopy flare did not return to standing');
      assert(s.progress.health>0,'actual bailout landing was fatal');
      const landed={point:[s.game.walker.x,s.game.walker.y],support:s.game.walker_support,health:s.progress.health};
      await shot('player-air-bailout-landed-eye','eye');s=await menuReload('player-air-bailout-source-menu');
      assert(!s.player_air.active&&!s.game.walker.flight&&!s.game.driving,'Source Foot reload retained an aircraft/parachute association');
      departure={bailout:true,canopy:true,saved_while_flight:savedFlight,landed,boarding_fallback:[jump.from_x,jump.from_y]};
    }else{
      for(let n=0;n<900&&!s.player_air.active.state.resting;n++)s=await step({run:true},1);
      assert(s.player_air.active.state.resting&&!s.player_air.active.state.wrecked,'ordinary descent did not land');
      s=await call({op:'interact'});assert.equal(s.player_air.active,null);assert(s.game.walker.flight===null);
      await shot('player-air-landed-exit-eye','eye');s=await saved('hand:1');s=await menuReload('player-air-landed-source-menu');
      departure={landed_exit:true};
    }
    assert.equal(s.progress.money,money,'ordinary aircraft lifecycle changed the saved Foot wallet');
    mark('player-air-lifecycle-complete',s);
    return {ordinary_controls:true,pad:{name:'Zítkovy sady',point:pad,home,walking_edge:way.id},walking,key,
      initial,flying:flying.player_air.active,source_save_forbidden_aboard:true,paused_gpu_recovery:true,...departure};
  },
};
export async function main(argv){
  const near=argv.find(a=>a.startsWith('--near-traffic-cache='));
  assert(near,'--near-traffic-cache=FILE required for real player-air crowd/cycle consumers');
  const bailout=argv.includes('--bailout');
  return ownedMain(argv.filter(a=>a!==near&&a!=='--bailout'),{...scenario,observe:context=>scenario.observe({...context,bailout}),flags:[...scenario.flags,'--near-traffic-cache',resolve(near.slice('--near-traffic-cache='.length))]});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main(process.argv.slice(2));

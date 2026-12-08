// A two-view diagnostic in the existing Native lamp carrier, using ordinary
// Settings controls. No simulation steps are issued between the held views.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const hash=b=>createHash('sha256').update(b).digest('hex');
const read=(p,max=16*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};

export function posedReceiverInputs(profile,cameraPath,validator){
 const seedPath=join(profile,'kv-'+Buffer.from('save:auto').toString('hex')+'.json'),raw=read(seedPath,1024*1024),seed=validator.upgrade(JSON.parse(raw));
 assert(seed&&seed.area==='ujezd'&&seed.car===null&&seed.ticket===null,'genuine Source Ujezd Foot auto required');
 assert([seed.lat,seed.lon,seed.heading,seed.clock,seed.season].every(Number.isFinite));
 const cameraBytes=read(cameraPath),camera=JSON.parse(cameraBytes).camera;
 assert(camera?.eye?.length===3&&camera.target?.length===3&&[...camera.eye,...camera.target].every(Number.isFinite));
 const direction=camera.target.map((v,i)=>v-camera.eye[i]);assert(Math.hypot(...direction)>.1);
 return{raw,seed,direction,proof:{slot:'auto',seed_path:seedPath,bytes:raw.length,sha256:hash(raw),patched_fields:[],source_validator_sha256:validator.sha256,camera_path:cameraPath,camera_bytes:cameraBytes.length,camera_sha256:hash(cameraBytes),direction}};
}

export function posedReceiverHold(s,allowPreparing=false){
 assert(s.game?.paused&&!s.game.driving&&!s.game.boarding.play,'held ordinary Foot required');
 assert(s.physics?.scene&&!s.physics.scene.fault&&!s.physics.error);if(!allowPreparing)assert(s.physics.ready&&s.physics.r2_ready);
 assert.equal(s.physics.scene.epoch,s.physics.epoch,'current Scene epoch required');
 const game=structuredClone(s.game);delete game.paused;
 return{game,progress:s.progress,epoch:s.physics.epoch,scene:{epoch:s.physics.scene.epoch,steps:s.physics.scene.steps},
  physics_poses:s.physics.poses,readback:s.physics.r2?.readback,ridden:s.physics.r2?.ridden_bikes,
  traffic:s.traffic?.poses,cycles:s.traffic?.cycle_poses,motion:s.motion?.poses,body_states:s.motion?.body_states,
  crowd_sequence:s.crowd?.sequence,weather_time:s.weather_fx?.time,weather_random:s.weather_fx?.gameplay_random_draws};
}

export async function checkPosedReceiver({call,step,waitFor,capture,inputs,profile,sunSize=null}){
 assert(sunSize===null||sunSize===512,'only the explicit Source2048 to512 resolution diagnostic');
 let s=await call({op:'pause',value:true});
 async function shadowEdit(row,value,held){
  assert(row==='LampLevel'||row==='SunSize');const sun=row==='SunSize',field=sun?'sun_size':'lamp_level';
  const check=q=>{assert.deepEqual(posedReceiverHold(q),held,'ordinary paused settings changed Source game/actors/weather/Scene');return q;};
  s=check(await call({op:'pause_menu',action:'toggle'}));assert(s.pause_menu.state.open);
  for(let i=0;i<7&&s.pause_menu.state.selected!==5;i++)s=check(await call({op:'pause_menu',action:'down'}));
  assert.equal(s.pause_menu.state.selected,5);s=check(await call({op:'pause_menu',action:'activate'}));
  assert(s.settings.open&&s.settings.page==='Main');
  for(let i=0;i<9&&s.settings.selected!=='Graphics';i++)s=check(await call({op:'settings',action:'down'}));
  assert.equal(s.settings.selected,'Graphics');s=check(await call({op:'settings',action:'activate'}));
  assert.equal(s.settings.page,'Graphics');assert.equal(s.settings.selected,'Quality');
  s=check(await call({op:'settings',action:'activate'}));assert.equal(s.settings.page,'Shadows');
  for(let i=0;i<8&&s.settings.selected!==row;i++)s=check(await call({op:'settings',action:'down'}));
  assert.equal(s.settings.selected,row);assert(!s.settings.graphics.view.shadows.lamp_fixed,'CLI-fixed lamp row is not an ordinary editable setting');
  const before=s.settings.graphics.current_shadow_quality[field];if(sun){assert.equal(before,2048);assert.equal(value,512);}else assert.equal(Math.abs(value-before),1);
  const targets=sun?[1024,512]:[value];
  for(const next of targets){
   s=check(await call({op:'settings',action:next>before?'right':'left'}));
   s=await waitFor(q=>q.settings?.graphics?.shadow_resource_ready&&q.settings.graphics.current_shadow_quality?.[field]===next&&(sun?q.sun_shadows?.gpu?.size===next:q.street_lamps?.render?.shadow_level===next),'ordinary SourceCustom '+row+next+' actual resource publication');check(s);
  }
  const action={page:s.settings.page,row:s.settings.selected,from:before,to:value,accepted_steps:targets};
  assert.equal(s.settings.graphics.stored.choice,'custom');
  assert.equal(read(join(profile,'kv-'+Buffer.from('graphics').toString('hex')+'.json')).toString(),'custom');
  const custom=JSON.parse(read(join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json')));assert.equal(custom[sun?'shadowSize':'cars'],value);
  for(let i=0;i<3;i++)s=check(await call({op:'settings',action:'back'}));
  assert(!s.settings.open&&s.pause_menu.state.open);await call({op:'pause_menu',action:'toggle'});
  // Scripted mode advances only through Step; hide the menu before retaining
  // the paused world. No Step occurs in this UI transaction.
  s=check(await call({op:'pause',value:true}));return action;
 }
 assert.equal(s.settings.graphics.current_shadow_quality.lamp_level,2,'canonical High initial lamp level');
 const prepare=await shadowEdit('LampLevel',3,posedReceiverHold(s));
 await call({op:'pause',value:false});s=await call({op:'view',view:'eye'});s=await step({},12);
 const d=inputs.direction,heading=Math.atan2(-d[2],d[0]),yaw=Math.atan2(Math.sin(heading-s.game.walker.h),Math.cos(heading-s.game.walker.h));
 await call({op:'orbit',yaw,pitch:Math.atan2(d[1],Math.hypot(d[0],d[2]))});
 s=await step({},60);s=await call({op:'pause',value:true});
 const held=posedReceiverHold(s),heldHash=hash(JSON.stringify(held));
 const check=q=>{assert.deepEqual(posedReceiverHold(q),held,'ordinary paused settings changed Source game/actors/weather/Scene');return q;};
 // Exercise the existing F11 panel without changing its camera preferences.
 s=check(await call({op:'first_person_settings',action:'toggle'}));assert(s.first_person_settings?.open,'ordinary F11 panel missing');
 s=check(await call({op:'first_person_settings',action:'close'}));
 s=await waitFor(q=>q.settings?.graphics?.shadow_resource_ready&&q.street_lamps?.render?.shadow_level===3&&q.street_lamps.render.ultra_active&&q.street_lamps.render.ultra_depth_passes>0,'paid current posed3 receiver view');check(s);
 const before=await capture('posed-receiver-lamp3-eye',3);check(await call({op:'status'}));
 const quality=structuredClone(before.settings.graphics.current_shadow_quality),source=structuredClone(before.settings.graphics.source_inputs);
 const action=await shadowEdit('LampLevel',2,held);check(s);
 assert.deepEqual(s.settings.graphics.current_shadow_quality,{...quality,lamp_level:2},'lamp edit changed another shadow control');
 assert.deepEqual(s.settings.graphics.source_inputs,{...source,cars:2},'lamp-only edit changed another Source consumer');
 const after=await capture('posed-receiver-lamp2-eye',2);check(await call({op:'status'}));
 assert.deepEqual(after.camera,before.camera,'paused receiver pair changed the actual rendered camera');
 assert.equal(after.capture_samples,before.capture_samples,'lamp edit changed physical capture AA');
 assert.deepEqual(after.settings.graphics.resolution.current_credit,before.settings.graphics.resolution.current_credit,'lamp edit changed the paid display target');
 let sunComparison=null;
 if(sunSize!==null){
  const sunAction=await shadowEdit('SunSize',sunSize,held);check(s);
  assert.deepEqual(s.settings.graphics.current_shadow_quality,{...quality,lamp_level:2,sun_size:sunSize},'SunSize edit changed another shadow control');
  assert.deepEqual(s.settings.graphics.source_inputs,{...source,cars:2,shadow_size:sunSize},'SunSize edit changed another Source consumer');
  const small=await capture('posed-receiver-lamp2-sun512-eye',2);check(await call({op:'status'}));
  assert.deepEqual(small.camera,after.camera);assert.equal(small.capture_samples,after.capture_samples);assert.deepEqual(small.settings.graphics.resolution.current_credit,after.settings.graphics.resolution.current_credit);
  sunComparison={scope:'Directional shadow resolution only; sun shadows remain enabled, lamp2 unchanged',from:quality.sun_size,to:sunSize,action:sunAction};
 }
 return{scope:'Same paused genuine Source Foot/actors/clock/weather/camera; ordinary SourceCustom lamp3 to2. Visual causal diagnostic only, no automatic stripe verdict or all-shadow acceptance.',seed:inputs.proof,held_sha256:heldHash,scene:held.scene,camera:before.camera,prepare,action,levels:[3,2],simulation_steps_between_views:0,sun_size:quality.sun_size,sun_comparison:sunComparison,sun_disabled:false,visual_review_required:true};
}

// Same-view recovery of already accepted close walls, not an overhead-to-street
// LOD transition. Only actual paid/current shade and wall publications qualify.
export function facadeRecoveryReady(s,expected=null){
 const c=s.close_facades,f=s.foot_shade;
 assert(!s.physics?.error&&!s.physics?.scene?.fault&&!f?.gpu_error&&!f?.cpu?.errors?.length,'facade/shade recovery owner fault');
 if(!s.physics?.ready||!s.physics.r2_ready||!s.physics.r2?.active||s.physics.r2.pending_contacts||!['third','eye'].includes(s.game?.view)||!c||!s.window_material?.ready||!f?.ready||c.pending_jobs||c.shade_waiting||f.cpu?.pending_jobs)return false;
 const street=s.settings?.graphics?.source_inputs?.street;if(!street||c.selection_quality?.reach!==street.wall_reach||c.selection_quality?.walls!==street.walls||JSON.stringify(c.selection_quality)!==JSON.stringify(c.requested_quality)||!(c.metadata_bytes>=c.metadata_quote))return false;
 const visible=c.rows.filter(r=>r.visible);if(!visible.length||visible.length!==c.visible_walls)return false;
 if(visible.some(r=>!r.current_owner||!r.complete||!(r.cpu_bytes>0)||r.error))return false;
 if(visible.some(r=>!f.cpu.tiles.some(t=>JSON.stringify(t.ticket)===JSON.stringify(r.ticket)&&t.ready&&t.uploaded&&!t.error)))return false;
 const rows=visible.map(r=>({ticket:r.ticket,wall:r.wall,complete:r.complete,cpu_bytes:r.cpu_bytes}));
 if(expected&&!expected.every(old=>rows.some(row=>JSON.stringify(row)===JSON.stringify(old))))return false;
 return rows;
}
// The close publisher restores immutable base indices when its current wall is
// absent. A typed Shell draw plus absent audited wall authenticates that path;
// it does not pretend CPU metadata proves the final pixels' appearance.
export function facadeBaseExposed(s,target){
 assert(!s.physics?.error&&!s.physics?.scene?.fault&&!s.foot_shade?.gpu_error,'facade transition fault');
 const c=s.close_facades;if(!s.physics?.ready||!s.physics.r2_ready||!s.window_material?.ready||s.game?.view!=='third'||!c)return false;
 assert(c.metadata_bytes>=c.metadata_quote,'actual close metadata funding');
 const rows=c.rows.filter(r=>r.wall===target.wall&&JSON.stringify(r.ticket.tile)===JSON.stringify(target.ticket.tile));
 assert(c.rows.filter(r=>r.visible||rows.includes(r)&&r.wanted).every(r=>!r.error&&r.current_owner),'foreign/error current close owner');
 return rows.some(r=>r.wanted)&&!rows.some(r=>r.visible)&&s.capture_draw?.world_shell_draws>0&&s.capture_draw.world_shell_fallback_draws===0;
}
export function facadeTransitionHold(s){
 const h=posedReceiverHold(s,true);delete h.game.view;delete h.game.orbit_yaw;delete h.game.orbit_pitch;return h;
}
export function facadeTransitionCamera(actual,expected){
 assert(actual&&expected,'actual camera pair required');
 const rest=c=>{const r={...c};for(const k of ['eye','target','up','fov','near'])delete r[k];return r;};assert.deepEqual(rest(actual),rest(expected));
 for(const field of ['eye','target','up']){
  const a=actual[field],b=expected[field];if(a===undefined||b===undefined){assert.deepEqual(a,b);continue;}
  assert(a.length===3&&b.length===3&&[...a,...b].every(Number.isFinite));assert(Math.hypot(...a.map((v,i)=>v-b[i]))<=1e-8,'camera '+field+' changed geometrically');
 }
 for(const field of ['fov','near'])assert(Number.isFinite(actual[field])&&Number.isFinite(expected[field])&&Math.abs(actual[field]-expected[field])<=1e-10,'camera '+field+' changed');
}
export async function checkFacadeRecovery({call,step,waitFor,capture,inputs,transition=false}){
 let s=await call({op:'view',view:'third'});s=await step({},12);
 const d=inputs.direction,heading=Math.atan2(-d[2],d[0]),yaw=Math.atan2(Math.sin(heading-s.game.walker.h),Math.cos(heading-s.game.walker.h));
 await call({op:'orbit',yaw,pitch:Math.atan2(d[1],Math.hypot(d[0],d[2]))});await step({},60);
 s=await waitFor(q=>q.physics?.ready&&q.physics.r2_ready&&q.street_lamps?.frame_input_ready,'actual current Third setup before pause');
 s=await call({op:'pause',value:true});const held=posedReceiverHold(s),camera=s.camera;
 const check=q=>{assert.equal(q.game.view,'third');assert.deepEqual(posedReceiverHold(q,true),held,'same-view recovery changed paused Source state');assert.deepEqual(q.camera,camera,'same-view recovery moved camera');return q;};
 s=await waitFor(q=>{check(q);return facadeRecoveryReady(q);},'complete current Third close walls and paid contact shade');
 const selected=facadeRecoveryReady(s);assert(selected);const before=await capture('facade-current-third',2);check(await call({op:'status'}));
 const generation=s.graphics.generation;
 if(transition){
  const baseShader=read(new URL('../rust/shaders/native_shell.wgsl',import.meta.url),64*1024);assert(baseShader.toString('utf8').includes('let modules=b>.5;'),'base Shell must retain Source modules for mapped ground fronts');
  const target=selected.find(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===1&&r.wall===1101);assert(target,'actual audited left-facade wall must be in the accepted Third cohort');
  const fixed=facadeTransitionHold(s),orbit={yaw:s.game.orbit_yaw,pitch:s.game.orbit_pitch};
  const hold=q=>{assert.deepEqual(facadeTransitionHold(q),fixed,'camera transition changed paused gameplay/actors/Scene/clock/RNG');assert.equal(q.graphics.generation,generation,'camera transition changed device');const delta=q.game.orbit_yaw-orbit.yaw;assert(Number.isFinite(delta)&&Math.abs(Math.atan2(Math.sin(delta),Math.cos(delta)))<=1e-10&&Number.isFinite(q.game.orbit_pitch)&&Math.abs(q.game.orbit_pitch-orbit.pitch)<=1e-10,'camera transition changed intended orbit');return q;};
  const third=q=>{hold(q);assert.equal(q.game.view,'third');facadeTransitionCamera(q.camera,camera);return q;};
  hold(await call({op:'view',view:'overhead'}));
  s=await waitFor(q=>{hold(q);return q.game.view==='overhead'&&q.close_facades.rows.length===0&&q.close_facades.visible_walls===0;},'ordinary Overhead withdrawn close facade demand');
  const withdrawn={view:s.game.view,camera:s.camera,close_facades:s.close_facades,foot_shade:s.foot_shade.cpu};
  hold(await call({op:'view',view:'third'}));hold(await call({op:'orbit',yaw,pitch:Math.atan2(d[1],Math.hypot(d[0],d[2]))}));
  const exposed=await capture('facade-base-returned-third',2);hold(exposed);assert.equal(exposed.game.view,'third');third(await call({op:'status'}));
  assert(facadeBaseExposed(exposed,target),'coarse fallback was not actually exposed in the captured current frame');
  facadeTransitionCamera(exposed.camera,before.camera);
  assert.equal(exposed.capture_samples,before.capture_samples);assert.deepEqual(exposed.settings.graphics.resolution.current_credit,before.settings.graphics.resolution.current_credit);
  s=await waitFor(q=>{third(q);return facadeRecoveryReady(q,selected);},'returned Third complete current close facade cohort');
  const fine=await capture('facade-fine-returned-third',2);hold(fine);assert.equal(fine.game.view,'third');third(await call({op:'status'}));assert(facadeRecoveryReady(fine,selected));facadeTransitionCamera(fine.camera,before.camera);assert.equal(fine.capture_samples,before.capture_samples);assert.deepEqual(fine.settings.graphics.resolution.current_credit,before.settings.graphics.resolution.current_credit);
  return{scope:'Ordinary paused Third to Overhead to Third; actual unmasked typed base Shell exposed before complete paid close/shade return. No GPU loss, forced withdrawal or weather lifecycle.',seed:inputs.proof,base_shader_sha256:hash(baseShader),selected,target,withdrawn,exposed:{close_facades:exposed.close_facades,draw:exposed.capture_draw},scene:held.scene,device_generation:generation,simulation_steps_between_views:0,visual_review_required:true,whole_scene_appearance_qualified:false};
 }
 await call({op:'gpu_destroy'});
 s=await waitFor(q=>{check(q);return q.graphics.ready&&!q.graphics.initializing&&q.graphics.generation===generation+1&&facadeRecoveryReady(q,selected);},'same Third close-wall/shade publication after GPU recovery');
 const after=await capture('facade-recreated-third',2);check(await call({op:'status'}));
 assert.deepEqual(after.camera,before.camera);assert.equal(after.capture_samples,before.capture_samples);assert.deepEqual(after.settings.graphics.resolution.current_credit,before.settings.graphics.resolution.current_credit);
 assert(facadeRecoveryReady(before,selected)&&facadeRecoveryReady(after,selected),'actual captured close wall/shade owners differ');
 for(const field of ['world_shell_draws','world_masonry_draws','world_paint_draws','world_shop_sign_draws'])if(before.capture_draw[field]>0)assert(after.capture_draw[field]>0,'recovered facade family draw absent: '+field);
 return{scope:'Same paused Third/Source state/camera/current paid close-wall selection and shade before/after real GPU destruction; overhead-to-street LOD excluded',seed:inputs.proof,selected,current_epoch:s.physics.epoch,current_scene_steps:s.physics.scene.steps,device_generations:[generation,s.graphics.generation],simulation_steps_between_views:0,visual_review_required:true,whole_scene_appearance_qualified:false};
}

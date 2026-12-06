import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {serviceDents} from './rust-service-dents-check.mjs';
const raw=gunzipSync(readFileSync(new URL('../rust/assets/heavy-road-v1.bin.gz',import.meta.url)),{maxOutputLength:16*1024*1024});
assert.equal(raw.subarray(0,8).toString(),'SOPHVY01');assert.equal(createHash('sha256').update(raw.subarray(64)).digest('hex'),raw.subarray(32,64).toString('hex'));
const bank=JSON.parse(raw.subarray(64,64+raw.readUInt32LE(12))),same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
export const heavyRoad=c=>['truck','artic','garbage'].includes(c);
export function heavyProfile(c){const b=bank.bodies.find(b=>b.type===c);assert(b,'canonical heavy body');return {class:c,body_style:'default',variant:null,spec:b.spec,axles:b.axles,length:b.spec.L,width:b.spec.W,doors:b.doors};}
export function heavyEye(c){const b=bank.bodies.find(b=>b.type===c);assert(b);return[b.spec.L/2-b.vr_cab[0],b.vr_cab[1],-(b.spec.W/2-.6)];}
export function heavyCapture(s,c,view,seated){
 if(s.car_environment?.renderer?.staged)assert(s.car_environment.renderer.heavy_consumer,'Heavy material lost the actual shared environment owner');
 const h=s.heavy_roads;assert(h?.assets_ready&&!h.loading&&!h.error&&!h.gpu_error&&h.cpu_credit>0&&h.view_cpu_bytes>0,'complete heavy model/CPU owner');
 assert(h.render?.instances>0&&h.render.buffer_bytes===8303692&&h.renderer_cpu_bytes>0,'actual heavy geometry/poses not resident');
 if(seated){assert(same(h.owned?.id,s.player_vehicle.id)&&h.owned.class===c,'actual owned heavy picture ID');serviceDents(s,h.owned.draw_dents);const id=s.player_vehicle.id,key=id.generation*4294967296+id.slot+3;assert.equal(h.render.cockpit,view==='eye'?key:null);assert.equal(s.cockpit.render.heavy,view==='eye'?key:null);}
 if(!seated){assert(!s.game.driving&&!s.player_vehicle.controlled);assert.equal(s.cockpit.render.heavy,null);if(view==='eye'){const height=s.camera.eye[1]-s.game.walker_support.gz;assert(height>=1.45&&height<=1.95,'actual pedestrian eye height');}}
 if(seated&&s.physics?.r2?.active){const body=s.physics.r2.owned_four_wheel;assert(same(body?.id,s.player_vehicle.id)&&body.class===c&&body.body_handle,'actual canonical heavy must use its same-key owned R2 body');assert.equal(body.body.wheel_count,4);assert.equal(body.readback?.motion.sequence,s.physics.scene.steps);assert.equal(s.player_vehicle.legacy_solver,false);}
 assert(s.capture_draw?.actor_draws>0);return h;
}
export function selfTestHeavy(){for(const c of ['truck','artic','garbage']){assert.equal(heavyProfile(c).variant,null);assert(heavyEye(c).every(Number.isFinite));}assert.equal(heavyProfile('artic').length,16.5);assert.deepEqual(heavyEye('truck'),[3.05,2.3,-.65]);assert.throws(()=>heavyProfile('bus'));}

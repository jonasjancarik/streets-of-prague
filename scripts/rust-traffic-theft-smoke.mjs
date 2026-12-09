import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as cityMain} from './rust-rapier-praha-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {check,observe,observeParked,observePavement,selfTest,bindBusCorridorGeometry} from './rust-traffic-theft-check.mjs';
import {districtPlan,observeDistrict} from './rust-district-route-check.mjs';
export function preflightDistrict(argv){
 const on=argv.includes('--district-check');if(on)assert(argv.includes('--parked-check')&&!argv.some(a=>['--moving-auto-check','--pavement-check','--resume-check'].includes(a)),'district requires the complete ordinary parked-car flow');return on;
}
export function preflightMovingAuto(argv){
 const on=argv.includes('--moving-auto-check');
 if(on)assert(argv.includes('--parked-check')&&!argv.includes('--pavement-check')&&!argv.includes('--resume-check')&&argv.filter(a=>a.startsWith('--graphics=')).length===1&&argv.includes('--graphics=auto'),'moving Auto requires the same parked route and explicit canonical Auto');
 return on;
}
export async function main(argv){
 const fullProduct=argv.includes('--full-product-profile');
 const movingAutoCheck=preflightMovingAuto(argv),districtCheck=preflightDistrict(argv);
 const option=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(option,'--near-traffic-cache=FILE required');
 const near=resolve(option.slice('--near-traffic-cache='.length)),validator=await sourceValidator(),parked=argv.includes('--parked-check'),pavement=argv.includes('--pavement-check');
 if(fullProduct){const bus=argv.find(a=>a.startsWith('--bus-model-cache='));assert(bus,'full product requires its actual bus geometry bank');const root=resolve(import.meta.dirname,'..');bindBusCorridorGeometry(resolve(bus.slice('--bus-model-cache='.length)),{data:resolve(root,'public/data/praha_now'),assets:resolve(root,'public')});}
 return cityMain(argv.filter(a=>(fullProduct||a!==option)&&a!=='--full-product-profile'&&a!=='--parked-check'&&a!=='--pavement-check'&&a!=='--moving-auto-check'&&a!=='--district-check'),{profile:'r2',fullProduct,movingAutoCheck,districtPlan:districtCheck?districtPlan:null,...(movingAutoCheck?{renderHz:60}:{}),initialFoot:parked||pavement,ownedDriveProjection:parked,sourceDefaultR2:true,flags:['--traffic','--crowd','--cycles','--police','--near-traffic-cache',near],
  source_paths:[...(districtCheck?['scripts/rust-district-route-check.mjs']:[]),'scripts/rust-traffic-theft-smoke.mjs','scripts/rust-traffic-theft-check.mjs','scripts/rust-rapier-r2-sedans.mjs','rust/tests/fixtures/vehicles.json','src/main.ts',...(movingAutoCheck?['src/graphics.ts','rust/crates/sop-app/src/persistence/graphics/auto.rs','rust/crates/sop-native/src/native_auto_metrics.rs','rust/crates/sop-native/src/native_graphics_settings/automatic.rs']:[]),'rust/crates/sop-core/src/traffic/ordinary_takeover.rs','rust/crates/sop-native/src/native_traffic_take_main.rs','rust/crates/sop-app/src/road/native_player_cabin.rs','rust/crates/sop-app/src/road/native_player_seat.rs','rust/crates/sop-native/src/native_crowd/bus_driver.rs','src/parking.ts','src/pavement.ts','rust/crates/sop-core/src/traffic/pavement.rs','rust/crates/sop-native/src/native_parking_departures.rs','rust/crates/sop-native/src/native_parking_observation.rs','rust/crates/sop-native/src/native_parking_context.rs','rust/crates/sop-world/src/parking_inputs/producer.rs','rust/crates/sop-native/src/native_parking_registry.rs','rust/crates/sop-native/src/native_scene_stop.rs'],
  validate:check,check:s=>{check(s);assert(s.traffic_take);return s.physics;},observe:async c=>{if(pavement){const natural=await observePavement(c);if(!parked)return natural;const interaction=await observeParked(c,validator);return{natural,interaction};}return parked?observeParked({...c,movingAutoCheck,...(districtCheck?{districtJourney:context=>observeDistrict({...context,valid:check,plan:c.district,departure:context.districtDeparture})}:{})},validator):observe(c,validator);}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))await selfTest();else await main(process.argv.slice(2));}

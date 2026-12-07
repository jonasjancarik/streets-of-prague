import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as cityMain} from './rust-rapier-praha-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {check,observe,observeParked,observePavement,selfTest} from './rust-traffic-theft-check.mjs';
export async function main(argv){
 const option=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(option,'--near-traffic-cache=FILE required');
 const near=resolve(option.slice('--near-traffic-cache='.length)),validator=await sourceValidator(),parked=argv.includes('--parked-check'),pavement=argv.includes('--pavement-check');
 return cityMain(argv.filter(a=>a!==option&&a!=='--parked-check'&&a!=='--pavement-check'),{profile:'r2',initialFoot:parked||pavement,ownedDriveProjection:parked,sourceDefaultR2:true,flags:['--traffic','--crowd','--cycles','--police','--near-traffic-cache',near],
  source_paths:['scripts/rust-traffic-theft-smoke.mjs','scripts/rust-traffic-theft-check.mjs','scripts/rust-rapier-r2-sedans.mjs','rust/tests/fixtures/vehicles.json','src/main.ts','rust/crates/sop-core/src/traffic/ordinary_takeover.rs','rust/crates/sop-native/src/native_traffic_take_main.rs','rust/crates/sop-app/src/road/native_player_cabin.rs','rust/crates/sop-app/src/road/native_player_seat.rs','rust/crates/sop-native/src/native_crowd/bus_driver.rs','src/parking.ts','src/pavement.ts','rust/crates/sop-core/src/traffic/pavement.rs','rust/crates/sop-native/src/native_parking_departures.rs','rust/crates/sop-native/src/native_parking_observation.rs','rust/crates/sop-native/src/native_parking_context.rs','rust/crates/sop-world/src/parking_inputs/producer.rs','rust/crates/sop-native/src/native_parking_registry.rs','rust/crates/sop-native/src/native_scene_stop.rs'],
  validate:check,check:s=>{check(s);assert(s.traffic_take);return s.physics;},observe:async c=>{if(pavement){const natural=await observePavement(c);if(!parked)return natural;const interaction=await observeParked(c,validator);return{natural,interaction};}return parked?observeParked(c,validator):observe(c,validator);}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))await selfTest();else await main(process.argv.slice(2));}

import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {fire,observeFire} from './rust-fire-check.mjs';
import {observeFireJob,fireJob} from './rust-fire-job-check.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
export async function main(argv){
 const option=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(option,'--near-traffic-cache=FILE required');
 const validator=await sourceValidator();const job=argv.includes('--fire-job');let expected=null;
 return ownedMain(argv.filter(a=>a!==option&&a!=='--fire-job'),{profile:'r2',flags:['--rapier-r2','--traffic','--crowd','--cycles','--police','--ambulances','--fire-brigade','--near-traffic-cache',resolve(option.slice('--near-traffic-cache='.length))],
  source_paths:['scripts/rust-fire-job-check.mjs','src/jobs.ts','src/missions.ts','rust/crates/sop-core/src/fire_mission.rs','scripts/rust-fire-smoke.mjs','scripts/rust-fire-check.mjs','scripts/rust-medical-check.mjs','scripts/rust-police-check.mjs','src/fire.ts','src/brigade.ts','src/cannon.ts','rust/assets/fire-service-v1.bin.gz','rust/crates/sop-native/src/native_fire.rs','rust/crates/sop-native/src/native_fires.rs','rust/crates/sop-native/src/native_fire_callbacks.rs','rust/crates/sop-native/src/native_fire_main.rs','rust/crates/sop-native/src/native_fire_cannon.rs','rust/crates/sop-native/src/native_fire_view.rs','rust/crates/sop-render/src/fire_service.wgsl','rust/crates/sop-render/src/fire_gear.wgsl','rust/crates/sop-core/src/fire.rs','rust/crates/sop-core/src/brigade.rs','rust/crates/sop-core/src/brigade/fighter.rs','rust/crates/sop-core/src/cannon.rs'],
  validate:fire,check:s=>{fire(s,{ready:true});if(expected!==null)assert.equal(fireJob(s).progress.fire_done,expected);return s.physics;},observe:async context=>{const result=await observeFire(context,validator,job?{job:observeFireJob}:{});if(job)expected=result.job.expectedCounter;return result;}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main(process.argv.slice(2));

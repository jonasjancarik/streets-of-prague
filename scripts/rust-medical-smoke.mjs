// One ordinary clinical + owned-body continuation over the existing Praha runner.
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {observeRiders} from './rust-rapier-r2-riders.mjs';
import {medical,observeMedical} from './rust-medical-check.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
export async function main(argv){
 const option=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(option,'--near-traffic-cache=FILE required');const near=resolve(option.slice('--near-traffic-cache='.length));
 const validator=await sourceValidator();
 return ownedMain(argv.filter(a=>a!==option),{profile:'r2',flags:['--rapier-r2','--traffic','--crowd','--cycles','--police','--ambulances','--near-traffic-cache',near],
  source_paths:['scripts/rust-medical-smoke.mjs','scripts/rust-medical-check.mjs','src/ambulance.ts','src/beacons.ts','rust/assets/ambulance-service-v1.bin.gz','rust/crates/sop-native/src/native_medical.rs','rust/crates/sop-native/src/native_medical_main.rs','rust/crates/sop-native/src/native_medical_r2.rs','rust/crates/sop-native/src/native_medical_restore.rs','rust/crates/sop-native/src/native_medical_view.rs','rust/crates/sop-render/src/ambulance_service.wgsl','rust/crates/sop-core/src/ambulance.rs'],
  validate:medical,check:s=>{medical(s,{ready:true});return s.physics;},
  observe:async context=>{const guard=s=>medical(s,{ready:true});const riders=await observeRiders({...context,guard,leaveOnFoot:true});const clinical=await observeMedical(context,riders.receipt.accepted.event.person,validator);return{rider:riders.receipt,medical:clinical};}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main(process.argv.slice(2));

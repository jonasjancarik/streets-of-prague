// One ordinary clinical + owned-body continuation over the existing Praha runner.
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {medical,observeMedical,observeMedicalPatient,observeMedicalOwned} from './rust-medical-check.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {observePatientRun,patientJob} from './rust-ambulance-job-check.mjs';
export async function main(argv){
 const option=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(option,'--near-traffic-cache=FILE required');const near=resolve(option.slice('--near-traffic-cache='.length));
 const validator=await sourceValidator();
 const patient=argv.includes('--patient-job');let patientExpected=null;
 if(patient)assert(argv.some(a=>a.startsWith('--seed-profile='))&&argv.some(a=>a.startsWith('--seed-slot=')),'Patient run requires an existing genuine owned ambulance seed profile/slot');
 const checkpoint=argv.find(a=>a.startsWith('--owned-checkpoint='));
 assert(!checkpoint||!argv.some(a=>/^--seed-(profile|slot)=/.test(a)),'genuine checkpoint owns seed profile and auto slot');
 const args=argv.filter(a=>a!==option&&a!==checkpoint&&a!=='--patient-job');
 if(checkpoint)args.push('--seed-profile='+resolve(checkpoint.slice('--owned-checkpoint='.length),'profile'),'--seed-slot=auto');
 return ownedMain(args,{profile:'r2',ownedSeed:checkpoint||patient?'ambulance':null,flags:['--rapier-r2','--traffic','--crowd','--cycles','--police','--ambulances','--near-traffic-cache',near],
  source_paths:['scripts/rust-ambulance-job-check.mjs','src/jobs.ts','src/missions.ts','rust/crates/sop-core/src/ambulance_mission.rs','scripts/rust-medical-smoke.mjs','scripts/rust-medical-check.mjs','scripts/rust-rapier-r2-riders.mjs','scripts/rust-rapier-r2-ridden-check.mjs','scripts/rust-smoke-cycles.mjs','src/ambulance.ts','src/beacons.ts','rust/assets/ambulance-service-v1.bin.gz','rust/crates/sop-native/src/native_medical.rs','rust/crates/sop-native/src/native_medical_main.rs','rust/crates/sop-native/src/native_medical_r2.rs','rust/crates/sop-native/src/native_medical_restore.rs','rust/crates/sop-native/src/native_medical_view.rs','rust/crates/sop-render/src/ambulance_service.wgsl','rust/crates/sop-core/src/ambulance.rs'],
  validate:medical,check:s=>{medical(s,{ready:true});if(patientExpected!==null)assert.equal(patientJob(s).progress.ambulance_done,patientExpected,'fresh Source restore lost Patient run counter');return s.physics;},
  observe:async context=>{if(patient){const job=await observePatientRun(context,validator);patientExpected=job.expectedCounter;return{patient_job:job,clinical_setup_reused:true};}if(checkpoint)return{medical:await observeMedicalOwned(context,validator),clinical_setup_reused:resolve(checkpoint.slice('--owned-checkpoint='.length)),whole_clinical_receipt:false};const clinicalPatient=await observeMedicalPatient(context);const clinical=await observeMedical(context,clinicalPatient.patient,validator);return{rider:clinicalPatient.receipt,medical:clinical};}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main(process.argv.slice(2));

// One ordinary Refuse slice on the existing owned Praha runner. Root owns GPU execution.
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {observeRefuse,refuse} from './rust-refuse-check.mjs';
export async function main(argv){
 const cache=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(cache,'actual --near-traffic-cache=FILE required');
 return ownedMain(argv.filter(a=>a!==cache),{profile:'r2',flags:['--rapier-r2','--traffic','--crowd','--cycles','--police','--refuse',cache],check:s=>{assert(s.physics?.r2_requested&&!s.physics.error);},validate:s=>{assert(!s.physics?.error&&!s.refuse?.error&&!s.refuse?.gpu_error);},source_paths:['src/refuse.ts','src/beacons.ts','src/traffic.ts','rust/crates/sop-core/src/refuse.rs','rust/crates/sop-native/src/native_refuse.rs','rust/crates/sop-native/src/native_refuse_main.rs','rust/assets/refuse-bins-v1.bin.gz'],observe:async context=>{refuse(await context.call({op:'status'}));return observeRefuse(context);}});
}
if(process.argv[1]&&pathToFileURL(resolve(process.argv[1])).href===import.meta.url)await main(process.argv.slice(2));

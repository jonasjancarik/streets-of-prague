// Root's combined native observer: genuine walk/placement, no position injection.
import assert from 'node:assert/strict';
import {SOURCE_STOP} from './rust-bus-passenger-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const KEY=1627,LIMIT=64*1024*1024;
export function stopBankSnapshot(s){
 const b=s.departures?.bank;assert(b?.profile==='native_known_complete_source_stop_bank');assert(!b.error&&!b.gpu_error,JSON.stringify(b));
 assert(b.decode_jobs>=0&&b.decode_jobs<=2);if(!b.runtime||!b.gpu)return null;const r=b.runtime,g=b.gpu,q=r.status;
 if(r.tram_signs){
  assert.equal(r.tram_signs,620);assert.equal(r.bus_signs,3102);
  assert.equal(b.map_signs,3722);assert.equal(r.all_map_signs,3722);
  assert.equal(r.visible_keys.filter(k=>k>=3102).length,q.tram_visible);
  assert(r.visible_keys.every(k=>Number.isSafeInteger(k)&&k>=0&&k<3722));
  if(r.ready)assert.equal(q.tram_catalogue_pending,false);
 }else{assert.equal(b.map_signs,3102);assert.equal(r.all_map_signs,3102);}
 assert(g.label_capacity===32&&g.print_capacity===16&&g.visible_capacity===32);
 assert(g.total_reserved_gpu_bytes<=LIMIT&&g.total_reserved_gpu_bytes===g.buffers+g.textures+g.upload_credit&&g.upload_credit===2*1024*1024);
 assert(r.records.length<=32&&new Set(r.records.map(p=>p.key)).size===r.records.length);
 assert(q.preparing<=2&&q.decoded_bytes<=32*256*48*4+16*320*1024*4);
 assert(r.visible_keys.length<=32&&r.visible_keys.length===q.visible&&q.printed<=16);
 for(const key of r.visible_keys){const row=r.records.find(p=>p.key===key);assert(row&&g.labels[row.label_slot]===key,'visible name must retain its same-key image slot');}
 return b;
}
export async function observeStopBankAt176({call,step,mark,shot}){
 let s=await call({op:'status'});assert(!s.game.driving&&!s.buses?.active);assert.equal(s.departures.name,SOURCE_STOP.name);
 for(let n=0;;n++){const b=stopBankSnapshot(s);if(b?.runtime.ready&&b.runtime.visible_keys.includes(KEY))break;
  assert(n<1200,'actual placed176 stop bank remained unready');s=await step({},1);
 }
 const verify=s=>{const b=stopBankSnapshot(s),r=b.runtime,row=r.records.find(p=>p.key===KEY),placed=r.placements.find(p=>p.key===KEY);
  assert(row&&placed&&row.print_slot!==null&&b.gpu.prints[row.print_slot]===KEY);assert(placed.point.every(Number.isFinite)&&Number.isFinite(placed.height)&&Number.isFinite(placed.angle));assert(Math.hypot(s.game.walker.x-placed.point[0],s.game.walker.y-placed.point[1])<20);return b;};
 await call({op:'view',view:'eye'});s=await step({},1);for(let n=0;!(stopBankSnapshot(s)?.runtime.ready);n++){assert(n<300);s=await step({},1);}verify(s);
 assert(s.departures.bank.runtime.status.printed>0,'close ordinary Eye camera must consume genuine printed route picture');
 const receipt={key:KEY,point:s.departures.bank.runtime.placements.find(p=>p.key===KEY).point,uploads:s.departures.bank.runtime.status.uploads,gpu_bytes:s.departures.bank.gpu.total_reserved_gpu_bytes};
 mark('complete-stop-bank176-ordinary-eye',s);if(shot){await shot('complete-stop-bank176-eye','eye');await shot('complete-stop-bank176-top','overhead');}
 return receipt;
}
export async function observeStopBank(context,{onObstruction=null}={}){
 await walkSourceRoute(context,{goal:[-4364.590744043468,2114.220962140086],label:'complete-stop-bank176',endpointGap:9,onObstruction,
   arrived:s=>s.departures?.name===SOURCE_STOP.name,guard:s=>{assert(!s.game.driving&&!s.buses?.active);stopBankSnapshot(s);}});
 return observeStopBankAt176(context);
}
// Reuse the already necessary bus ride/change of place in Root's batch. No extra
// replay or invented far-camera move is required merely to test retirement.
export function assertStopBankRetired(s,receipt){const b=stopBankSnapshot(s);assert(b?.runtime.ready);assert(!b.runtime.records.some(p=>p.key===receipt.key));assert(!b.runtime.visible_keys.includes(receipt.key));assert(b.runtime.status.uploads>=receipt.uploads);return b;}
export function selfTest(){const s={departures:{bank:{profile:'native_known_complete_source_stop_bank',decode_jobs:2,map_signs:3102,runtime:{all_map_signs:3102,records:[{key:KEY,label_slot:0,print_slot:0}],visible_keys:[KEY],status:{preparing:2,decoded_bytes:0,visible:1,printed:1}},gpu:{label_capacity:32,print_capacity:16,visible_capacity:32,buffers:20000,textures:32000000,upload_credit:2097152,total_reserved_gpu_bytes:34117152,labels:[KEY],prints:[KEY]}}}};
 assert(stopBankSnapshot(s));
 const mixed=structuredClone(s),bank=mixed.departures.bank,live=bank.runtime;
 bank.map_signs=live.all_map_signs=3722;live.bus_signs=3102;live.tram_signs=620;
 live.visible_keys[0]=live.records[0].key=bank.gpu.labels[0]=bank.gpu.prints[0]=3102;
 live.status.tram_visible=1;assert(stopBankSnapshot(mixed));
 live.status.tram_visible=0;assert.throws(()=>stopBankSnapshot(mixed));
 const wrong=structuredClone(s);wrong.departures.bank.gpu.labels[0]=42;assert.throws(()=>stopBankSnapshot(wrong));const huge=structuredClone(s);huge.departures.bank.gpu.total_reserved_gpu_bytes=LIMIT+1;assert.throws(()=>stopBankSnapshot(huge));}
if(process.argv[1]?.endsWith('rust-stop-bank-check.mjs')&&process.argv.includes('--self-test')){selfTest();console.log('Complete stop bank bounded same-key observer contracts passed; no device.');}

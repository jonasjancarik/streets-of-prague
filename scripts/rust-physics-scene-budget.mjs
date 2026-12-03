import assert from 'node:assert/strict';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
// Immutable historical partitions and the measured full scheduled-rail R2
// partition stay explicit. No arbitrary or uncharged Scene is accepted.
export function sceneBudget(p){
  assert([64,96,128,144].map(n=>n*1024*1024).includes(p.reservation_bytes),'unknown physics Scene reservation');
  assert([p.scene.owned_bytes,p.scene.shape_reservation_bytes].every(n=>Number.isSafeInteger(n)&&n>=0),'invalid physics reservation accounting');
  // Absent metadata belongs to the immutable historical 1 MiB partition.
  const records=p.owner_record_reservation_bytes??1024*1024;
  const full=[128,144].map(n=>n*1024*1024).includes(p.reservation_bytes);
  assert(full?p.r2_requested&&records===19*1024*1024:records===1024*1024 || (p.reservation_bytes===96*1024*1024 && records===2*1024*1024),'unknown physics owner partition');
  assert(p.scene.owned_bytes<=records,'physics owner records exceed charged partition');
  if(p.r2?.local_envelope)checkLocalR2({physics:p});
  const shapes=p.reservation_bytes-records;
  assert(p.shape_reservation_limit_bytes===undefined || p.shape_reservation_limit_bytes===shapes,'physics shape partition mismatch');
  assert(p.scene.shape_reservation_bytes<=shapes,'actual shapes exceed charged Scene share');
  return shapes;
}

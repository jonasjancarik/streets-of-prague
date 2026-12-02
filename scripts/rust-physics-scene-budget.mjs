import assert from 'node:assert/strict';
// Both immutable historical 64 MiB candidates and the measured native 96 MiB
// partition are supported. Neither permits an uncharged/unbounded Scene.
export function sceneBudget(p){
  assert([64*1024*1024,96*1024*1024].includes(p.reservation_bytes),'unknown physics Scene reservation');
  assert([p.scene.owned_bytes,p.scene.shape_reservation_bytes].every(n=>Number.isSafeInteger(n)&&n>=0),'invalid physics reservation accounting');
  assert(p.scene.owned_bytes<=1024*1024,'physics owner records exceed 1 MiB');
  const shapes=p.reservation_bytes-1024*1024;
  assert(p.scene.shape_reservation_bytes<=shapes,'actual shapes exceed charged Scene share');
  return shapes;
}

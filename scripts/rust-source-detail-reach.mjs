// Assertions on existing ordinary captures, not another scene/observer owner.
import assert from 'node:assert/strict';
export function sourceDetailPolicy(s,family,base,retainedBase){
 const street=s.settings?.graphics?.source_inputs?.street,p=s[family]?.source_detail_policy;
 assert(street&&p,'actual cached Source detail policy missing: '+family);
 assert.equal(p.few_reach,street.few_reach);assert.equal(p.enter_m,base*street.few_reach);assert.equal(p.keep_m,retainedBase===undefined?base*street.few_reach*1.15:retainedBase*street.few_reach);
 if(family==='boat'){
  const b=Math.min(32,1.5*street.avatar_reach);assert.equal(p.occupant_base_m,b);assert.equal(p.occupant_enter_m,b*street.few_reach);assert.equal(p.occupant_keep_m,b*street.few_reach*1.15);
  assert.equal(p.body_close.length,13);assert.equal(p.occupant_close.length,13);assert(p.body_close.concat(p.occupant_close).every(b=>typeof b==='boolean'));
 }
 return p;
}
export function detailShots(shot,family,base,retainedBase){return async(...args)=>{const s=await shot(...args);sourceDetailPolicy(s,family,base,retainedBase);return s;};}

import assert from 'node:assert/strict';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
const CAR='hand:1700000000001',FOOT='hand:1700000000002',BAD='hand:1700000000003';
const near=(a,b)=>assert(Math.abs(a-b)<.003,'Source geographic round-trip exceeded existing3mm placement allowance');
const persistent=p=>({...p,weather:{kind:p.weather.kind,fixed:p.weather.fixed}});
export async function saveOccupied(page){return page.evaluate(slot=>__rust.saveSlot(slot,1700000000001),CAR);}
export async function observeSourceSaves(page,carRaw,braked,exited){
 const validator=await sourceValidator();assert(validator.upgrade(JSON.parse(carRaw)),'actual Source validator rejected browser occupied save');
 const footRaw=await page.evaluate(slot=>__rust.saveSlot(slot,1700000000002),FOOT),foot=JSON.parse(footRaw);
 assert(validator.upgrade(foot));assert.equal(foot.v,2);assert.equal(foot.car,null);assert.equal(foot.area,braked.streaming?.area||'ujezd');
 assert.equal(await page.evaluate(slot=>localStorage.getItem('save:'+slot),FOOT),footRaw,'canonical same-origin Source slot differs');
 const moved=await page.evaluate(()=>__rust.step(60,{throttle:1,steer:.25}));assert(moved.game.distance_walked>exited.game.distance_walked+.5);
 await page.evaluate(slot=>__rust.loadSlot(slot),FOOT);const restoredFoot=await page.evaluate(()=>__rust.status());
 assert(!restoredFoot.game.driving);near(restoredFoot.game.walker.x,exited.game.walker.x);near(restoredFoot.game.walker.y,exited.game.walker.y);
 assert.equal(restoredFoot.game.walker.h,moved.game.walker.h,'Source foot resume should retain live heading');
 assert.deepEqual(persistent(restoredFoot.progress),persistent(exited.progress));
 await page.evaluate(slot=>__rust.loadSlot(slot),CAR);const restoredCar=await page.evaluate(()=>__rust.status());
 assert(restoredCar.game.driving);near(restoredCar.game.car.x,braked.game.car.x);near(restoredCar.game.car.y,braked.game.car.y);
 assert.deepEqual(persistent(restoredCar.progress),persistent(braked.progress));
 // Real explicit import preserves future/opaque fields on the shared raw adapter.
 const augmented={...JSON.parse(carRaw),opaque:{label:'Žluťoučký 🦊',keep:[1,null,true]}};
 await page.evaluate(raw=>__rust.importSource(raw),JSON.stringify(augmented));
 assert.deepEqual(JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000004))).opaque,augmented.opaque);
 const rejection=await page.evaluate(async({footRaw,bad})=>{const before=JSON.stringify(__rust.status()),errors=[];
  for(const changed of [{...JSON.parse(footRaw),v:999},{...JSON.parse(footRaw),area:JSON.parse(footRaw).area==='praha'?'ujezd':'praha'}]){let error;try{await __rust.importSource(JSON.stringify(changed));}catch(e){error=String(e);}if(!error)throw Error('unsupported save was accepted');errors.push(error);if(JSON.stringify(__rust.status())!==before)throw Error('failed import changed live state');}
  localStorage.setItem('save:'+bad,'corrupt-original');let protectedError;try{__rust.saveSlot(bad,1700000000005);}catch(e){protectedError=String(e);}if(!protectedError||localStorage.getItem('save:'+bad)!=='corrupt-original')throw Error('unreadable original slot was overwritten');
  return {newer_and_other_area_unchanged:true,corrupt_slot_preserved:true,errors};
 },{footRaw,bad:BAD});
 // Every Source weather kind/mode now loads onto the one browser Weather by
 // the Source main.ts rule (begin(fixed ? kind : automatic(kind)); fixed);
 // a capture patches only kind/fixed and keeps sibling raw keys.
 const weather={};
 for(const [kind,fixed,want] of [['rain',true,'rain'],['mist',false,'cloudy'],['snow',false,'snow'],['clear',false,'clear']]){
  await page.evaluate(raw=>__rust.importSource(raw),JSON.stringify({...foot,weather:{kind,fixed,note:{keep:'Žluťoučký'}}}));
  const s=await page.evaluate(()=>__rust.status());assert.equal(s.weather.kind,want);assert.equal(s.weather.fixed,fixed);assert(!s.weather.live);
  if(kind==='rain')assert.equal(s.progress.weather.conditions.wet,1,'Source begin settles the wet street');
  if(kind==='snow')assert.equal(s.progress.weather.conditions.cover,1,'Source begin settles the snow cover');
  const out=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000008)));assert.deepEqual(out.weather,{kind:want,fixed,note:{keep:'Žluťoučký'}});
  weather[kind+(fixed?':fixed':':changing')]={kind:s.weather.kind,conditions:s.progress.weather.conditions};
 }
 // Source v1 has the same position/car fields and gains default jobs/rep.
 const v1={...foot,v:1};delete v1.jobs;delete v1.rep;assert(validator.upgrade(v1));
 await page.evaluate(raw=>__rust.importSource(raw),JSON.stringify(v1));const upgraded=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000006)));
 assert.equal(upgraded.v,2);assert.deepEqual(upgraded.jobs,{done:{},failed:0,earned:0});assert.deepEqual(upgraded.rep,{});
 await page.evaluate(slot=>__rust.loadSlot(slot),FOOT);
 assert.equal(await page.evaluate(slot=>localStorage.getItem('save:'+slot),FOOT),footRaw);
 assert.equal(await page.evaluate(slot=>localStorage.getItem('save:'+slot),CAR),carRaw);
 await page.getByRole('button',{name:'Save',exact:true}).click();
 const uiSlot=await page.evaluate(()=>localStorage.getItem('rust-browser:last-slot'));assert.match(uiSlot,/^hand:\d+$/);
 const uiRaw=await page.evaluate(slot=>localStorage.getItem('save:'+slot),uiSlot);assert(validator.upgrade(JSON.parse(uiRaw)));
 const uiBefore=await page.evaluate(()=>__rust.status());await page.evaluate(()=>__rust.step(60,{throttle:1}));
 await page.getByRole('button',{name:'Load',exact:true}).click();const uiAfter=await page.evaluate(()=>__rust.status());
 near(uiBefore.game.walker.x,uiAfter.game.walker.x);near(uiBefore.game.walker.y,uiAfter.game.walker.y);
 return {source_validator_sha256:validator.sha256,canonical_keys:['save:'+CAR,'save:'+FOOT],foot_roundtrip:true,occupied_roundtrip:true,opaque_fields_preserved:true,v1_upgraded:true,ordinary_save_load_buttons:true,weather_modes_admitted:weather,...rejection};
}

// Natural Source Metro inspection, ordinary movement and actual Wallet only.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {approachMetro,awaitMetroReady,metro,heldBody} from './rust-metro-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const key=id=>id?`${id.slot}:${id.generation}`:null;
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function inspector(s){const p=s.police;assert(p?.requested&&p.assets_ready&&p.gpu_ready&&p.initialized,'actual police/inspector owners unavailable');
  assert.equal(p.error,null);assert.equal(p.gpu_error,null);assert.equal(p.runtime?.fault,null);const i=p.inspector;
  assert.equal(i?.profile,'native_known_metro_street_inspector');assert.equal(i.epoch,s.pause_menu.scene_epoch);assert.equal(i.fault,null);return i;}
// External choice is an actual authored walk vertex; native WalkingWay still
// certifies every connector and segment. No coordinates or movement are injected.
export function departureGoal(data,index,s,escalate=false){const at=inspector(s).at,ti=Math.floor((at[0]+index.origin[0])/index.tile),tj=Math.floor((at[1]+index.origin[1])/index.tile),available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));let bytes=0;
  for(let di=-1;di<=1;di++)for(let dj=-1;dj<=1;dj++){const i=ti+di,j=tj+dj;if(!available.has(`${i}_${j}`))continue;const path=join(data,'tiles',`${i}_${j}.json`);assert(statSync(path).size<=512*1024);const raw=readFileSync(path);bytes+=raw.length;assert(bytes<=4*1024*1024);const tile=JSON.parse(raw);assert(tile.i===i&&tile.j===j);
    for(const edge of tile.walk??[])for(const point of edge.pts??[]){const d=Math.hypot(point[0]-at[0],point[1]-at[1]);if(d>=(escalate?90:12)&&d<=(escalate?130:20))return{goal:point.slice(0,2),tile:[i,j],edge:edge.id??null,encoded_bytes:bytes};}}
  throw Error('actual bounded local walk vertex unavailable; no invented inspector escape point');}
async function entrance(c,name){let s=await c.call({op:'status'});for(let n=0;n<120;n++){const rows=s.metro_markers?.placements?.filter(p=>p.placed&&!p.gone&&Math.hypot(p.point[0]-s.game.walker.x,p.point[1]-s.game.walker.y)<180)??[];
    if(rows.length){const p=rows.reduce((a,b)=>Math.hypot(a.point[0]-s.game.walker.x,a.point[1]-s.game.walker.y)<=Math.hypot(b.point[0]-s.game.walker.x,b.point[1]-s.game.walker.y)?a:b);await walkSourceRoute(c,{goal:p.point,label:`inspector-reenter-${name}`,endpointGap:2.5,arrived:v=>Math.hypot(v.game.walker.x-p.point[0],v.game.walker.y-p.point[1])<3,guard:v=>assert(!v.metro_trip.active)});return;}
    s=await c.step({},1);await sleep(20);
  }throw Error('genuine destination entrance placement unavailable');}
export async function observeInspector(c,{data,index,approachCheckpoint=null,action='run'}){assert(['run','pay','report','escalate'].includes(action));const {call,step,mark,shot,recover}=c;
  const approached=await approachMetro(c,{data,index,approachCheckpoint});let s=await awaitMetroReady(c);for(let n=0;n<600&&!(s.police?.initialized&&s.police?.gpu_ready&&s.police?.inspector);n++)s=await step({},1);inspector(s);
  const before=structuredClone({money:s.progress.money,checks:inspector(s).checks,hatch:heldBody(s.game.car),key:s.player_vehicle.key}),trips=[];
  for(let attempt=0;attempt<8&&inspector(s).phase!=='decide';attempt++){
    if(attempt)await entrance(c,attempt);s=await awaitMetroReady(c);s=await call({op:'interact'});const from=metro(s).from;assert.equal(metro(s).phase,'ticket');assert(['Malostranská','Staroměstská'].includes(from));assert(metro(s).inspector_enabled);
    const checks=inspector(s).checks,arrivals=metro(s).arrivals;let admitted=false;
    for(let n=0;n<600;n++){s=await call({op:'metro',key:'without'});if(metro(s).phase==='pick'){admitted=true;break;}assert.equal(metro(s).phase,'ticket');assert.equal(s.progress.money,before.money);s=await step({},1);await sleep(10);}
    assert(admitted,'real inspector person/model/capacity reservation unavailable');assert(inspector(s).trip_reserved&&inspector(s).reserved&&!inspector(s).person);assert.equal(metro(s).ticket_purchases,0);assert.equal(s.progress.money,before.money);
    s=await call({op:'metro',key:from==='Malostranská'?'up':'down'});assert.equal(metro(s).selected,from==='Malostranská'?8:9);s=await call({op:'metro',key:'confirm'});assert.equal(metro(s).phase,'ride');const plan=structuredClone(metro(s).trip.steps);
    s=await call({op:'metro',key:'confirm'});let ticks=0;while(metro(s).active&&ticks<7200){s=await step({},1);ticks++;if(ticks%30===0)await sleep(10);}assert(!metro(s).active&&metro(s).arrivals===arrivals+1,'real supported no-ticket arrival incomplete');
    const i=inspector(s);assert.equal(i.checks,checks+1);assert(Number.isFinite(i.last_roll)&&i.last_roll>=0&&i.last_roll<1);assert.equal(i.phase,i.last_roll<.15?'decide':'off');assert(!i.person,'inspector actor allocated before Source run');assert.equal(s.progress.money,before.money);assert.deepEqual(heldBody(s.game.car),before.hatch);assert.equal(s.player_vehicle.key,before.key);
    trips.push({attempt,from,destination:metro(s).destination,plan,ticks,arrival:metro(s).last_arrival,roll:i.last_roll,phase:i.phase,clock:s.progress.clock});mark(`inspector-natural-arrival-${attempt}`,s);
  }
  assert.equal(inspector(s).phase,'decide','bounded genuine trips produced no inspection; no forced roll or qualification');const decision=structuredClone(inspector(s));assert(decision.left>0&&decision.left<=5&&decision.reserved&&!decision.person);
  s=await recover(s);assert.equal(inspector(s).phase,'decide');await shot('inspector-decision','third',{settle:0});let actor=null,walk=null;
  if(action==='pay'){s=await call({op:'inspector_pay'});assert.equal(inspector(s).phase,'off');assert.equal(inspector(s).person,null);}
  else{const wantsCall=action==='report'||action==='escalate',chosen=departureGoal(data,index,s,wantsCall);mark('inspector-pinned-authored-walk',s);walk=await walkSourceRoute(c,{goal:chosen.goal,label:'inspector-source-run',pace:wantsCall?'run':'walk',endpointGap:1.5,arrived:v=>inspector(v).phase!=='decide',guard:v=>assert.equal(inspector(v).phase,'decide')});
    s=await call({op:'status'});assert.equal(inspector(s).phase,'chase','Source timeout payment is not actor/run acceptance');actor=structuredClone(inspector(s).person);assert(actor?.id&&actor.look?.hex?.length===4&&actor.look.hex.every(Number.isInteger));assert.equal(s.progress.money,before.money);assert(!s.crowd?.state?.poses?.some(p=>key(p.id)===key(actor.id)),'independent inspector reused a civilian lease');
    const priorPause=s.game.paused;s=await call({op:'pause',value:true});
    try{
      assert(s.game.paused);assert.equal(s.pause_menu.state.open,false,'actor picture must not open the pause MENU');
      await shot('inspector-person-third','third',{settle:0});s=await call({op:'status'});detailedInspector(s,actor);
      await shot('inspector-person-top','overhead',{settle:0});
      s=await call({op:'view',view:'eye'});const eyeUntil=Date.now()+5000;
      while(!(s.camera?.fov===55&&Math.abs(s.camera.eye[1]-s.eye_camera.height)<.2&&Math.hypot(s.camera.eye[0]-s.game.walker.x,s.camera.eye[2]+s.game.walker.y)<.6)){assert(Date.now()<eyeUntil,'actual pedestrian lens did not replace previous camera');await sleep(20);s=await call({op:'status'});}
      const p=inspector(s).person,e=s.camera.eye,dx=p.point[0]-e[0],dz=-p.point[1]-e[2],d=Math.hypot(dx,dz);assert(Number.isFinite(p.gz)&&d>.1);
      await call({op:'orbit',yaw:wrap(Math.atan2(-dz,dx)-s.game.walker.h),pitch:Math.max(-1.2,Math.min(.6,Math.atan2(p.gz+1-e[1],d)))});
      await shot('inspector-person-eye','eye',{settle:0,retainOrbit:true});s=await call({op:'status'});detailedInspector(s,actor);
      assert.equal(s.pause_menu.state.open,false);assert.equal(s.progress.money,before.money);
    }finally{s=await call({op:'pause',value:priorPause});}

    if(wantsCall)return observeEscalation(c,{action,s,chosen,before,trips,approached,decision,actor,walk});
    for(let n=0;n<1800&&inspector(s).fines===decision.fines;n++)s=await step({},1);assert.equal(inspector(s).fines,decision.fines+1,'actual inspector did not catch/pay; no synthetic reward or fine');assert.equal(key(inspector(s).person?.id),key(actor.id),'payment replaced the genuine inspector');
  }
  const paid=Math.min(1200,before.money);assert.equal(s.progress.money,before.money-paid);assert.equal(inspector(s).fines,decision.fines+1);assert.equal(inspector(s).last_paid,paid);assert.equal(inspector(s).owed,0);mark('inspector-actual-fine',s);await shot('inspector-fine','third',{settle:0});
  return{completed:true,branch:action,expected_money:before.money-paid,trips,approach:approached,decision,actor,walk,final:structuredClone(inspector(s)),called_observed:inspector(s).called,escalation_qualified:false,arrest_qualified:false};
}
// Reuses the same natural trip and authored WalkingWay. A failed witness/report
// remains a failure; this never manufactures a wanted level or an inspector.
async function observeEscalation(c,{action,s,chosen,before,trips,approached,decision,actor,walk}){
  const {call,step,mark,shot}=c;
  const noticeBefore=s.police.runtime.last_notice?.sequence??0;
  const escape=await walkSourceRoute(c,{goal:chosen.goal,label:'inspector-call-run',pace:'run',endpointGap:1.5,
    arrived:v=>inspector(v).called,
    guard:v=>{assert.equal(inspector(v).phase,'chase','real inspector caught/gave up before the call');assert.equal(inspector(v).fines,decision.fines);assert.equal(v.progress.money,before.money);assert.equal(key(inspector(v).person?.id),key(actor.id));}});
  s=await call({op:'status'});const called=structuredClone(inspector(s)),notice=structuredClone(s.police.runtime.last_notice);
  // A delayed witness leaves zero stars on the call tick, so Source clears the debt.
  if(action==='report'){
    assert(called.called&&called.owed===0&&s.police.runtime.stars===0);
    assert(notice?.sequence>noticeBefore&&notice.crime==='fare_dodge'&&notice.stamp!==null&&notice.result==='Reported');
    const reports=s.police.runtime.reports;
    assert.equal(reports.length,1);const report=structuredClone(reports[0]);
    assert.deepEqual(report.point,notice.point);assert.equal(report.heat,1);assert(report.left>0&&report.left<=16);
    assert.equal(s.progress.money,before.money);mark('inspector-real-delayed-report',s);
    const paid=Math.min(1200,before.money);
    let ticks=0;
    while(ticks<1800&&(s.police.runtime.stars===0||inspector(s).fines===decision.fines)){
      const prev=s.police.runtime.reports[0]?.left;
      s=await step({},8);ticks+=8;
      const i=inspector(s),r=s.police.runtime;
      assert.equal(i.owed,0);assert.equal(r.last_notice.sequence,notice.sequence);
      assert([decision.fines,decision.fines+1].includes(i.fines));
      assert.equal(s.progress.money,before.money-(i.fines-decision.fines)*paid);
      if(r.reports.length){assert(r.reports[0].left<prev);assert.equal(r.stars,0);}
      else assert(r.stars>=1);
    }
    assert.equal(s.police.runtime.reports.length,0);assert(s.police.runtime.stars>=1);
    assert.equal(inspector(s).fines,decision.fines+1);assert.equal(inspector(s).last_paid,paid);
    assert.equal(s.progress.money,before.money-paid);
    mark('inspector-witness-report-matured-and-ordinary-fine',s);
    await shot('inspector-report-third','third',{settle:0});
    return{completed:true,branch:'delayed-report',expected_money:before.money-paid,trips,approach:approached,decision,actor,walk,escape,called,notice,report,ticks,paid,final:structuredClone(inspector(s)),called_observed:true,escalation_qualified:false,arrest_qualified:false};
  }
  assert(called.called&&called.owed===1500,'actual Source call/debt was not retained by genuine wanted state');
  assert(notice?.sequence>noticeBefore&&notice.crime==='fare_dodge'&&notice.stamp!==null,'actual inspector FareDodge producer receipt unavailable');
  assert(s.police.runtime.stars>=1,'real witnesses/police have not produced wanted state; no forced heat');
  assert.equal(s.progress.money,before.money);mark('inspector-real-call-and-debt',s);
  const busted=s.police.arrest.busted,paid=Math.min(1500,before.money),phases=[];let ticks=0,debited=false;
  const until=Date.now()+150000;
  while(s.police.arrest.busted===busted||s.police.arrest.active){
    assert(Date.now()<until&&ticks<10800,'actual inspector debt officer/arrest arrival did not complete');
    const p=s.police;assert.equal(p.runtime.fault,null);assert.equal(p.arrest.fault,null);
    if(phases.at(-1)?.phase!==p.arrest.phase){phases.push({phase:p.arrest.phase,clock:s.progress.clock,kept:p.arrest.kept});mark(`inspector-arrest-${p.arrest.phase??'arrival'}`,s);}
    if(p.arrest.busted>busted){debited=true;assert.equal(s.progress.money,before.money-paid);assert.equal(inspector(s).owed,0);}
    else{assert.equal(s.progress.money,before.money);assert.equal(inspector(s).owed,1500,'debt was forgiven before a real arrest; escalation remains unqualified');}
    s=await step({},1);ticks++;
  }
  assert(debited);assert.equal(s.police.arrest.busted,busted+1);assert.equal(s.progress.money,before.money-paid);
  assert.equal(inspector(s).fines,decision.fines,'late arrest debt must not issue an ordinary 1200 fine as well');assert.equal(inspector(s).owed,0);
  assert.equal(s.police.runtime.heat,0);assert(!s.game.driving&&!s.game.boarding.play);
  const settled=s.progress.money;s=await step({},120);assert.equal(s.progress.money,settled,'completed arrest charged the same debt twice');
  mark('inspector-real-debt-collected-once',s);await shot('inspector-cell-third','third',{settle:0});await shot('inspector-cell-eye','eye',{settle:0});await shot('inspector-cell-top','overhead',{settle:0});
  return{completed:true,branch:'escalate',expected_money:before.money-paid,trips,approach:approached,decision,actor,walk,escape,called,notice,phases,arrest_steps:ticks,paid,final:structuredClone(inspector(s)),called_observed:true,escalation_qualified:true,arrest_qualified:true};
}
export function detailedInspector(s,actor){const view=s.crowd?.visual?.inspector,render=s.crowd?.render;assert.equal(view?.role,'canonical_civilian_inspector');assert.equal(key(view.id),key(actor.id));assert.deepEqual(view.look,actor.look);assert(view.visible&&view.cpu_bytes>0&&view.extra_gameplay_random_draws===0);assert(render?.capacity>=3&&render.visible<=render.capacity&&s.crowd.packed_ids?.length===render.visible&&s.crowd.packed_ids.includes(view.encoded),'same full inspector ID must be in the actual detailed GPU cohort');assert.equal(s.pause_menu.state.open,false);}
export async function selfTest(){const i={profile:'native_known_metro_street_inspector',epoch:7,fault:null},s={police:{requested:true,initialized:true,assets_ready:true,gpu_ready:true,error:null,gpu_error:null,runtime:{fault:null},inspector:i},pause_menu:{scene_epoch:7}};assert.equal(inspector(s),i);assert.throws(()=>detailedInspector(s,{id:{slot:0,generation:1},look:{hex:[1,2,3,4],sleeves:true}}));assert.throws(()=>inspector({...s,police:{...s.police,inspector:{...i,epoch:6}}}));assert.throws(()=>inspector({...s,police:{...s.police,gpu_ready:false}}));}

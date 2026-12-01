// Source pedestrian handParcel observer. This module owns no process or actor.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {mission,projection,payout} from './rust-courier-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
export const PARCEL='#f2a51a';
const key=id=>`${id?.slot}:${id?.generation}`;
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function pedestrianPlan(s){
  const m=mission(s),p=m.plan;
  assert.equal(m.id,'courier');
  assert.equal(p?.recipe,'pedestrian','Source selected another recipe (including a genuine classic fallback); no pedestrian qualification or reroll');
  // 85..140 is the randomized minimum, not a cap on actual returned distance.
  assert(Number.isFinite(p.distance)&&p.distance>=85&&p.distance<=200);
  assert(Math.hypot(p.from.x-p.to.x,p.from.y-p.to.y)>58);
  const tens=x=>Math.round(x/10)*10;
  assert.equal(p.pay,tens(90+p.distance/1000*220));assert.equal(p.bonus,tens(p.pay*.5));
  assert.equal(p.pickup_limit,120);assert.equal(p.dropoff_limit,90+Math.ceil(p.distance/1.4));
  return m;
}
export function parcelState(s,on,{requireInteraction=true}={}){
  const b=s.cycles?.carried_bag;
  assert(b,'real shared parcel owner absent');if(requireInteraction)assert(b.interaction_ready,'real shared parcel consumer unavailable');
  assert.equal(b.carried,null,'fresh pedestrian scope must not replace an unrelated carried box');
  assert.equal(b.parcel,on);assert.equal(b.back,on?PARCEL:null);return b;
}
export function idleFootState(s){
  assert.equal(s.taxi_mission?.runtime?.handoff,null,'idle owner retained an active handoff');
  assert.equal(s.taxi_mission.runtime.handoff_owner?.reserved,false,'idle handoff reservation retained or unavailable');
  assert.equal(s.taxi_mission.runtime.handoff_owner.pending,null,'idle handoff preparation retained');
  parcelState(s,false,{requireInteraction:false});
}
function foot(s){assert(!s.game.driving&&!s.game.boarding.play&&s.game.walker.flight==null,'pedestrian Courier lost actual foot control');}
function contact(s,pickup){
  foot(s);const m=pedestrianPlan(s),h=m.handoff;
  assert(h&&h.pickup===pickup&&h.person&&h.near&&!h.exchanged&&h.hold===null,'genuine eligible handoff/contact absent');
  assert.equal(h.label,pickup?'Take parcel':'Hand over parcel');
  assert.equal(s.crowd?.state?.fault,null,'actual Crowd owner faulted');
  const people=s.crowd.state.poses.filter(p=>key(p.id)===key(h.person));assert.equal(people.length,1,'contact lease missing or duplicated');const p=people[0];
  assert(p&&Number.isInteger(p.id.slot)&&Number.isInteger(p.id.generation)&&p.id.generation>0,'actual contact full City ID missing');
  assert.equal(p.state,'flee');assert(!p.held&&Number.isFinite(p.height));
  assert(p.appearance.look.hex.length===4&&p.appearance.look.hex.every(x=>Number.isInteger(x)&&x>=0&&x<=0xffffff));
  assert.equal(p.appearance.look.hex[0],pickup?0xdf921e:0x31858c);assert.equal(p.appearance.look.hex[1],0x23272e);assert.equal(p.appearance.look.sleeves,true);
  assert(Math.hypot(p.x-h.target[0],p.y-h.target[1])<1e-6,'contact pose not at Source spot');
  return p;
}
function aim(s,p){const w=s.game.walker,lens=s.eye_camera;
  // The preceding capture is overhead. Use the actual retained pedestrian lens,
  // whose height follows every street view, rather than that camera's 100m eye.
  assert(lens&&Number.isFinite(lens.height)&&Number.isFinite(lens.ahead),'actual pedestrian lens unavailable');
  const ex=w.x+Math.cos(w.h)*lens.ahead,ey=w.y+Math.sin(w.h)*lens.ahead;
  return{yaw:wrap(Math.atan2(p.y-w.y,p.x-w.x)-w.h),
    pitch:Math.max(-.65,Math.min(.2,Math.atan2(p.height+.9-lens.height,Math.hypot(p.x-ex,p.y-ey))))};}
function release(s,who,pickup){
  const m=pedestrianPlan(s),h=m.handoff,r=h?.last_release;
  assert(h?.exchanged&&h.pickup===pickup&&r&&key(r.person)===key(who.id),'actual same-call contact release witness absent');
  assert.equal(h.person,null,'released contact is still locally claimed');
  assert.equal(r.state,'flee');assert.equal(r.time,0);assert.deepEqual(r.look,who.appearance.look);
  const retained=s.crowd.state.poses.filter(p=>key(p.id)===key(who.id));assert.equal(retained.length,1,'handoff retired/duplicated its real person');
  assert.deepEqual(retained[0].appearance,who.appearance,'handoff changed source person/Look');parcelState(s,pickup);return r;
}
function coverage(s){return JSON.stringify([s.navigation?.revision,s.streaming?.coarse_ready,s.streaming?.wanted,s.ground_ready,s.taxi_mission?.ready]);}
async function offer({call,step,mark},before){
  let s=await call({op:'status'});const epoch=s.pause_menu.scene_epoch,started=Date.now();let attempts=0,waitSteps=0;
  while(attempts<8){
    foot(s);assert.equal(s.game.view,'eye');const prior=s.taxi_mission?.runtime;
    assert(prior?.state==='idle'&&prior.plan===null&&prior.fault===null&&prior.awaiting_receipt===false,'cannot retry a mutated/faulted planning owner');
    const clock=s.progress.clock;
    const r=await call({op:'mission',action:'job'});attempts++;assert.equal(r.progress.clock,clock,'ordinary J advanced simulation clock');
    if(r.mission_consumed===true){pedestrianPlan(r);return{state:r,attempts,wait_steps:waitSteps};}
    const m=r.taxi_mission?.runtime;
    assert(r.taxi_mission?.available&&m?.state==='idle'&&m.plan===null&&m.fault===null&&m.last_error?.kind==='unready','ordinary J failed outside safe preplanning readiness');
    assert.equal(m.epoch,epoch);assert.equal(m.awaiting_receipt,false);assert.equal(r.taxi_mission.progress.sequence,m.sequence);
    assert.deepEqual(m.progress,before.progress);assert.equal(r.progress.money,before.money);
    for(const n of ['done','courier_done','failed','earned','taxis','couriers','pubs'])assert.equal(r.taxi_mission.progress[n],before.projection[n],'preplanning refusal changed Source progress/standing');
    const old=coverage(r);mark('pedestrian-courier-planning-unready',r);s=r;
    while(coverage(s)===old){
      assert(Date.now()-started<60000&&waitSteps<1200,'planning remained unready without new actual coverage/readiness');
      s=await step({},1);waitSteps++;await sleep(10);s=await call({op:'status'});assert.equal(s.pause_menu.scene_epoch,epoch);
    }
  }assert.fail('bounded early planning readiness retries exhausted');
}
export async function observeFootCourier({call,step,shot,mark,recordWalkRoute}){
  let s=await call({op:'status'}),m=mission(s);foot(s);assert.equal(s.game.view,'eye');assert.equal(m.state,'idle');assert.equal(m.progress.courier_done,0);parcelState(s,false);
  const before={money:s.progress.money,progress:structuredClone(m.progress),projection:structuredClone(projection(s))};
  const proposal=await offer({call,step,mark},before);s=proposal.state;m=pedestrianPlan(s);const plan=structuredClone(m.plan);
  mark('pedestrian-courier-source-offer',s);await shot('pedestrian-courier-offer','eye');
  s=await call({op:'mission',action:'job'});assert.equal(s.mission_consumed,true);m=pedestrianPlan(s);assert(m.state==='on'&&m.step===0&&m.steps===3&&m.dialog.active);
  const run=m.run,brief=[];
  while(m.dialog.active){
    assert(brief.length<4&&m.current_line?.text);brief.push(m.current_line.text);const clock=s.progress.clock;
    s=await shot(`pedestrian-courier-brief-${brief.length}`,'eye');assert(s.progress.clock>clock&&!s.game.paused);
    s=await call({op:'mission',action:'next'});assert.equal(s.mission_consumed,true);m=pedestrianPlan(s);
  }
  assert.equal(brief.length,1,'Source pedestrian plan has one actual override line');
  s=await step({},1);assert.equal(pedestrianPlan(s).step,1);
  const ratios=[],boundaries={},contacts=[];
  for(const pickup of [true,false]){
    const stage=pickup?1:2,place=pickup?plan.from:plan.to,goal=[place.x,place.y],limit=pickup?plan.pickup_limit:plan.dropoff_limit;
    parcelState(s,!pickup);
    const path=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:pickup?'sender':'recipient',endpointGap:2.5,
      arrived:state=>{const h=pedestrianPlan(state).handoff;return h?.near||Math.hypot(state.game.walker.x-goal[0],state.game.walker.y-goal[1])<2.5;},
      guard:state=>{const n=pedestrianPlan(state);foot(state);assert(n.state==='on'&&n.run===run&&n.step===stage,'Source pedestrian step ended before handoff');}});
    s=await call({op:'status'});
    for(let n=0;n<600&&!pedestrianPlan(s).handoff?.near;n++){
      const h=pedestrianPlan(s).handoff;assert(h?.hold,'contact is blocked, not preparing');s=await step({},1);await sleep(10);
    }
    let who=structuredClone(contact(s,pickup));
    if(contacts.length)assert.notEqual(key(who.id),key(contacts[0].person.id),'recipient reused the sender full lease');
    for(const view of ['third','overhead','eye']){
      const options=view==='eye'?aim(s,who):{};
      s=await shot(`pedestrian-${pickup?'sender':'recipient'}-${view}`,view,options);who=structuredClone(contact(s,pickup));
      assert(s.cycles?.ready&&s.cycles.error===null&&s.cycles.view?.extra_people>=1,'real contact CPU/render aggregate is not prepared after capture');
      // simple_riders is the actual combined simple stream, including extra
      // Crowd people; extra_people is not a second GPU allocation/cohort.
      assert(s.cycles.simple_people?.capacity>=s.cycles.view.simple_riders&&s.cycles.simple_people.capacity>=s.cycles.view.extra_people&&s.cycles.simple_people.visible>0,'actual simple-person aggregate capacity/submission unavailable');
      assert(s.capture_draw.simple_person_draws>0&&s.capture_draw.simple_person_instances>0,'genuine contact cohort was not drawn');
    }
    const clock=s.progress.clock,left=pedestrianPlan(s).left;
    s=await call({op:'interact'});assert.equal(s.progress.clock,clock,'ordinary E advanced clock');const witness=release(s,who,pickup);
    assert.equal(pedestrianPlan(s).step,stage,'E must exchange before the following ordinary tick completes the step');
    assert.equal(s.progress.money,before.money,'handoff paid before Source completion tick');
    const exchanged=s;s=await step({},1);m=mission(s);
    assert(Number.isFinite(left)&&left>0);ratios.push(Math.max(0,left-1/60)/limit);
    if(pickup){assert(m.state==='on'&&m.step===2);parcelState(s,true);}else{assert.equal(m.state,'idle');parcelState(s,false);}
    boundaries[pickup?'pickup':'delivery']={clock:s.progress.clock,point:[s.game.walker.x,s.game.walker.y],left_before:left,limit,release:witness};
    contacts.push({pickup,person:who,path,same_call_release:witness,exchange_sequence:exchanged.taxi_mission.runtime.sequence});
    mark(`pedestrian-${pickup?'sender':'recipient'}-ordinary-E`,s);
    if(pickup){s=await shot('pedestrian-parcel-back-third','third');parcelState(s,true);assert(s.capture_draw.carried_bag_draws>0&&s.capture_draw.carried_bag_instances===1,'actual parcel overlay picture not drawn');}
  }
  const reward=payout(s,before,plan,ratios);idleFootState(s);mark('pedestrian-courier-real-payout',s);
  for(const view of ['third','eye','overhead']){s=await shot(`pedestrian-courier-paid-${view}`,view);parcelState(s,false);assert.equal(s.capture_draw.carried_bag_instances,0,'completed parcel picture survived');}
  return{completed:true,recipe:'pedestrian',before,plan,proposal:{attempts:proposal.attempts,wait_steps:proposal.wait_steps},brief,contacts,boundaries,...reward,per_id_gpu_pixels_proved:false};
}
export async function selfTest(){
  // Execute the unmodified Source pedestrian plan branch, including its actual
  // one-line override and a returned distance above the RNG threshold range.
  const jobs=readFileSync(new URL('../src/jobs.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('jobs.ts',jobs,ts.ScriptTarget.Latest,true);
  const vars=ast.statements.filter(ts.isVariableStatement).flatMap(n=>[...n.declarationList.declarations]);
  const definitions=vars.find(n=>n.name.getText(ast)==='JOBS')?.initializer;
  assert(definitions&&ts.isArrayLiteralExpression(definitions));
  const courier=definitions.elements.find(n=>ts.isObjectLiteralExpression(n)&&n.properties.some(p=>ts.isPropertyAssignment(p)&&p.name.getText(ast)==='id'&&p.initializer.getText(ast)==="'courier'"));
  assert(courier);
  const constants=vars.filter(n=>['RATES','STREETS','tens'].includes(n.name.getText(ast))).map(n=>'const '+n.getText(ast)+';').join('\n');
  const source=readFileSync(new URL('../src/missions.ts',import.meta.url),'utf8'),steps=ts.createSourceFile('missions.ts',source,ts.ScriptTarget.Latest,true);
  const hand=steps.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='handParcel');assert(hand);
  const js=ts.transpileModule(constants+'\n'+hand.getText(steps)+'\nexport const actualCourier='+courier.getText(ast)+';',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const {actualCourier}=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
  const contactsInput={sender:{name:'source-input sender',x:20,y:0},recipient:{name:'source-input recipient',x:180,y:0},distance:160};
  const actual=actualCourier.plan({me:()=>({x:0,y:0}),courierWalk:()=>contactsInput},{});
  assert.equal(actual.brief.length,1);assert.equal(actual.steps.length,2);
  const p={recipe:'pedestrian',distance:160,from:contactsInput.sender,to:contactsInput.recipient,pay:actual.pay,bonus:actual.bonus,pickup_limit:actual.steps[0].limit,dropoff_limit:actual.steps[1].limit};
  const s={pause_menu:{scene_epoch:1},taxi_mission:{requested:true,available:true,ready:true,unavailable:null,runtime:{epoch:1,sequence:1,state:'offer',id:'courier',plan:p,cargo:null,awaiting_receipt:false,fault:null,last_error:null,progress:{done:0,courier_done:0,failed:0,earned:0}}}};
  assert.equal(pedestrianPlan(s).plan.distance,160);
  const fallback=structuredClone(s);fallback.taxi_mission.runtime.plan.recipe='classic';assert.throws(()=>pedestrianPlan(fallback),/genuine classic fallback/);
  const parcel={cycles:{carried_bag:{carried:null,parcel:true,back:PARCEL,interaction_ready:true}}};parcelState(parcel,true);
  assert.throws(()=>parcelState({...parcel,cycles:{carried_bag:{...parcel.cycles.carried_bag,carried:PARCEL}}},true));
  const idle={taxi_mission:{runtime:{handoff:null,handoff_owner:{reserved:false,pending:null}}},cycles:{carried_bag:{carried:null,parcel:false,back:null,interaction_ready:false}}};idleFootState(idle);assert.throws(()=>parcelState(idle,false));
  assert.throws(()=>idleFootState({...idle,taxi_mission:{runtime:{handoff:{person:null}}}}));
  for(const owner of [{reserved:true,pending:null},{reserved:false,pending:[true,[0,0]]},{reserved:false,pending:false}])assert.throws(()=>idleFootState({...idle,taxi_mission:{runtime:{handoff:null,handoff_owner:owner}}}));
  const who={id:{slot:4,generation:1},state:'flee',held:false,height:0,x:20,y:0,appearance:{group:1,person:1,choice:1,look:{hex:[0xdf921e,0x23272e,0xe3b99a,0x3a2618],sleeves:true}}};
  const frame={...structuredClone(s),game:{driving:false,boarding:{play:null},walker:{flight:null}},crowd:{state:{fault:null,poses:[who]}}};
  frame.taxi_mission.runtime={...frame.taxi_mission.runtime,state:'on',handoff:{pickup:true,person:who.id,target:[20,0],label:'Take parcel',near:true,exchanged:false,hold:null}};
  assert.equal(contact(frame,true),who);
  const exchanged=structuredClone(frame);exchanged.cycles=parcel.cycles;exchanged.taxi_mission.runtime.handoff={...exchanged.taxi_mission.runtime.handoff,person:null,near:false,exchanged:true,last_release:{person:who.id,state:'flee',time:0,look:who.appearance.look}};
  release(exchanged,who,true);
  for(const mutate of [x=>{x.crowd.state.poses=[];},x=>{x.taxi_mission.runtime.handoff.person=who.id;},x=>{x.taxi_mission.runtime.handoff.last_release.person={slot:4,generation:2};},x=>{x.taxi_mission.runtime.handoff.last_release.time=.1;}]){
    const invalid=structuredClone(exchanged);mutate(invalid);assert.throws(()=>release(invalid,who,true));
  }
}

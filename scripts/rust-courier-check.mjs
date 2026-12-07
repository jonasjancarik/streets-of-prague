// Classic driving Courier only: not Source's distinct handParcel footCourier.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {driveCourierLeg,originalHatch,selfTest as routeTest} from './rust-courier-route.mjs';
export const ORANGE='#f2a51a';
const finite=x=>Number.isFinite(x);
const normalized=x=>Math.max(-100,Math.min(100,Math.floor(x+.5)));
function ownedRuntime(s){
  const o=s.taxi_mission,m=o?.runtime;
  assert(o?.requested&&o.available,`classic mission owner unavailable: ${JSON.stringify(o)}`);
  assert.equal(typeof o.ready,'boolean','actual acceptance readiness absent');
  assert.equal(o.unavailable,null);assert(m&&['idle','offer','on'].includes(m.state));
  assert(Number.isSafeInteger(m.epoch)&&m.epoch>0&&Number.isSafeInteger(m.sequence)&&m.sequence>=0,'invalid actual mission owner/receipt identity');
  assert.equal(m.epoch,s.pause_menu.scene_epoch);assert.equal(m.fault,null);assert.equal(m.last_error,null);
  assert.equal(m.awaiting_receipt,false,'mission receipt not consumed');
  for(const n of ['done','courier_done','failed','earned'])assert(finite(m.progress?.[n]),`Source progress ${n} absent`);
  if(m.state!=='idle'){
    assert.equal(m.id,'courier','another Source job is not a classic Courier');
    for(const p of [m.plan?.from,m.plan?.to])assert(p&&typeof p.name==='string'&&p.name&&finite(p.x)&&finite(p.y));
    for(const n of ['pay','bonus','pickup_limit','dropoff_limit'])assert(finite(m.plan[n])&&m.plan[n]>0);
    assert.equal(m.cargo,null,'classic parcel was substituted with Taxi cargo');
  }
  return m;
}
export function mission(s){const m=ownedRuntime(s);assert(s.taxi_mission.ready,`classic mission consumers unavailable: ${JSON.stringify(s.taxi_mission)}`);return m;}
function checkedProjection(s,m){const p=s.taxi_mission.progress;
  for(const n of ['done','courier_done','failed','earned','taxis','couriers','pubs'])assert(finite(p?.[n]),`Source projection ${n} absent`);
  assert.equal(p.sequence,m.sequence);return p;}
export function projection(s){return checkedProjection(s,mission(s));}
export function assertPersisted(s,e){
  // A loaded idle owner already proves persistence before an ordinary first
  // tick initializes traffic. This is not permission to accept a new job.
  const m=ownedRuntime(s),p=checkedProjection(s,m);
  assert.equal(m.state,'idle');assert.equal(m.id,null);assert.equal(m.plan,null);assert.equal(m.cargo,null);
  assert.equal(m.dialog?.active,false);assert.equal(m.passenger?.reserved,false);
  for(const n of ['done','courier_done','failed','earned'])assert.equal(m.progress[n],e[n],`Courier runtime ${n} lost/replayed`);
  for(const n of ['done','courier_done','failed','earned','taxis','couriers','pubs'])assert.equal(p[n],e[n],`Courier projection ${n} lost/replayed`);
  assert.equal(s.progress.money,e.money);
}
export function assertSaved(s,e){assert.equal(s.money,e.money);assert.equal(s.jobs.done.courier,e.courier_done);assert.equal(s.jobs.done.taxi??0,e.done);assert.equal(s.jobs.failed,e.failed);assert.equal(s.jobs.earned,e.earned);for(const n of ['taxis','couriers','pubs'])assert.equal(s.rep[n]??0,e[n]);}
export function carry(s,expected){const b=s.cycles?.carried_bag;assert(b&&b.interaction_ready,'actual shared parcel owner not ready');assert.equal(b.carried,expected);assert.equal(b.parcel,false,'classic carry was substituted with footCourier parcel ownership');assert.equal(b.back,expected);return b;}
export function sourcePlan(plan){const d=Math.hypot(plan.from.x-plan.to.x,plan.from.y-plan.to.y),tens=x=>Math.round(x/10)*10;
  assert.equal(plan.pay,tens(90+d*1.3/1000*220));assert.equal(plan.bonus,tens(plan.pay*.5));}
export function payout(s,before,plan,ratios){
  const m=mission(s),p=projection(s);assert.equal(m.state,'idle');assert(m.note_left>0&&m.note_left<=6);carry(s,null);
  assert.equal(ratios.length,2);assert(ratios.every(x=>finite(x)&&x>=0&&x<=1));
  const paid=Math.round(plan.pay+plan.bonus*(ratios[0]+ratios[1])/2);
  const expected={...before.progress,courier_done:before.progress.courier_done+1,earned:before.progress.earned+paid,
    taxis:normalized(before.projection.taxis-2),couriers:normalized(before.projection.couriers+4),pubs:before.projection.pubs,money:before.money+paid};
  assertPersisted(s,expected);assert(p.dirty,'actual completion not marked for Source capture');return {paid,ratios,expected};
}
// This is an ordered mission-receipt identity, not a Source money/job counter.
// Live ticks and dialog actions advance it even when the saved progress is equal.
export function assertBriefingUnchanged(before,after){
 const a=structuredClone(before),b=structuredClone(after);
 for(const x of [a,b])assert(Number.isSafeInteger(x.projection.sequence)&&x.projection.sequence>=0,'invalid briefing receipt sequence');
 assert(b.projection.sequence>a.projection.sequence,'live briefing receipts did not advance in order');
 delete a.projection.sequence;delete b.projection.sequence;
 assert.deepEqual(b,a,'briefing artwork changed Source money/job counters or scene');
}
// Capture diagnostics only: black/nonfinite HDR is evidence, never normalized
// into a successful visible-world claim. The PNG is the separate final output.
function checkHdrSummary(s){
 assert(s.extent.length===2&&s.extent.every(n=>Number.isSafeInteger(n)&&n>0));assert.equal(s.pixels,s.extent[0]*s.extent[1]);
 for(const [key,max]of [['nonfinite_pixels',s.pixels],['nonfinite_channels',4*s.pixels],['negative_pixels',s.pixels]])assert(Number.isSafeInteger(s[key])&&s[key]>=0&&s[key]<=max);
 assert.equal(s.finite_min_max.length,4);for(const r of s.finite_min_max)if(r!==null)assert(r.length===2&&r.every(Number.isFinite)&&r[0]<=r[1]);
 assert.equal(s.first_nonfinite!==null,s.nonfinite_pixels>0);
 if(s.first_nonfinite){const b=s.first_nonfinite;assert(b.pixel.length===2&&b.pixel.every((n,i)=>Number.isSafeInteger(n)&&n>=0&&n<s.extent[i]));assert(b.half_bits.length===4&&b.half_bits.some(n=>(n&0x7c00)===0x7c00));for(let i=0;i<4;i++){const n=b.half_bits[i];assert(Number.isInteger(n)&&n>=0&&n<=65535);const finite=(n&0x7c00)!==0x7c00;assert.equal(b.finite[i],finite);if(finite)assert(Number.isFinite(b.rgba[i]));else assert.equal(b.rgba[i],null);}}
}
export function checkPrimaryHdrCapture(s){
 const h=s.capture_primary_hdr;assert(h,s.capture_primary_hdr_omission??'actual primary HDR capture absent');
 assert.equal(h.format,'Rgba16Float');assert(Number.isSafeInteger(h.source_generation)&&h.source_generation>=0);
 checkHdrSummary(h.primary);assert.deepEqual(h.primary.extent,h.world_extent);assert(Number.isSafeInteger(h.readback_bytes)&&h.readback_bytes>=h.primary.pixels*8);
 if(h.bloom){checkHdrSummary(h.bloom.bright);checkHdrSummary(h.bloom.completed_glow);assert(s.capture_draw.post_passes>0,'stale previous-frame bloom summary');}else assert.equal(s.capture_draw.post_passes,0,'actual current bloom scan missing');
 assert.equal(h.samples_per_pixel,s.capture_samples);assert.deepEqual(h.output_extent,s.size);
 assert(h.world_extent.length===2&&h.world_extent.every(n=>Number.isSafeInteger(n)&&n>0));assert.equal(h.samples.length,4);
 for(const row of h.samples){
  for(const[pixel,extent]of[[row.world_pixel,h.world_extent],[row.output_pixel,h.output_extent]])assert(pixel.length===2&&pixel.every((n,i)=>Number.isSafeInteger(n)&&n>=0&&n<extent[i]));
  assert.equal(row.half_bits.length,4);assert.equal(row.finite.length,4);assert.equal(row.rgba.length,4);
  for(let i=0;i<4;i++){const bits=row.half_bits[i];assert(Number.isSafeInteger(bits)&&bits>=0&&bits<=65535);const finite=(bits&0x7c00)!==0x7c00;assert.equal(row.finite[i],finite);if(finite)assert(Number.isFinite(row.rgba[i]));else assert.equal(row.rgba[i],null);}
 }
 return h;
}
function assertGlowSelection(s,on,readSetting){
 assert.equal(s.settings.graphics.view.glow,on,'accepted Graphics Glow');
 assert.equal(s.shared_lighting.post.state.tier_glow,on,'Glow did not reach actual post owner');
 assert.equal(s.shared_lighting.post.settings.glow,on);
 assert.equal(readSetting('graphics'),'custom','Source graphics selection not persisted');
 assert.equal(JSON.parse(readSetting('graphicsCustom')).post,on,'Source graphicsCustom.post not persisted');
}
export async function observeOriginalHdr({call,shot,readSetting}){
 let s=await call({op:'status'});const body=originalHatch(s),before={money:s.progress.money,progress:structuredClone(mission(s).progress)};
 assert.equal(s.shared_lighting.post.settings.glow,true,'comparison starts with actual Source Glow on');
 const views=[];
 async function capture(label,view,glow){
  const clock=s.progress.clock;s=await shot(label,view);assert.equal(originalHatch(s),body);assert.equal(mission(s).state,'idle');assert.deepEqual({money:s.progress.money,progress:mission(s).progress},before);
  assert(s.progress.clock>=clock,'ordinary capture steps reversed the clock');assert.equal(s.shared_lighting.post.settings.glow,glow);
  views.push({view,label,glow,clock_before:clock,clock:s.progress.clock,camera:s.camera,hdr:checkPrimaryHdrCapture(s)});
 }
 async function glow(on){
  s=await call({op:'status'});assert(!s.game.paused&&!s.settings.open);
  const held={clock:s.progress.clock,elapsed:s.game.elapsed,car:structuredClone(s.game.car)};
  async function command(op,action){s=await call({op,action});assert.deepEqual({clock:s.progress.clock,elapsed:s.game.elapsed,car:s.game.car},held,'ordinary paused Glow edit changed body/clock');assert.equal(originalHatch(s),body);return s;}
  await command('pause_menu','toggle');assert(s.game.paused&&s.pause_menu.state.open);
  for(let n=0;n<7&&s.pause_menu.state.selected!==5;n++)await command('pause_menu','down');assert.equal(s.pause_menu.state.selected,5);
  await command('pause_menu','activate');assert(s.settings.open&&s.game.paused&&s.settings.page==='Main');
  for(let n=0;n<7&&s.settings.selected!=='Graphics';n++)await command('settings','down');assert.equal(s.settings.selected,'Graphics');
  await command('settings','activate');assert.equal(s.settings.page,'Graphics');
  for(let n=0;n<6&&s.settings.selected!=='Glow';n++)await command('settings','down');assert.equal(s.settings.selected,'Glow');assert.equal(s.settings.graphics.view.glow,!on);assert.equal(s.settings.graphics.view.glow_fixed,false);
  const refusals=s.settings.graphics.refusals;await command('settings','activate');assert.equal(s.settings.graphics.refusals,refusals,s.settings.graphics.last_error??'Glow refused');assertGlowSelection(s,on,readSetting);
  await command('settings','back');assert.equal(s.settings.page,'Main');await command('settings','back');assert(!s.settings.open);await command('pause_menu','close');assert(!s.game.paused);
 }
 await capture('primary-original-hatch-eye','eye',true);
 await glow(false);await capture('primary-original-hatch-eye-glow-off','eye',false);
 await glow(true);await capture('primary-original-hatch-eye-glow-restored','eye',true);
 await capture('primary-original-hatch-third','third',true);
 return{completed:false,capture_completed:true,body,before,views,settings:{graphics:readSetting('graphics'),graphicsCustom:readSetting('graphicsCustom')},scope:'ordinary Original Hatch entry plus Eye Glow on/off/restored and TPV primary-HDR/final-PNG diagnosis only; no job, route, recovery or visual acceptance claim'};
}
export async function observeCourier({call,step,shot,mark,recordRoute,bagReview,walkingArrival,portraitReview,portraitOnly=false}){
  let s=await call({op:'status'}),m=mission(s);originalHatch(s);assert.equal(m.state,'idle');
  assert.equal(m.progress.courier_done,0,'first-time briefing requires genuine unmodified zero Courier progress');carry(s,null);
  const before={epoch:m.epoch,money:s.progress.money,progress:structuredClone(m.progress),projection:structuredClone(projection(s))};
  const command=async action=>{const r=await call({op:'mission',action});assert.equal(r.mission_consumed,true,`ordinary ${action} refused: ${JSON.stringify(r.error??r.taxi_mission)}`);return r;};
  s=await command('job');m=mission(s);assert.equal(m.state,'offer');sourcePlan(m.plan);const plan=structuredClone(m.plan);
  mark('courier-j-source-offer',s);await shot('courier-offer','third');
  s=await command('job');m=mission(s);assert(m.state==='on'&&m.step===0&&m.steps===3&&m.dialog.active&&m.dialog.line===1);
  const run=m.run;assert(run>0);
  for(let line=1;line<=2;line++){
    const clock=s.progress.clock,text=m.current_line?.text;assert(text);
    if(portraitReview)s=await portraitReview({line,run,text});
    s=await shot(`courier-brief-${line}`,'third');m=mission(s);
    assert(s.progress.clock>clock&&!s.game.paused&&m.dialog.active&&m.dialog.line===line&&m.current_line.text===text,'briefing did not preserve actual live world/dialog');
    s=await command('next');m=mission(s);
    if(line===1)assert(m.dialog.active&&m.dialog.line===2);
  }
  assert(!m.dialog.active);s=await step({},1);assert.equal(mission(s).step,1);
  if(portraitOnly){const after={epoch:mission(s).epoch,money:s.progress.money,progress:structuredClone(mission(s).progress),projection:structuredClone(projection(s))};assertBriefingUnchanged(before,after);return{completed:false,briefing_completed:true,run,before,after,scope:'native_mission_portrait_briefing_only'};}
  const ratios=[],boundaries={};
  const onStep=(a,b,count)=>{const x=mission(a),y=mission(b);
    const pickup=x.state==='on'&&x.step===1&&y.state==='on'&&y.step===2;
    const delivered=y.progress.courier_done===before.progress.courier_done+1&&x.progress.courier_done===before.progress.courier_done;
    if(!pickup&&!delivered)return;
    assert.equal(count,1,'observe actual goTo boundary with one fixed step');assert.equal(x.run,run);
    const p=pickup?plan.from:plan.to,limit=pickup?plan.pickup_limit:plan.dropoff_limit;
    const me=b.game.driving?b.game.car:b.game.walker;
    assert(Math.hypot(me.x-p.x,me.y-p.y)<=12&&(!b.game.driving||Math.hypot(b.game.car.vx,b.game.car.vy)<=1.2),'Source goTo completed outside actual conditions');
    assert(finite(x.left)&&x.left>0);ratios.push(Math.max(0,x.left-1/60)/limit);
    boundaries[pickup?'pickup':'delivery']={clock:b.progress.clock,actor:b.game.driving?'car':'walker',point:[me.x,me.y],left_before:x.left,limit,carried:structuredClone(b.cycles.carried_bag)};
    carry(b,pickup?ORANGE:null);
  };
  const ctx={call,step,mission,mark,recordRoute,onStep};
  const pickup=await driveCourierLeg(ctx,{stage:1,goal:[plan.from.x,plan.from.y]});
  s=await call({op:'status'});assert(boundaries.pickup);carry(s,ORANGE);mark('courier-real-orange-parcel',s);
  const bag=bagReview?await bagReview({carry,colour:ORANGE}):{performed:false,gap:'optional ordinary putdown/pickup not requested'};
  const delivery=await driveCourierLeg({...ctx,walkingArrival},{stage:2,goal:[plan.to.x,plan.to.y]});
  s=await call({op:'status'});assert(boundaries.delivery);const reward=payout(s,before,plan,ratios);
  mark('courier-real-payout',s);await shot('courier-delivered-third','third');await shot('courier-delivered-top','overhead');
  return {run,plan,before,pickup,bag,delivery,boundaries,...reward,completed:true,k_other_family_not_qualified:true};
}
export async function selfTest(){await routeTest();const plan={from:{x:0,y:0},to:{x:1000,y:0},pay:380,bonus:190};sourcePlan(plan);assert.throws(()=>sourcePlan({...plan,pay:390}));
  const before={money:100,progress:{done:2,courier_done:0,failed:1,earned:7},projection:{taxis:-99,couriers:99,pubs:3}};
  const expected={done:2,courier_done:1,failed:1,earned:482,taxis:-100,couriers:100,pubs:3};
  const s={game:{driving:true},pause_menu:{scene_epoch:1},progress:{money:575},cycles:{carried_bag:{carried:null,parcel:false,back:null,interaction_ready:true}},taxi_mission:{requested:true,available:true,ready:true,unavailable:null,progress:{...expected,sequence:4,dirty:true},runtime:{state:'idle',id:null,plan:null,cargo:null,dialog:{active:false},passenger:{reserved:false},epoch:1,sequence:4,fault:null,last_error:null,awaiting_receipt:false,note_left:6,progress:{done:2,courier_done:1,failed:1,earned:482}}}};
  const proof=payout(s,before,plan,[.5,.5]);assert.equal(proof.paid,475);assertSaved({money:575,jobs:{done:{taxi:2,courier:1},failed:1,earned:482},rep:{taxis:-100,couriers:100,pubs:3}},proof.expected);
  assert.throws(()=>payout(s,before,plan,[1,1]));assert.throws(()=>carry({...s,cycles:{carried_bag:{carried:ORANGE,parcel:true,back:null,interaction_ready:false}}},ORANGE));
  const loaded=structuredClone(s);loaded.taxi_mission.ready=false;loaded.pause_menu.scene_epoch=3;loaded.taxi_mission.runtime.epoch=3;
  loaded.taxi_mission.runtime.sequence=0;loaded.taxi_mission.progress.sequence=0;loaded.taxi_mission.progress.dirty=false;loaded.game.elapsed=0;loaded.progress.clock=126837;
  const unchanged=structuredClone(loaded);assertPersisted(loaded,proof.expected);assert.deepEqual(loaded,unchanged,'persistence check must not bootstrap a simulation tick');
  assert.throws(()=>mission(loaded),/consumers unavailable/);assert.throws(()=>projection(loaded),/consumers unavailable/);
  for(const mutate of [x=>{x.taxi_mission.available=false;},x=>{x.taxi_mission.runtime.epoch=2;},x=>{x.taxi_mission.progress.sequence=1;},
    x=>{x.taxi_mission.runtime.awaiting_receipt=true;},x=>{x.taxi_mission.runtime.fault='actual fault';},x=>{x.taxi_mission.runtime.progress.courier_done=2;},
    x=>{x.taxi_mission.progress.earned++;},x=>{x.progress.money++;},x=>{x.taxi_mission.runtime.passenger.reserved=true;}]){
    const invalid=structuredClone(loaded);mutate(invalid);assert.throws(()=>assertPersisted(invalid,proof.expected));
  }
  const briefing={epoch:1,money:100,progress:{courier_done:0,earned:0},projection:{courier_done:0,earned:0,couriers:0,sequence:222,dirty:false}};
  const advanced=structuredClone(briefing);advanced.projection.sequence=347;assertBriefingUnchanged(briefing,advanced);assert.equal(briefing.projection.sequence,222);
  for(const change of [s=>s.epoch++,s=>s.money--,s=>s.progress.courier_done++,s=>s.projection.earned++,s=>s.projection.couriers++,s=>s.projection.dirty=true,s=>s.projection.sequence=222,s=>s.projection.sequence=221,s=>s.projection.sequence=NaN]){
    const invalid=structuredClone(advanced);change(invalid);assert.throws(()=>assertBriefingUnchanged(briefing,invalid));
  }
  const hdr={format:'Rgba16Float',source_generation:1,samples_per_pixel:4,world_extent:[960,640],output_extent:[960,640],samples:Array.from({length:4},()=>({world_pixel:[480,80],output_pixel:[480,80],half_bits:[0x3c00,0,0x7c00,0x7e01],finite:[true,true,false,false],rgba:[1,0,null,null]}))};
  hdr.primary={extent:[960,640],pixels:960*640,nonfinite_pixels:0,nonfinite_channels:0,negative_pixels:0,finite_min_max:[[0,1],[0,1],[0,1],[1,1]],first_nonfinite:null};hdr.bloom=null;hdr.readback_bytes=960*640*8;
  const capture={capture_primary_hdr:hdr,capture_samples:4,size:[960,640],capture_draw:{post_passes:0}};checkPrimaryHdrCapture(capture);
  for(const change of [h=>h.primary.pixels--,h=>h.primary.nonfinite_pixels=1,h=>h.primary.finite_min_max[0]=[1,0],h=>h.readback_bytes=0]){const bad=structuredClone(capture);change(bad.capture_primary_hdr);assert.throws(()=>checkPrimaryHdrCapture(bad));}
  for(const on of [false,true]){const status={settings:{graphics:{view:{glow:on}}},shared_lighting:{post:{state:{tier_glow:on},settings:{glow:on}}}},read=name=>name==='graphics'?'custom':JSON.stringify({post:on});assertGlowSelection(status,on,read);assert.throws(()=>assertGlowSelection(status,!on,read));assert.throws(()=>assertGlowSelection(status,on,name=>name==='graphics'?'high':read(name)));assert.throws(()=>assertGlowSelection(status,on,name=>name==='graphicsCustom'?JSON.stringify({post:!on}):read(name)));}

  for(const change of [s=>s.capture_primary_hdr=null,s=>s.capture_primary_hdr.samples[0].rgba[2]=0,s=>s.capture_primary_hdr.samples[0].finite[2]=true,s=>s.capture_primary_hdr.samples[0].world_pixel[0]=960,s=>s.capture_primary_hdr.source_generation=-1]){const changed=structuredClone(capture);change(changed);assert.throws(()=>checkPrimaryHdrCapture(changed));}
  // Execute the unmodified Source classic step, including exact radius/speed
  // boundaries and its separate carry/end calls. No browser or game is started.
  const raw=readFileSync(new URL('../src/missions.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('missions.ts',raw,ts.ScriptTarget.Latest,true);
  const extracted=ast.statements.flatMap(n=>ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>['far','STILL'].includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):ts.isFunctionDeclaration(n)&&n.name?.text==='goTo'?[n.getText(ast)]:[]).join('\n');
  const js=ts.transpileModule(extracted+'\nexport {goTo};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const {goTo}=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
  let point={x:12,y:0},velocity=1.2;const calls=[],world={me:()=>point,car:()=>({speed:velocity}),carry:c=>calls.push(c)},step=goTo({x:0,y:0},{goal:'actual Source boundary',carry:ORANGE});
  assert.equal(step.tick({},world),true);assert.deepEqual(calls,[ORANGE]);
  point={x:12.0001,y:0};assert.equal(step.tick({},world),false);point={x:12,y:0};velocity=1.2001;assert.equal(step.tick({},world),false);
  step.end({},world);assert.deepEqual(calls,[ORANGE,null]);velocity=0;
  assert.equal(goTo({x:0,y:0},{goal:'actual Source delivery',carry:null}).tick({},world),true);assert.deepEqual(calls,[ORANGE,null,null]);
}

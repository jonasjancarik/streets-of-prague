import assert from 'node:assert/strict';
import {test} from 'node:test';
import {passenger,driver} from './rust-browser-bus-check.mjs';
import {BusUI} from '../rust/browser/bus.mjs';
import {readFileSync} from 'node:fs';
test('ordinary bus observer requires same passenger/full-ID/sole-step readback',()=>{
 const id={slot:4,generation:2},a={id,reference:'176',kind:'bus',x:1,y:2,h:0,speed:2,along:10,dwell:0,hired:true,external_motion:{owner:3,sequence:40}};
 const x={b:{active:true,runtime:{epoch:3,vehicle:id,captions:{capacity:64,reserved:[]},actors:[a]}},s:{game:{driving:false,boarding:{play:null},walker:{x:1,y:2}},streaming:{physics:{epoch:3,scene:{steps:40},r2:{nearby_four_wheel:[{id,class:'bus',readback:{owner:3,sequence:40,wheel_count:4,mass:12000}}],proxies:[]}}}}};
 assert.equal(passenger(x,id),a);
 assert.throws(()=>passenger(x,{slot:5,generation:2}));
 for(const change of [y=>y.b.runtime.actors[0].hired=false,y=>y.s.game.walker.x++,y=>y.s.streaming.physics.r2.nearby_four_wheel[0].readback.sequence--,y=>y.s.streaming.physics.r2.proxies.push({key:{Car:id}})]){const y=structuredClone(x);change(y);assert.throws(()=>passenger(y,id));}
});
test('ordinary F/X keyboard and controller share the same touch action with actual ride/driver guards',()=>{
 const calls=[],ui=Object.create(BusUI.prototype);
 Object.assign(ui,{state:{active:true,driven:null},allowed:()=>true,get:()=>({bus_input:(...a)=>{calls.push(a);return true;}}),render(){},failure:error=>{throw error;}});
 assert(ui.key('KeyF'));assert.deepEqual(calls.pop(),['takeover',false]);
 assert(ui.key('KeyF',true));assert.deepEqual(calls.pop(),['takeover',true]);
 assert(!ui.key('KeyX'));assert.equal(calls.length,0);
 ui.state={active:false,driven:{slot:4,generation:2}};
 assert(!ui.key('KeyF'));assert(ui.key('KeyX'));assert.deepEqual(calls.pop(),['doors',false]);
 assert(ui.action('doors'));assert.deepEqual(calls.pop(),['doors',false]);
 ui.allowed=()=>false;assert(!ui.key('KeyX'));assert(!ui.action('doors'));assert.equal(calls.length,0);
});
test('F observer rejects split Run/controller, lost return slot and stale sole-step readback',()=>{
 const id={slot:4,generation:2};
 const x={b:{active:false,runtime:{actors:[]}},s:{streaming:{physics:{epoch:3,scene:{steps:40},owned:{id,controlled:id,live:true,return_reserved:true},r2:{owned_four_wheel:{id,class:'bus',body_handle:7,readback:{motion:{owner:3,sequence:40,wheel_count:4}}},proxies:[]}}}}};
 assert.equal(driver(x,id).body_handle,7);
 for(const change of [y=>y.b.runtime.actors.push({id}),y=>y.s.streaming.physics.owned.return_reserved=false,y=>y.s.streaming.physics.r2.owned_four_wheel.readback.motion.sequence--,y=>y.s.streaming.physics.r2.proxies.push({key:{Car:id}})]){const y=structuredClone(x);change(y);assert.throws(()=>driver(y,id));}
});
test('cold caption scheduling precedes the fresh picture Flight and publication waits for the real Queue callback',()=>{
 const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const buses=source('rust/crates/sop-web/src/source/buses.rs');
 const job=buses.slice(buses.indexOf('pub(super) fn bus_job'),buses.indexOf('pub(crate) fn upload_bus_captions'));
 assert(job.includes('.caption_work(')&&job.indexOf('.caption_work(')<job.indexOf('self.actor_frame.as_ref()'),'immutable CPU decode was gated by every fresh RAF Flight');
 const upload=buses.slice(buses.indexOf('pub(crate) fn upload_bus_captions'),buses.indexOf('pub(super) fn finish_bus'));
 assert(!upload.includes('.pictures_ready('),'zero adopted buses vacuously satisfy pictures_ready while pending153 still needs upload');
 const ordered=(text,steps)=>{let from=-1;for(const step of steps){const at=text.indexOf(step,from+1);assert(at>from,`missing/late ${step}`);from=at;}};
 ordered(upload,['self.actor_frame_ready()','.has_uploads(','Flight::new(','upload_turn(','Flight::submit(']);
 const captions=source('rust/crates/sop-native/src/native_bus_captions.rs');
 const eligibility=captions.slice(captions.indexOf('    fn has_uploads('),captions.indexOf('    pub fn needs_work('));
 assert(eligibility.includes('s.key.strong_count()>0')&&eligibility.includes('s.ready.as_ref().is_some_and(')&&eligibility.includes('!ready(slot,set.route)'),'caption eligibility must retain live lease/decoded/current route readiness, independent of adopted rows');
 const host=source('rust/crates/sop-web/src/host.rs'),start=host.indexOf('    fn frame_batch('),frame=host.slice(start,host.indexOf('    fn advance(',start));
 ordered(frame,['poll_device_loss()','upload_bus_captions(','actor_frame_ready()','begin_actor_frame()','self.advance(','submit_actor_frame(']);
 const actor=source('rust/crates/sop-web/src/source/actor.rs');
 assert.match(actor,/queue\.on_submitted_work_done\(move\|\|receipt\.done\.store\(true,Ordering::Release\)\)/,'only actual Queue completion releases the frame');
 const native=source('rust/crates/sop-native/src/native_buses.rs');
 const constructor=native.slice(native.indexOf('    fn constructor_ready_core_native('));
 assert(constructor.includes('self.pool.ready(')&&constructor.indexOf('self.pool.ready(')<constructor.indexOf('self.source_support('),'initial constructor must still require the authenticated uploaded caption');
});

test('real host admits held support after Queue ACK before another Flight and rechecks the credit hold',async()=>{
 const host=readFileSync(new URL('../rust/browser/host.mjs',import.meta.url),'utf8');
 const service=host.slice(host.indexOf('async function serviceWorld(){'),host.indexOf('// Gate new jobs separately'));
 const prepare=host.slice(host.indexOf('function prepareWorldFrame(){'),host.indexOf('function advance(dt,'));
 const ready=host.split(/\r?\n/).find(line=>line.includes('const ready=async()=>{'));
 assert(ready,'actual scripted readiness callback');
 const advance=host.slice(host.indexOf('function advance(dt,'),host.indexOf('// Source map and directions'));
 assert(advance.indexOf('prepareWorldFrame();')<advance.indexOf('game.frame('));
 assert(advance.includes('void serviceWorld();'),'new demand still receives the post-frame pump');
 let queueDone=false,sceneFunded=true,pending=true,resolveWorker,jobs=0,published=0;
 const events=[];
 const game={
  actor_queue_ready(){events.push('poll');return queueDone&&sceneFunded;},
  source_job(){
   if(!pending)return null;
   assert(queueDone&&sceneFunded,'admission must see the real old Flight ACK');
   pending=false;jobs++;sceneFunded=false;events.push('lend');
   return {async run(){await new Promise(r=>resolveWorker=r);events.push('world');sceneFunded=true;events.push('restore');return 'same completed SupportWorld';}};
  },
  source_finish(result){assert.equal(result,'same completed SupportWorld');assert(sceneFunded,'full Scene restores before publication');published++;events.push('publish');},
 };
 // Execute the actual production host functions, not a second scheduling model.
 const actual=Function('game',`let sourceWorld=true,worldBusy=false,sourceDraining=false,recovering=false,xrPreparing=false,contextLost=false,stopped=false,sizing=false;const fail=e=>{throw e;};${service}\n${prepare}\n${ready}\nreturn {prepareWorldFrame,ready,drain:()=>sourceDraining=true};`)(game);
 actual.prepareWorldFrame();assert.equal(jobs,0,'unacknowledged Queue cannot admit/borrow');
 queueDone=true;actual.prepareWorldFrame();assert.equal(jobs,1);assert(!game.actor_queue_ready(),'ordinary RAF must hold before creating a fresh Flight');
 let returned=false;const waiting=actual.ready().then(()=>{returned=true;events.push('frame-ready');});
 await new Promise(r=>setTimeout(r,1));assert(!returned,'scripted ready must not return from its pre-admission ACK snapshot');
 resolveWorker();await waiting;
 assert.equal(jobs,1);assert.equal(published,1);assert(events.indexOf('restore')<events.indexOf('publish'));assert(events.indexOf('publish')<events.indexOf('frame-ready'));
 actual.drain();pending=true;actual.prepareWorldFrame();assert.equal(jobs,1,'cancellation/draining keeps the existing pump gate');
});

test('withdrawn optional page keeps its exact CPU ticket and prepaid GPU owner through Queue ACK',()=>{
 const source=readFileSync(new URL('../rust/crates/sop-web/src/source.rs',import.meta.url),'utf8');
 const from=source.indexOf('        // Reconcile may retain the CPU/Scene owner'),to=source.indexOf('        Ok(())',from),withdraw=source.slice(from,to);
 assert(withdraw.includes('!r.gpu_requested()&&r.gpu_bytes!=0'));
 const ordered=(text,steps)=>{let from=-1;for(const step of steps){const at=text.indexOf(step,from+1);assert(at>from,`missing/late ${step}`);from=at;}};
 ordered(withdraw,['page.ticket==ticket','u.unacked<=u.window','renderer.retire_tile(ticket)','self.cache.retire_render(ticket)?','self.upload=None','self.gpu_wait=None','self.hold_queue_credit(credit,renderer)?']);
 assert(!withdraw.includes('reserve_gpu('),'retirement transfers the existing loan instead of refunding/re-reserving');
 const hold=source.slice(source.indexOf('    fn hold_queue_credit('),source.indexOf('    /// An optional page'));
 ordered(hold,['owns_temporary_gpu(&copies)','queue.submit([])','on_submitted_work_done','prior.loan.prepare_transfer(&mut copies, total)?.publish()','self.queue_hold = Some(']);
});

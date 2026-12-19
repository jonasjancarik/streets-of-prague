import test from 'node:test';
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {tramObservations,tramSample,tramReloadSample} from './tram-observations.mjs';
import {restoredProof} from './tram-checkpoint.mjs';
import {journeyStages} from './preflight.mjs';

const route={line:0,stops:['A','B','C','D','E']};
function fixture(){
  const rows=[],tape=[],base={};
  let served=0,at=null,role=0,active=false;
  function status(doors=false) {
    const t=tape.length,done=served===5;
    return {game:{driving:false},progress:{money:10000+(done?450:0),clock:100+t/60},
      pause_menu:{scene_epoch:1},save:{busy:false,completed:0},restoring:false,ground_ready:true,
      taxi:{state:'Off'},random_streams:{session:{seed:11,state:11,draws:0}},
      trams:{boardable:role?null:71,time:{world_steps:t,real_frames:t,pending:null},runtime:{
        vehicle:role?71:null,epoch:1,driving:role===2,takeovers:Number(role===2),fault:null,
        manual:role===2?{track_nodes:10,options:[]}:null,actors:[{id:71,kind:'t15',line:0,rider:role>0}],
        lines:[{ref:'9',from:'A',to:'E',halts:5}],passengers:{at,doors,on:2,off:3,pending:false,open_capacity_wait:null}}},
      taxi_mission:{ready:true,progress:{taxis:0,couriers:0,pubs:0},runtime:{
        id:active?'tram':null,state:done?'offer':active?'on':'idle',tram_vehicle:active?71:null,
        fault:null,pay:done?0:served*90,run:active&&!done?1:null,
        tram_shift:active?{served:done?0:served,open:doors}:null,
        progress:{earned:done?450:0,done:0,failed:0,tram_done:Number(done)}}}};
  }
  function record(cmd,s=status(),key){
    rows.push({cmd,s,key});
    return s;
  }
  function step(key,doors=false,throttle=0){
    tape.push([{throttle},0,11]);
    return record({op:'step',dt:1/60,count:1,input:{throttle}},
      {...status(doors),batch:{completed:1,requested:1,reason:'complete'}},key);
  }
  step('waiting');step('boardable');
  record({op:'interact'});role=1;step('passenger');
  role=2;base.driver=record({op:'tram',key:'takeover'});
  step('manual');record({op:'mission',action:'job'});
  active=true;base.active=record({op:'mission',action:'job'});
  for(const [i,name] of route.stops.entries()){
    at=name;
    if(i)step('approach-'+i,false,1);
    record({op:'tram',key:'doors'},status(),'doors-'+(i+1));
    step('open-'+(i+1),true);step('still-open-'+(i+1),true);
    served++;step('stop-'+served);
  }
  record({op:'save',slot:'hand:2'},{slot:'hand:2'});
  base.saved=record({op:'status'},{...status(),save:{busy:false,completed:1,last_slot:'hand:2'}});
  record({op:'pause_menu',action:'activate'});
  record({op:'saved_games',action:'activate'});
  record({op:'status'},{...status(),saved_games:{state:{selected_slot:'hand:2',confirming:true}}},'confirming');
  record({op:'saved_games',action:'activate'});
  const reload=structuredClone(base.saved);
  reload.pause_menu.scene_epoch=2;
  Object.assign(reload.trams.runtime,{epoch:2,driving:false,manual:null,vehicle:null});
  reload.taxi_mission.runtime.tram_shift=null;
  base.reloaded=record({op:'status'},reload);
  return {rows,base,tape};
}

function collect(change=()=>{}){
  const {rows,base,tape}=fixture(),observer=tramObservations(),commands=[];
  change(rows,k=>rows.find(x=>x.key===k));
  const evidence=Object.fromEntries(Object.entries(base).map(([k,v])=>['bench-'+k,v]));
  for(const {cmd,s} of rows){
    if(cmd.op!=='status') commands.push({cmd,tick:s.trams?.time.world_steps,frames:s.trams?.time.real_frames,
      epoch:s.pause_menu?.scene_epoch,completed:s.batch?.completed});
    const result=observer.record(cmd,s);
    if(!result) continue;
    const name='bench-'+result.name;
    assert(!Object.hasOwn(evidence,name));
    evidence[name]=result.state;
  }
  return {evidence,report:observer.report(),validate:role=>
    journeyStages(k=>evidence[k],role,'tram',route,tape,commands,1)};
}

test('both adapters verify the exact returned steps, including five opens and paid closures',()=>{
  const {report,validate,evidence}=collect();
  assert.equal(report.issue,null);
  assert.deepEqual(report.missing,[]);
  assert.equal(report.observed.length,13);
  assert.equal(evidence['bench-boardable'].trams.time.world_steps,2);
  assert.equal(evidence['bench-open-1'].trams.time.world_steps,5);
  for(const role of ['original','pilot']){
    const journey=validate(role);
    assert.deepEqual(journey.stops.map(x=>x.trams.runtime.passengers.at),route.stops);
    assert.equal(journey.reloaded.progress.money,10450);
  }
});

test('missing, duplicate, stale and detached waves cannot be filled by later replies',()=>{
  for(const change of [
    (rows,get)=>rows.splice(rows.indexOf(get('open-2')),2),
    (rows,get)=>rows.splice(rows.indexOf(get('stop-2')),1),
    (rows,get)=>rows.splice(rows.indexOf(get('doors-2')),0,get('doors-2')),
    (rows,get)=>get('open-3').s.trams.runtime.passengers.at='B',
    (rows,get)=>get('stop-3').s.trams.runtime.passengers.at='D',
    (rows,get)=>get('stop-3').s.taxi_mission.runtime.pay++,
    (rows,get)=>get('boardable').s.trams.time.pending={},
    (rows,get)=>get('passenger').s.batch.completed=0,
    (rows,get)=>get('passenger').s.batch.completed=-1,
    (rows,get)=>get('still-open-4').s.taxi_mission.runtime.run++,
    (rows,get)=>get('stop-4').s.pause_menu.scene_epoch++,
    (rows,get)=>get('stop-5').s.progress.money--,
    (rows,get)=>get('confirming').s.saved_games.state.selected_slot='auto',
    (rows,get)=>rows.splice(rows.indexOf(get('confirming')),1)
  ]){
    const {report,validate}=collect(change);
    assert(report.issue&&report.missing.length,JSON.stringify(report));
    assert.throws(()=>validate('pilot'));
  }
});

test('zero-completion holds and repeated statuses cannot open a wave',()=>{
  const {report,evidence}=collect((rows,get)=>{
    const original=get('open-4'),held=structuredClone(original);
    held.s.batch.completed=0;
    rows.splice(rows.indexOf(original),0,held,{cmd:{op:'status'},s:original.s});
    original.s.marker='actual step';
  });
  assert.equal(report.issue,null);
  assert.equal(evidence['bench-open-4'].marker,'actual step');
});

test('R1209A retained boarding steps survive but closed snapshots cannot reconstruct a wave',
  {skip:!process.env.SOP_R1209A},()=>{
    const root=join(process.env.SOP_R1209A,'tramreloadcontrol-1797666841587');
    const read=n=>JSON.parse(readFileSync(join(root,n+'.json'),'utf8'));
    const rows=readFileSync(join(root,'actual-commands.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
    const observer=tramObservations(),i=rows.findIndex(x=>x.cmd.op==='interact'),
      j=rows.findIndex(x=>x.cmd.key==='takeover');
    const waiting=read('trial/1-arrival'),passenger=read('trial/2-before-takeover');
    observer.record(rows[i-1].cmd,waiting);
    // Only the epoch and counters of the interact reply survived on the command tape.
    const {epoch,tick,frames}=rows[i];
    const sample=observer.record(rows[i].cmd,{pause_menu:{scene_epoch:epoch},
      trams:{time:{world_steps:tick,real_frames:frames}}});
    assert.equal(sample.name,'boardable');
    assert.equal(sample.state,waiting);
    observer.record(rows[j-1].cmd,passenger);
    const second=observer.record(rows[j].cmd,read('bench-driver'));
    assert.equal(second.name,'passenger');
    assert.equal(second.state,passenger);
    assert.equal(read('doors-8731').trams.runtime.passengers.doors,false);
    const active=read('bench-active'),closed=read('trial/5-tram-shift-stop-1');
    observer.record(rows.findLast(x=>x.cmd.op==='mission'&&x.tick===active.trams.time.world_steps).cmd,active);
    observer.record(rows.find(x=>x.completed===1&&x.tick===closed.trams.time.world_steps).cmd,closed);
    const report=observer.report();
    assert.match(report.issue.reason,/unobserved door/);
    assert.equal(report.missing.length,11);
    assert.equal(report.missing[0],'open-1');
  });

test('confirmation on activation is retained once even with later status samples',()=>{
  const {report,evidence,validate}=collect((rows,get)=>{
    const sample=get('confirming');
    rows[rows.indexOf(sample)-1].s={...sample.s,source:'activation'};
  });
  assert.equal(report.issue,null);
  assert.equal(evidence['bench-confirming'].source,'activation');
  validate('original');
});

test('manual doors cannot silently switch stops or consume contradictory held steps',()=>{
  for(const mutate of [
    get=>get('doors-4').s.trams.runtime.passengers.at='elsewhere',
    get=>get('doors-5').s.taxi_mission.runtime.run++,
    get=>get('open-4').s.batch.reason='preparing',
    get=>get('still-open-4').s.trams.runtime.epoch++,
    get=>get('stop-5').s.batch.requested=2,
    get=>get('doors-4').s.pointer_ui={focused:false},
  ]){
    const x=collect((rows,get)=>mutate(get));
    assert(x.report.issue,String(mutate));
    assert.throws(()=>x.validate('pilot'));
  }
});

test('both roles reject observed focus loss and premature synchronized reload despite equal payout',()=>{
  for(const mutate of [
    p=>p['bench-open-4'].pointer_ui={focused:false},
    p=>p['bench-stop-5'].replay_checkpoint={epoch:1,input_owner:'unfocused'},
    p=>p['bench-reloaded'].replay_startup={published:6,ready:false,target:1024,workers_busy:true},
    p=>p['bench-reloaded'].replay_startup={published:1024,ready:false,target:1024,workers_busy:false},
    p=>p['bench-reloaded'].taxi_mission.runtime.epoch=1,
    p=>p['bench-reloaded'].pointer_ui={focused:false}
  ]){
    const x=collect();
    mutate(x.evidence);
    for(const role of ['original','pilot'])assert.throws(()=>x.validate(role),undefined,String(mutate));
  }
});

test('synchronized reload needs a fresh ready gate and permits the paused confirmation owner',()=>{
  const {validate,evidence:p}=collect();
  function observed(s,epoch,input_owner){
    s.pointer_ui={focused:true};
    s.replay_checkpoint={epoch,input_owner,pending_input:false,start_synchronized:true};
  }
  observed(p['bench-saved'],1,'scripted');
  observed(p['bench-confirming'],1,'pause');
  p['bench-confirming'].game.paused=true;
  const r=p['bench-reloaded'];
  observed(r,2,'scripted');
  assert.throws(()=>validate('pilot'),/premature synchronized/);
  r.replay_startup={target:1024,published:1024,ready:true,workers_busy:false};
  validate('pilot');
  r.replay_startup.published=6;
  assert.throws(()=>validate('pilot'),/premature synchronized/);
});

test('R1209A fourth and fifth stayed unfocused through payout and early epoch-two capture',
  {skip:!process.env.SOP_R1209A},()=>{
    const root=join(process.env.SOP_R1209A,'tramreloadcontrol-1797666841587');
    const read=n=>JSON.parse(readFileSync(join(root,n+'.json'),'utf8'));
    const saved=read('bench-saved'),reloaded=read('bench-reloaded');
    for(const n of ['trial/8-before-fourth-doors','trial/9-tram-shift-stop-4',
      'trial/10-before-fifth-doors','trial/11-tram-shift-stop-5']){
      const s=read(n);
      assert.equal(s.replay_checkpoint.input_owner,'unfocused');
      assert.throws(()=>tramSample(s),/unfocused/);
    }
    assert.equal(saved.progress.money-read('bench-active').progress.money,480);
    assert.equal(reloaded.progress.money,saved.progress.money);
    assert.equal(reloaded.replay_startup.published,6);
    assert.equal(reloaded.replay_startup.ready,false);
    assert.throws(()=>tramReloadSample(saved,reloaded),/unfocused/);
    const last=read('last');
    assert.equal(last.replay_startup.published,1024);
    assert.equal(last.replay_startup.ready,false);
    assert.throws(()=>tramReloadSample(saved,last),/unfocused/);
  });

// Synthetic response sequence. No live marker is substituted for a missing
// monitor response. Both epochs retain the same external clock.
function synchronized(change=()=>{}){
  const {rows,base:{saved,reloaded:r}}=fixture();
  const t=saved.trams.time.world_steps,tile={tile:[1,2],generation:2};
  for(const [s,epoch] of [[saved,1],[r,2]]){
    s.physics={epoch,scene:{epoch,steps:epoch===1?t:0,static_colliders:3,chunks:1,shape_reservation_bytes:64,fault:false}};
    s.trams.epoch=s.taxi_mission.runtime.epoch=epoch;
    s.trams.time.world_time=t/60;
    s.pointer_ui={focused:true,pressed:false,panel:'none'};
    s.replay_checkpoint={version:1,epoch,world_steps:t,real_frames:t,start_synchronized:true,
      input_owner:'scripted',pending_input:false,session_draws:epoch-1,draw_order_sha256:String(epoch).repeat(64)};
    s.random_streams.transit={fare_draws:0,last_fare_draw:null,line_waits:0};
    s.random_streams.place_entropy='123';
  }
  r.random_streams.session={seed:11,state:184877,draws:1};
  r.replay_startup={target:5,published:5,ready:true,workers_busy:false};
  r.trams.runtime.pictures={published:5,missing:null};
  r.trams.runtime.world_steps=r.trams.runtime.real_frames=r.trams.time.fixed_remainder_s=0;
  r.trams.hold=null;
  r.presentation_frame_ready=true;
  r.start_screen={open:false};
  r.game.paused=false;
  r.gamepad={using:false,controls:{},error:null,event_backpressure:false};
  Object.assign(r.physics,{r2:null,r2_ready:true,r2_requested:true,ready:true,world_ready:true,
    error:null,preparing:false,held_source_prefix:false,r2_consumer_wait:null,required:[[1,2]],installed:[tile],
    pending_conversion_pin_bytes:0,pending_cook_construction_reservation_bytes:0,
    pending_prior_scene_reservation_bytes:0,pending_source_pin_bytes:0,io:{upgrade:{pending:null,preparing:false}}});
  r.streaming={pending_jobs:0,required_missing:0,failed:0,cpu_bytes:10,gpu_bytes:11,external_gpu_bytes:2};
  r.navigation={world_tiles:1,city_deferred_world_releases:0,city_deferred_metadata:false,
    metadata:{ready:true,pending_jobs:0,pending:null,errors:[],epoch:2,wanted:[[1,2]],ready_tiles:[[1,2]]},
    pending_tiles:0,failed_tiles:0,errors:[],city_hold:null,revision:1,tiles:[tile],ready_tiles:1};
  const early=structuredClone(r);
  early.replay_startup={target:5,published:1,ready:false,workers_busy:true};
  early.trams.runtime.pictures.published=1;
  early.replay_checkpoint.start_synchronized=false;
  const status=s=>({cmd:{op:'status'},s});
  rows.splice(-1,0,status(early),status(early));
  change({rows,early,r,saved});
  const observer=tramObservations({reloadTarget:5});
  const events=rows.map(({cmd,s})=>observer.record(cmd,s)).filter(Boolean);
  return {events,r,report:observer.report()};
}

test('first full openings and first ready status survive holds and repeated observations',()=>{
  const {events,r,report}=synchronized(({rows,r})=>{
    const i=rows.findIndex(x=>x.key==='open-4'),held=structuredClone(rows[i]);
    held.s.batch.completed=0;
    held.s.trams.time.pending={completed:0,steps:1};
    rows.splice(i,0,held);
    rows[i+1].s.firstFull=true;
    rows.push({cmd:{op:'status'},s:structuredClone(r)});
  });
  assert.equal(report.issue,null,JSON.stringify(report));
  assert.deepEqual(report.missing,[]);
  assert.equal(events.filter(x=>x.name.startsWith('open-')).length,5);
  assert.equal(events.find(x=>x.name==='open-4').state.firstFull,true);
  assert.equal(events.length,15);
  assert.equal(events.at(-1).state,r);
});

test('early, contradictory or missing reload and incomplete opening cannot earn synchronized evidence',()=>{
  for(const mutate of [
    ({rows})=>rows.pop(),
    ({rows})=>rows.find(x=>x.key==='open-4').s.trams.runtime.actors[0].line++,
    ({rows})=>rows.find(x=>x.key==='open-5').s.trams.runtime.manual=null,
    ({saved})=>saved.save.completed=0,
    ({early})=>early.replay_checkpoint.start_synchronized=true,
    ({early})=>early.replay_startup.target++,
    ({r})=>r.replay_startup.published=0,
    ({r})=>r.replay_startup.workers_busy=true,
    ({r})=>r.pause_menu.scene_epoch++,
    ({r})=>r.physics.preparing=true,
    ({r})=>r.progress.money--,
    ({r})=>r.pointer_ui.focused=false
  ]){
    const {events,report}=synchronized(mutate);
    assert(report.missing.includes('reloaded'),String(mutate));
    assert(!events.some(x=>x.name==='reloaded'));
  }
});

test('R1194A monitor stopped early while the wrapper retained a separate ready reply',
  {skip:!process.env.SOP_R1194A},()=>{
    for(const dir of ['tramreloadcontrol-1797640352491','tramreloadreplay-1797642130989']){
      const root=join(process.env.SOP_R1194A,dir);
      const read=name=>JSON.parse(readFileSync(join(root,name+'.json'),'utf8'));
      const saved=read('bench-saved'),early=read('bench-reloaded'),ready=read('reload-boundary');
      assert.throws(()=>tramReloadSample(saved,early),/premature/);
      assert.equal(restoredProof(saved,ready,1024).publication.ready,true);
      assert.equal(existsSync(join(root,'bench-open-4.json')),false);
      assert.equal(existsSync(join(root,'bench-open-5.json')),false);
    }
  });

test('the first paid closure stays distinct from a later neutral end of the door batch',()=>{
  function tail({rows},change=()=>{}){
    const i=rows.findIndex(x=>x.cmd.op==='save'),last=rows[i-1];
    const steps=Array.from({length:17},(_,j)=>{
      const x=structuredClone(last);
      x.cmd.input={};
      x.s.trams.time.world_steps+=j+1;
      x.s.trams.time.real_frames+=j+1;
      x.s.progress.clock+=(j+1)/60;
      return x;
    });
    for(const x of new Set(rows.slice(i).map(x=>x.s))){
      if(!x.trams)continue;
      x.trams.time.world_steps+=17;
      x.trams.time.real_frames+=17;
      x.progress.clock+=17/60;
      if(x.replay_checkpoint){
        x.replay_checkpoint.world_steps+=17;
        x.replay_checkpoint.real_frames+=17;
        if(x.pause_menu.scene_epoch===1)x.physics.scene.steps+=17;
      }
    }
    change(steps[8]);
    rows.splice(i,0,...steps);
  }
  const {events,report}=synchronized(tail);
  assert.equal(report.issue,null,JSON.stringify(report));
  const tick=name=>events.find(x=>x.name===name).state.trams.time.world_steps;
  assert.equal(tick('stop-5')-tick('closed-5'),17);
  assert.equal(tick('reloaded'),tick('stop-5'));
  for(const mutate of [x=>x.s.progress.money++,x=>x.cmd.input.throttle=1,
    x=>x.s.trams.time.world_steps++,x=>x.s.trams.runtime.passengers.at='other']){
    assert(synchronized(x=>tail(x,mutate)).report.issue);
  }
});

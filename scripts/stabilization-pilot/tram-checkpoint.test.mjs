import {sourceActions} from './trace.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,basename} from 'node:path';
import {map,source,version,boundary} from './oracle.mjs';
import {traceVersion} from './trace.mjs';
import {compareTram,diagnoseTram,restoredProof,tramProof,verifyOrder,preDoor} from './tram-checkpoint.mjs';

// Tiny synthetic control and replay for verifier tests only.
function fixture() {
  const tile={tile:[1,2],generation:2};
  return {
    physics:{epoch:1,r2:null,r2_ready:true,r2_requested:true,ready:true,world_ready:true,
      error:null,preparing:false,held_source_prefix:false,r2_consumer_wait:null,
      pending_conversion_pin_bytes:0,pending_cook_construction_reservation_bytes:0,
      pending_prior_scene_reservation_bytes:0,pending_source_pin_bytes:0,io:{upgrade:{pending:null,preparing:false}},
      scene:{epoch:1,static_colliders:3,chunks:1,steps:0,shape_reservation_bytes:64,fault:false},
      required:[[1,2]],installed:[structuredClone(tile)]},
    pause_menu:{scene_epoch:1},ground_ready:true,start_screen:{open:false},restoring:false,save:{busy:false},
    progress:{clock:133200},taxi:{state:'Off',agent:null},taxi_mission:{runtime:{id:null}},
    game:{driving:false,boarding:{play:null},walker:{x:0,y:0},paused:false},
    pointer_ui:{focused:true,pressed:false,panel:'none'},
    gamepad:{using:false,connected:null,controls:{throttle:0},error:null,event_backpressure:false},
    traffic:{poses:[{id:1}],state:{}},crowd:{state:{poses:[]}},buses:{runtime:{}},
    police:{runtime:{}},fire:{runtime:{}},satnav:{},
    navigation:{world_tiles:1,city_deferred_world_releases:0,city_deferred_metadata:false,
      metadata:{ready:true,pending_jobs:0,pending:null,errors:[],epoch:1,wanted:[[1,2]],ready_tiles:[[1,2]]},
      pending_tiles:0,failed_tiles:0,errors:[],city_hold:null,revision:1,tiles:[tile],ready_tiles:1},
    streaming:{pending_jobs:0,required_missing:0,failed:0,cpu_bytes:10,gpu_bytes:11,external_gpu_bytes:2},
    trams:{epoch:1,hold:null,runtime:{actors:[],pictures:{published:2,missing:null}},
      time:{world_steps:0,real_frames:0,pending:null,world_time:0,fixed_remainder_s:0}},
    random_streams:{session:{seed:11,draws:0,state:11},place_entropy:'123',
      transit:{fare_draws:0,last_fare_draw:null,line_waits:0}},
    replay_startup:{target:2,published:2,workers_busy:false,ready:true},presentation_frame_ready:true,
    replay_checkpoint:{version:1,start_synchronized:true,epoch:1,world_steps:0,real_frames:0,
      session_draws:0,draw_order_sha256:'a'.repeat(64),input_owner:'scripted',pending_input:false},
  };
}

function make(replay,edit=()=>{},held=false) {
  const config={level:'L2',pilot:'tram',runner:'pilot',map,source,seed:11,clock:133200,actors:'full',
    build:'synthetic',scenario:'test',start:'test',environment:'test',profile:'fresh',ordinaryStart:true,
    isolatedProfile:true,suppressed:[],replay};
  const files={},marks=[],inputs=[],effective=[],batches=[],samples=[{index:0,tick:0,realFrames:0,clock:133200}],stops=[];
  const s=fixture(),t=s.trams.time,r=s.trams.runtime,m=s.taxi_mission.runtime;
  s.native_build={commit:config.build};
  s.progress.money=1000;
  s.save.completed=0;
  s.taxi_mission.ready=true;
  s.taxi_mission.progress={taxis:0,couriers:0,pubs:0};
  Object.assign(m,{epoch:1,fault:null,state:'idle',tram_shift:null,progress:{tram_done:0,earned:0,done:0,failed:0}});
  const a={id:71,line:0,kind:'t15',speed:0,rider:false};
  const p={at:null,doors:false,pending:false,open_capacity_wait:null,on:1,off:2};
  Object.assign(r,{epoch:1,vehicle:null,actors:[a],takeovers:0,manual:null,driving:false,
    passengers:p,lines:[{ref:'9',from:'a',to:'b',halts:6}],fault:null});
  const send=cmd=>inputs.push({tick:t.world_steps,cmd});
  let from=0;
  function step(throttle=0) {
    const controls={throttle};
    send({op:'step',dt:1/60,count:1,input:controls});
    const frame=effective.length+1,rng=s.random_streams.session;
    s.progress.clock+=1/60;
    t.real_frames=t.world_steps=s.physics.scene.steps=r.real_frames=r.world_steps=frame;
    t.world_time=frame/60;
    s.replay_checkpoint.world_steps=s.replay_checkpoint.real_frames=frame;
    s.physics.r2={active:true,pending_contacts:false,pending_knock_confirmation:0};
    samples.push({index:frame,rng,worldSteps:frame,tick:frame,clock:s.progress.clock,realFrames:frame,inputs:sourceActions(inputs.slice(from)),
      effective:controls,actors:{tram:r.vehicle,doors:p.doors},world:{job:m.id,served:m.tram_shift?.served??null,pay:m.pay,money:s.progress.money}});
    from=inputs.length;
    effective.push({index:frame-1,controls,rng});
    batches.push({command:from-1,offset:frame-1,requested:1,completed:1,pending:null,epoch:1,sceneSteps:frame,rng,worldSteps:frame,realFrames:frame,reason:'complete',lastCompleted:{rng,realFrames:frame,worldSteps:frame}});
  }
  function mark(name) {
    const snap=structuredClone(s);
    edit(name,snap);
    files[marks.length+'-'+name+'.json']=JSON.stringify(snap);
    marks.push({...boundary(name,snap,inputs,effective),worldSteps:t.world_steps,realFrames:t.real_frames,
      worldTick:t.world_steps,clock:snap.progress.clock,draws:snap.random_streams.session.draws,commands:inputs.length,batches:batches.length,
      samples:effective.length});
  }
  mark('initial');delete s.replay_startup;
  step();s.trams.boardable=71;mark('arrival');
  send({op:'interact'});r.vehicle=71;step();mark('before-takeover');
  send({op:'tram',key:'takeover'});r.takeovers=1;r.manual={options:[],track_nodes:4};a.rider=r.driving=true;
  m.tram_vehicle=71;step();mark('driver');
  send({op:'mission',action:'job'});
  Object.assign(m,{id:'tram',state:'offer',plan:{pay:0,bonus:0,pickup_limit:240}});
  mark('tram-shift-source-offer');
  send({op:'mission',action:'job'});Object.assign(m,{state:'on',run:1,pay:0,left:220});
  for(let i=1;i<=5;i++) {
    step(1);
    p.at='station-'+i;p.next={name:p.at};
    m.tram_shift={served:i-1,open:false,next:p.at};
    if(i===4||i===5) mark(i===4?'before-fourth-doors':'before-fifth-doors');
    send({op:'tram',key:'doors'});
    if(held&&i===4){
      send({op:'step',dt:1/60,count:1,input:{throttle:0}});
      batches.push({command:inputs.length-1,offset:t.real_frames,requested:1,completed:0,
        pending:null,epoch:1,rng:s.random_streams.session,worldSteps:t.world_steps,
        realFrames:t.real_frames,reason:'ground',lastCompleted:null});
    }
    p.doors=true;step();p.doors=false;
    m.tram_shift.served=i;m.pay+=78;
    if(i===5) {
      s.progress.money+=390;m.progress.earned=390;m.progress.tram_done=1;
      Object.assign(m,{id:null,state:'idle',pay:0,tram_shift:null});
    }
    step();
    stops.push({name:p.at,on:1,off:2,pay:78,clock:s.progress.clock,left:m.left});
    mark('tram-shift-stop-'+i);
  }
  mark('tram-shift-source-done');
  send({op:'save',slot:'hand:2'});s.save.completed++;s.save.last_slot='hand:2';mark('saved');
  send({op:'pause_menu',action:'toggle'});
  send({op:'saved_games',action:'activate'});send({op:'saved_games',action:'activate'});
  s.pause_menu.scene_epoch=m.epoch=s.physics.epoch=s.physics.scene.epoch=s.trams.epoch=r.epoch=
    s.navigation.metadata.epoch=s.replay_checkpoint.epoch=2;
  s.physics.r2=null;s.physics.scene.steps=r.world_steps=r.real_frames=0;
  Object.assign(r,{driving:false,manual:null,vehicle:null});
  s.replay_startup={target:5,published:5,ready:true,workers_busy:false};
  r.pictures.published=5;
  s.random_streams.session={seed:11,draws:1,state:184877};
  Object.assign(s.replay_checkpoint,{session_draws:1,draw_order_sha256:'b'.repeat(64)});
  mark('reloaded');mark('end');
  const receipt={id:71,shift:{completed:true,run:1,paid:390,done:1,earned:390,taxi_done:0,stops},
    saved:{money:1390,counters:m.progress,epoch:1,clock:s.progress.clock}};
  files['owner.json']=JSON.stringify({digest:'d'.repeat(64),pid:replay?2:1,started:replay?20:10,
    args:['--test-startup-publications','2','--test-reload-publications','5','--save-dir',replay?'replay/profile':'control/profile']});
  files['manifest.json']=JSON.stringify(config);
  files['result.json']=JSON.stringify({version,traceVersion,config,marks,receipt,completed:true,
    journeyExercised:true,gaps:[],metrics:{commands:inputs.length,batches:batches.length,completedSteps:effective.length}});
  for(const [name,rows] of Object.entries({commands:inputs,'batch-trace':batches,effective,source:samples,boundaries:marks}))
    files[name+'.jsonl']=rows.map(row=>JSON.stringify(row)).join('\n');
  return files;
}

const compare=(a,b)=>compareTram('control/trial','replay/trial',path=>(path.startsWith('control')?a:b)[basename(path)]);
test('synthetic input replay reaches both pre-door boundaries and a single paid reload',()=>{
  const r=compare(make(false),make(true));
  assert.equal(r.paid,390);
  assert.equal(r.checkedThrough,'end');
  assert.equal(r.stops.length,5);
});
test('neither a fourth closure nor a stage label can replace the fifth boundary',()=>{
  const m=JSON.parse(make(false)['result.json']).marks;
  assert.throws(()=>verifyOrder(m.filter(x=>x.name!=='before-fifth-doors')),/before-fifth-doors/);
});
test('reject invalid evidence even when both receipts repeat the same defect',()=>{
  for(const [at,change] of [
    ['driver',s=>s.trams.runtime.driving=false],
    ['before-takeover',s=>s.trams.runtime.vehicle=99],
    ['before-fourth-doors',s=>s.trams.runtime.passengers.doors=true],
    ['before-fourth-doors',s=>s.taxi_mission.runtime.tram_shift.served++],
    ['before-fifth-doors',s=>s.trams.runtime.actors[0].line++],
    ['before-fifth-doors',s=>s.trams.runtime.passengers.at='station-3'],
    ['before-fifth-doors',s=>s.taxi_mission.runtime.pay++],
    ['before-fifth-doors',s=>s.physics.scene.static_colliders=0],
    ['before-fifth-doors',s=>s.streaming.pending_jobs++],
    ['before-fifth-doors',s=>s.replay_checkpoint.pending_input=true],
    ['before-fifth-doors',s=>delete s.replay_checkpoint.draw_order_sha256],
    ['tram-shift-stop-4',s=>s.pointer_ui.focused=false],
    ['tram-shift-stop-4',s=>s.replay_checkpoint.world_steps--],
    ['tram-shift-stop-5',s=>{delete s.pointer_ui;delete s.replay_checkpoint;}],
    ['tram-shift-stop-5',s=>s.replay_checkpoint.input_owner='unfocused'],
    ['tram-shift-stop-5',s=>s.progress.money++],
    ['saved',s=>s.save.last_slot='auto'],
    ['reloaded',s=>s.taxi_mission.runtime.progress.done++],
    ['end',s=>s.pause_menu.scene_epoch--]
  ]) {
    const edit=(name,s)=>{if(name===at) change(s);};
    assert.throws(()=>compare(make(false,edit),make(true,edit)),at);
  }
});
test('equal outcome cannot hide different continuation or shifted input',()=>{
  const a=make(false);
  for(const edit of [s=>s.progress.clock++,s=>s.replay_checkpoint.draw_order_sha256='e'.repeat(64),
    s=>s.trams.runtime.actors[0].speed=.1]) {
    assert.throws(()=>compare(a,make(true,(name,s)=>{if(name==='before-fifth-doors') edit(s);})));
  }
  const b=make(true);
  b['commands.jsonl']=b['commands.jsonl'].replace('"doors"','"bell"');
  assert.throws(()=>compare(a,b));
});

test('R1187A L1 demonstrates fourth door input only, without L2 sync or fifth boundary',
  {skip:!process.env.SOP_SCOPE_TRAM},()=>{
    const read=name=>readFileSync(join(process.env.SOP_SCOPE_TRAM,'trial',name),'utf8');
    const load=name=>JSON.parse(read(name+'.json'));
    const result=load('result'),s=load('8-before-fourth-doors');
    const r=s.trams.runtime,m=s.taxi_mission.runtime,c=m.progress;
    const stops=[1,2,3].map(i=>({name:load((i+4)+'-tram-shift-stop-'+i).trams.runtime.passengers.at}));
    const state={id:71,route:{index:9,line:r.lines[9]},takeovers:1,run:1,paid:288,stops,
      before:{done:c.tram_done,earned:c.earned,taxi_done:c.done,failed:c.failed,money:9954}};
    const next=JSON.parse(read('commands.jsonl').split(/\r?\n/)[result.marks[8].commands]);
    assert.equal(preDoor(s,state,4,next),'Malostranské náměstí');
    assert.throws(()=>preDoor(s,state,5,next),/shift progress/);
    assert.throws(()=>preDoor(s,state,4,{...next,tick:next.tick+1}),/next command/);
    assert.throws(()=>tramProof(s),/synchronized RNG/);
    assert.throws(()=>verifyOrder(result.marks),/before-fifth-doors/);
  });

test('one trial or a copied launch cannot establish an independent replay',()=>{
  const a=make(false),b=make(true);
  assert.throws(()=>compareTram('control/trial','control/trial',()=>''),/same trial/);
  const control=JSON.parse(a['owner.json']),other=JSON.parse(b['owner.json']);
  for(const copy of [control,{...other,started:control.started},{...other,args:control.args}]) {
    b['owner.json']=JSON.stringify(copy);
    assert.throws(()=>compare(a,b),/copied launch/);
  }
  b['owner.json']=JSON.stringify({...other,pid:control.pid}); // A later process can reuse a PID.
  assert.equal(compare(a,b).paid,390);
  delete b['owner.json'];
  assert.throws(()=>compare(a,b));
});

test('world receipts and metadata graph form a union without inventing collision generations',()=>{
  const trial=make(false);
  const s=JSON.parse(trial['8-before-fourth-doors.json']);
  const n=s.navigation;
  n.metadata.ready_tiles.push([3,4]);
  assert.throws(()=>tramProof(s),/inventory mismatch/);
  n.ready_tiles++;
  tramProof(s);
  s.physics.required.push([3,4]);
  assert.throws(()=>tramProof(s),/collision coverage/);
  s.physics.required.pop();
  n.metadata.pending_jobs=1;
  assert.throws(()=>tramProof(s),/unsettled metadata/);
});

test('missing pre-door proof cannot hide a separate reload failure',()=>{
  const files=make(false,(name,s)=>{if(name==='reloaded')s.progress.money++;});
  delete files['10-before-fifth-doors.json'];
  const r=diagnoseTram('control/trial',path=>files[basename(path)]);
  assert(r.checks.takeover&&r.checks.payout);
  assert.equal(r.checks['before-fifth-doors'],false);
  assert.equal(r.checks.persistence,false);
  assert.equal(r.checks['snapshot/before-fifth-doors'],false);
});

test('R1192A frozen control pays and reloads but lacks fifth pre-door proof',
  {skip:!process.env.SOP_R1192A},()=>{
    const r=diagnoseTram(join(process.env.SOP_R1192A,'tramgatecontrol-1797636973898','trial'));
    assert.equal(r.diagnosticOnly,true);
    assert.deepEqual(r.failures.map(x=>x.name),['order','before-fifth-doors','launch-publications','restored-sync']);
    assert.match(r.failures[2].reason,/--test-reload-publications/);
    assert.match(r.failures[3].reason,/missing restored replay_startup/);
    assert.equal(r.checks['restored-values'].money,10428);
    assert.equal(r.checks.frames.effective,25522);
    assert.equal(r.checks.takeover.driverTick,8970);
    assert.equal(r.checks['snapshot/before-fourth-doors'],true);
    assert.deepEqual(r.checks['before-fourth-doors'],{tick:20437,stop:'Malostranské náměstí',served:3,accrued:288});
    assert.match(r.failures[1].reason,/tick 25324/);
    assert.deepEqual(r.checks.payout,{stops:5,paid:474,money:10428});
    assert.deepEqual(r.checks.persistence,{money:10428,epoch:2});
  });

test('R1194 epoch two requires its own launch target, settled scene and fresh RNG evidence',()=>{
  const files=make(false),saved=JSON.parse(files['13-saved.json']),restored=JSON.parse(files['14-reloaded.json']);
  assert.equal(saved.replay_startup,undefined);
  assert.equal(restoredProof(saved,restored,5).sync.epoch,2);
  assert.throws(()=>restoredProof(saved,restored,2),/launch/);
  const invalid=structuredClone(restored);
  invalid.random_streams.session.state++;
  assert.throws(()=>restoredProof(saved,invalid,5),/session state/);
  const stale=structuredClone(saved);
  stale.replay_checkpoint.session_draws=1;
  assert.throws(()=>restoredProof(stale,restored,5),/session draws/);
  const r=diagnoseTram('control/trial',path=>files[basename(path)]);
  assert.deepEqual(r.checks['restored-sync'],{epoch:2,published:5,draws:1});
  assert.deepEqual(r.failures,[]);
  const owner=JSON.parse(files['owner.json']);
  owner.args.splice(2,2);
  files['owner.json']=JSON.stringify(owner);
  const missing=diagnoseTram('control/trial',path=>files[basename(path)]);
  assert.equal(missing.checks['restored-sync'],false);
  assert(missing.checks.persistence);
});

test('equal but stale second epochs never earn replay equivalence',()=>{
  for(const change of [
    s=>delete s.replay_startup,
    s=>s.replay_startup.workers_busy=true,
    s=>s.replay_startup.published--,
    s=>s.replay_startup.ready=false,
    s=>s.trams.runtime.pictures.published--,
    s=>s.replay_checkpoint.start_synchronized=false,
    s=>s.replay_checkpoint.pending_input=true,
    s=>s.replay_checkpoint.epoch=1,
    s=>s.trams.runtime.epoch=1,
    s=>s.physics.scene.steps=1,
    s=>s.trams.runtime.world_steps=1,
    s=>s.trams.time.world_steps=0,
    s=>s.presentation_frame_ready=false,
    s=>s.physics.preparing=true,
    s=>s.physics.pending_source_pin_bytes++,
    s=>s.physics.io.upgrade.preparing=true,
    s=>s.physics.r2={active:true},
    s=>s.streaming.pending_jobs++,
    s=>s.navigation.metadata.epoch=1,
    s=>s.replay_checkpoint.draw_order_sha256='a'.repeat(64),
    s=>delete s.replay_checkpoint.draw_order_sha256,
    s=>delete s.random_streams.transit.last_fare_draw,
    s=>s.replay_checkpoint.session_draws++
  ]) {
    const edit=(name,s)=>{if(name==='reloaded'||name==='end')change(s);};
    const files=make(false,edit);
    const r=diagnoseTram('control/trial',path=>files[basename(path)]);
    assert.equal(r.checks['restored-sync'],false,String(change));
    assert(r.checks.persistence);
    assert.throws(()=>compare(files,make(true,edit)),/invalid control/);
  }
  const changed=make(true,(name,s)=>{
    if(name==='reloaded'||name==='end') s.replay_checkpoint.draw_order_sha256='c'.repeat(64);
  });
  assert.throws(()=>compare(make(false),changed),/diverge/);
});

test('R1192A gameplay restoration survives separate failure of the opt-in reload gate',
  {skip:!process.env.SOP_R1192A},()=>{
    for(const [run,published,preparing] of [['tramgatecontrol-1797636973898',17,true],
      ['tramgatereplay-1797638276796',11,false]]) {
      const dir=join(process.env.SOP_R1192A,run,'trial');
      const read=name=>JSON.parse(readFileSync(join(dir,name+'.json'),'utf8'));
      const marks=read('result').marks,get=name=>read(marks.findIndex(m=>m.name===name)+'-'+name);
      const saved=get('saved'),s=get('reloaded');
      assert.equal(s.progress.money,10428);
      assert.equal(s.progress.clock,saved.progress.clock);
      assert.equal(s.pause_menu.scene_epoch,2);
      assert.equal(s.trams.runtime.pictures.published,published);
      assert.equal(s.physics.preparing,preparing);
      assert.equal(s.replay_checkpoint.start_synchronized,false);
      assert.throws(()=>restoredProof(saved,s,1024),/missing restored replay_startup/);
    }
  });

test('equal tram tapes cannot reuse a stale opening or turn a hold into a completed publication',()=>{
  const build=(replay,mutate)=>{
    const files=make(replay,undefined,true);
    const rows=name=>files[name+'.jsonl'].split('\n').map(JSON.parse);
    const samples=rows('source'),batches=rows('batch-trace');
    const t=JSON.parse(files['result.json']).marks.find(m=>m.name==='before-fourth-doors').samples;
    const i=batches.findIndex(b=>!b.completed);
    mutate(samples,t,batches,i);
    for(const [name,list] of Object.entries({source:samples,'batch-trace':batches}))
      files[name+'.jsonl']=list.map(x=>JSON.stringify(x)).join('\n');
    return files;
  };
  const pair=mutate=>compare(build(false,mutate),build(true,mutate));
  assert.equal(pair(()=>{}).paid,390);
  for(const mutate of [
    (s,t)=>{s[t].actors.doors=true;s[t+1].actors.doors=false;},
    (s,t)=>s[t+1].world.served=2,
    (s,t)=>s[t+1].world.pay+=78,
    (s,t)=>s[t+2].world.served=3,
    (s,t)=>s[t+1].worldSteps=t,
    (s,t,b,i)=>b[i].lastCompleted=b[i-1].lastCompleted,
    (s,t,b,i)=>b[i].realFrames++,
    (s,t,b,i)=>b[i+1].lastCompleted=b[i-1].lastCompleted,
    (s,t,b,i)=>b[i+1].epoch++
  ])assert.throws(()=>pair(mutate),/invalid control/,String(mutate));
});

test('R1209A observed door transitions do not substitute for focused marks or a completed receipt',
  {skip:!process.env.SOP_R1209A},()=>{
    const r=diagnoseTram(join(process.env.SOP_R1209A,'tramreloadcontrol-1797666841587','trial'));
    assert.equal(r.checks.frames.batches-r.checks.frames.effective,375);
    assert.equal(r.checks.observedWaves.length,5);
    assert.deepEqual(r.checks.observedWaves.slice(3).map(w=>[w.commandTick,w.openTick,w.closeTick]),
      [[19798,19799,21299],[24685,24686,26186]]);
    assert.equal(r.checks.payout,false);
    assert.equal(r.checks['restored-sync'],false);
    assert.match(r.failures.find(x=>x.name==='snapshot/before-fourth-doors').reason,/unfocused/);
    assert.match(r.failures.find(x=>x.name==='payout').reason,/missing final shift receipt/);
  });

test('standalone diagnosis reads the recorded role without authorizing two controls or two replays',()=>{
  const files=make(true),read=path=>files[basename(path)];
  const single=diagnoseTram('replay/trial',read);
  assert.equal(single.role,'replay');
  assert.deepEqual(single.failures,[]);
  assert.equal(single.diagnosticOnly,true);
  assert.equal(single.checkedThrough,undefined);
  for(const key of ['manifest.json','result.json']){
    const x=JSON.parse(files[key]);
    (x.config??x).replay=false;
    files[key]=JSON.stringify(x);
    if(key==='manifest.json')assert.equal(diagnoseTram('replay/trial',read).checks.manifest,false);
  }
  assert.equal(diagnoseTram('replay/trial',read).role,'control');
  assert.throws(()=>compare(make(false),files),/invalid replay/);
  const control=make(false);
  control['manifest.json']=make(true)['manifest.json'];
  control['result.json']=make(true)['result.json'];
  assert.throws(()=>compare(control,make(true)),/invalid control/);
});

test('R1194A retained both door marks and synchronized trial reload despite early monitor captures',
  {skip:!process.env.SOP_R1194A},()=>{
    const dirs=['tramreloadcontrol-1797640352491','tramreloadreplay-1797642130989']
      .map(name=>join(process.env.SOP_R1194A,name,'trial'));
    const r=diagnoseTram(dirs[1]);
    assert.equal(r.role,'replay');
    assert.deepEqual(r.failures,[]);
    assert.equal(r.checks['before-fourth-doors'].tick,20437);
    assert.equal(r.checks['before-fifth-doors'].tick,25324);
    assert.deepEqual(r.checks['restored-sync'],{epoch:2,published:1024,draws:13128155});
    for(const dir of dirs){
      const early=JSON.parse(readFileSync(join(dir,'..','bench-reloaded.json'),'utf8'));
      assert.equal(early.replay_startup.ready,false);
      assert.equal(early.replay_startup.published,1);
    }
    const pair=compareTram(...dirs);
    assert.equal(pair.checkedThrough,'end');
    assert.equal(pair.paid,474);
    assert.equal(pair.stops.length,5);
  });

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { approach, boarding, checkArrival, checkReload, traceRows, fare, boundary,
  source, map, version } from './oracle.mjs';
import { validate, conditions, routeRecord, send, requireStatus } from './session.mjs';
import { compareRuns, compareSource } from './pilot.mjs';
import { clocks, crashNote, padSample, RideObserver } from './meter.mjs';
import { journeys, riding, settlement, persist } from './journeys.mjs';
import { observeTramShift, selfTestShift } from '../rust-tram-shift-check.mjs';
import { compareCheckpoint } from '../rust-replay-checkpoint.mjs';

const config={source,map,seed:11,start:'fixture',ordinaryStart:true,isolatedProfile:true,
  profile:'fresh',build:'fixture',environment:'offline',actors:'synthetic',
  clock:133200,level:'L1',suppressed:[],pilot:'taxi',runner:'pilot',scenario:'negative controls'};
const rng={seed:11,state:11,draws:0};
const id={slot:73,generation:2};
const cab={id,firm:'Zipp',x:0,y:7,final:true,left:.3,fare:45};
const foot={walker:{x:0,y:0,h:0},view:'eye',driving:false,boarding:{play:null}};
const meter={game:foot,taxi:{state:'Waiting',wait:89,agent:cab},progress:{money:9954}};
const counters={done:0,failed:0,earned:450,tram_done:1};
const stored={epoch:1,money:10404,clock:133600,counters};
const loaded={pause_menu:{scene_epoch:2},progress:{clock:133600,money:10404},
  taxi_mission:{runtime:{progress:counters,tram_shift:null}},taxi:{state:'Off'},
  trams:{runtime:{driving:false}},game:foot};

test('manifest rejects different beta, unsupported seed and L3 suppression',()=>{
  validate(config);
  for(const change of [{map:'other'},{seed:22},{level:'L3',suppressed:['car']},
    {clock:null},{ordinaryStart:false},{isolatedProfile:false}])
    assert.throws(()=>validate({...config,...change}));
});

test('eye approach uses player axes and preserves strict boarding threshold',()=>{
  assert(Math.abs(approach(meter).steer-1)<1e-8);
  assert.throws(()=>boarding(meter));
  const s=structuredClone(meter);
  s.game.walker.h=Math.PI/2;
  s.taxi.agent.y=6.999;
  assert.equal(approach(s).throttle,1);
  boarding(s);
  s.taxi.state='Coming';
  assert.throws(()=>boarding(s));
});

test('one continuous synthetic taxi transcript exercises automatic exit and delayed payment',async()=>{
  let s=structuredClone(meter),paid=false,confirmed=false;
  s.taxi={state:'Off'};
  s.pointer_ui={panel:'none'};
  const marks=[];
  const c={config,stage(){},mark:n=>marks.push(n),poll:async f=>{assert(f(s));return s;},
    async call(cmd){
      if(cmd.op==='interact'){boarding(s);s.taxi.state='Riding';s.taxi.destination=null;s.taxi.metres=0;}
      if(cmd.op==='pad_step'){
        if(cmd.buttons===256)s.taxi={state:'Menu'};
        if(cmd.buttons===8192)s.taxi.selected=1;
        if(cmd.buttons===1){
          if(s.taxi.state==='Menu')s.taxi={state:'Coming',agent:{...cab},scale:1};
          else {s.taxi.destination=0;confirmed=true;}
        }
        s.batch={completed:1};
      }
      return s;
    },
    async step(input,n){
      s=structuredClone(s);
      if(s.taxi.state==='Coming'&&n===60){s.taxi.wait=90;s.taxi.state='Waiting';}
      if(s.taxi.state==='Waiting'&&input.steer>0)s.game.walker.y=1;
      if(confirmed&&!paid){
        if(!s.taxi.metres){s.taxi.metres=1000;s.taxi.agent.fare=70;}
        else {
          assert.equal(n,1);
          s.taxi={state:'Off',agent:null,note:'Zipp   70 Kč   Arrived'};
          s.progress.money-=70;paid=true;s.ground_ready=true;
        }
      }
      return s;
    }};
  const result=await journeys.taxi(c);
  assert.equal(result.paid,70);
  assert.deepEqual(marks,['called','kerb','before-boarding','seated','destination','exit']);
});

test('wrong actor, premature debit, manual departure and duplicate fare fail independently',()=>{
  const s={...meter,taxi:{state:'Riding',destination:0,metres:1000,scale:1,agent:{...cab,fare:70}}};
  riding(s,id,9954,0);
  assert.throws(()=>riding(s,{...id,generation:3},9954,0));
  assert.throws(()=>riding(s,id,9955,0));
  assert.equal(fare(1000),70);
  const end={...meter,progress:{money:9884},taxi:{state:'Off',agent:null,note:'Zipp   70 Kč   Arrived'}};
  assert.equal(settlement(s,end,9954),70);
  assert.throws(()=>settlement(s,{...end,taxi:{...end.taxi,note:'Zipp   70 Kč'}},9954));
  assert.throws(()=>settlement(s,{...end,progress:{money:9814}},9954));
});

test('T15 inherited five closures, repeated names and wrong counter controls',selfTestShift);
test('T15 cannot skip a closure or claim fourth-stop payment',()=>{
  const state={before:{failed:0,taxi_done:0,done:0,money:9954,earned:0},
    run:1,paid:258,stops:['A','B','C'].map(name=>({name}))};
  const m={run:1,id:'tram',progress:{failed:0,done:0,tram_done:0,earned:0},pay:360,tram_shift:{served:4}};
  const s={progress:{money:9954},taxi_mission:{ready:true,runtime:m},
    trams:{runtime:{passengers:{at:'D',doors:false,on:2,off:5}}}};
  m.tram_shift.served=5;
  assert.throws(()=>observeTramShift(structuredClone(state),s));
  m.tram_shift.served=4;
  assert.equal(observeTramShift(state,s),false);
  assert.equal(state.paid,360);
  s.progress.money+=360;
  assert.throws(()=>observeTramShift(state,s));
});

test('save/reload requires the actual selected hand slot, confirmation and new epoch',async()=>{
  let s=structuredClone(loaded),activations=0;
  Object.assign(s,{ground_ready:true,save:{busy:false,completed:0},physics:{ready:true},
    pause_menu:{scene_epoch:1,state:{selected:1}},saved_games:{operation:'Idle',
      state:{entries:2,open:false,selected_slot:'auto'}}});
  await persist({stage(){},mark(){},poll:async f=>{assert(f(s));return s;},async call(cmd){
    if(cmd.op==='save'){s.save.completed++;s.save.last_slot=cmd.slot;}
    if(cmd.op==='pause_menu'&&cmd.action==='down')s.pause_menu.state.selected++;
    if(cmd.op==='pause_menu'&&cmd.action==='activate')s.saved_games.state.open=true;
    if(cmd.op==='saved_games'&&cmd.action==='down')s.saved_games.state.selected_slot='hand:2';
    if(cmd.op==='saved_games'&&cmd.action==='activate'){
      if(++activations===1)s.saved_games.state.confirming=true;
      else s.pause_menu.scene_epoch++;
    }
    return s;
  }});
  assert.equal(activations,2);
  for(const change of [{epoch:2},{money:0},{clock:0},{counters:{...counters,tram_done:0}}])
    assert.throws(()=>checkReload(loaded,{...stored,...change}));
});

test('walk requires a new picked arrival and strict physical proximity',()=>{
  const s={game:foot,satnav:{last_arrival:'picked',goal:null,arrivals:2}};
  checkArrival(s,[6,0],1);
  assert.throws(()=>checkArrival(s,[7,0],1));
  assert.throws(()=>checkArrival(s,[6,0],2));
  s.satnav.last_arrival='nearest_footpath';
  assert.throws(()=>checkArrival(s,[1,0],1));
});

test('R1176 controls, clock and real actor hashes fail closed',()=>{
  const s={...meter,random_streams:{session:rng},batch:{completed:1,controls_draws_state:[[{steer:1},0,11]]},
    trams:{runtime:{vehicle:71},time:{world_steps:1}},traffic:{state:{},poses:[]},
    physics:{scene:{steps:1}},pause_menu:{scene_epoch:1},streaming:{},crowd:{},buses:{},police:{},fire:{}};
  const rows=traceRows(s);
  const cp=boundary('takeover',s,[],rows);
  compareCheckpoint(cp,structuredClone(cp));
  const changed=structuredClone(s);
  changed.trams.runtime.vehicle++;
  assert.throws(()=>compareCheckpoint(boundary('takeover',changed,[],rows),cp));
  changed.batch.controls_draws_state[0][1]=1;
  assert.throws(()=>traceRows(changed));
  s.batch.controls_draws_state=[];
  assert.throws(()=>traceRows(s));
});

test('first source divergence and missing samples are explicit',()=>{
  const a=[0,1,2].map(index=>({version,index,tick:index,clock:100+index/60,rng,
    environment:'same',world:'same',actors:'same',inputs:{},effective:{}}));
  const b=structuredClone(a);
  assert.equal(compareSource(a,b),null);
  b[1].actors='different';
  b[2].clock++;
  assert.equal(compareSource(a,b).index,1);
  assert.equal(compareSource(a,b).field,'actors');
  assert.equal(compareSource(a,a.slice(0,2)).index,2);
  b[1].rng.state=4;
  assert.throws(()=>compareSource(a,b));
});

test('matched comparison excludes failed timings and rejects mismatched starts',()=>{
  const p={version,initial:{tick:0},conditions:conditions(config),config,marks:[],completed:false,metrics:{runtime_ms:1}};
  const o={...p,config:{...config,runner:'original'}};
  const result=compareRuns([p,o]);
  assert.deepEqual(result.pilot.runtime_ms,[]);
  assert.equal(result.original.repeatable,null);
  assert.throws(()=>compareRuns([p,{...o,initial:{tick:1}}]));
  assert.throws(()=>compareRuns([p,{...o,conditions:{...p.conditions,clock:0}}]));
});

test('synthetic foot pilot uses a real route query contract and waits for picked arrival',async()=>{
  const point=[10,0],name='Test', goal={point,name};
  const s={game:{...structuredClone(foot),paused:false,walker_support:{level:0},elapsed:0},
    start_screen:{open:false},restoring:false,save:{busy:false},ground_ready:true,
    physics:{ready:true,r2_ready:true},random_streams:{session:{seed:11,draws:0,state:11}},
    trams:{epoch:1,runtime:{vehicle:null},time:{world_steps:0,real_frames:0,pending:null}},
    progress:{clock:1},navigation:{revision:1},navigation_map:{active:false,available:true,search:{hits:[goal]}},
    satnav:{walking:true,arrivals:0,plans:0,goal:null}};
  const ctx={config:{destination:name},stage(){},mark(){},recordWalkRoute:routeRecord,
    poll:async test=>{assert(test(s));return s;},
    async call(cmd){
      if(cmd.op==='map_search'&&cmd.action==='choose')s.navigation_map.selected=goal;
      if(cmd.op==='map'&&cmd.action==='confirm')Object.assign(s.satnav,{walking:true,shown:true,plans:1,goal});
      if(cmd.op==='walk_route')s.walk_route={state:'ready',profile:'native_known_foot',revision:1,
        from:{x:0,y:0,level:0},goal:{x:10,y:0,level:null},start_access:true,start_gap:0,
        reached:true,nearest_path:false,gap:0,length:10,points:[[0,0],point],stations:[0,10]};
      return s;
    },
    async step(input,n){
      assert(input.throttle>0);
      s.game.walker.x+=n*.1;
      s.game.elapsed+=n/60;
      if(s.game.walker.x>4)Object.assign(s.satnav,{goal:null,last_arrival:'picked',arrivals:1});
      return s;
    }};
  const result=await journeys.foot(ctx);
  assert.equal(result.queries,1);
  assert(result.steps>0);
  assert.throws(()=>routeRecord({large:'x'.repeat(2*1024*1024)}));
});

test('synthetic T15 transcript replaces Courier, counts five door waves and reloads',async()=>{
  const actor={id:71,kind:'t15',speed:0};
  const r={actors:[actor],vehicle:null,driving:false,passengers:{doors:false,on:2,off:1,at:null}};
  const m={state:'offer',id:'courier',dialog:{active:false},tram_vehicle:null,
    progress:{tram_done:0,done:2,failed:1,earned:100},pay:0};
  const s={trams:{runtime:r,boardable:71},game:foot,taxi:{state:'Off'},physics:{ready:true},
    ground_ready:true,save:{busy:false,completed:0},pause_menu:{scene_epoch:1,state:{selected:2}},
    saved_games:{operation:'Idle',state:{entries:1,open:false,selected_slot:'hand:2'}},
    progress:{money:9954,clock:133200},taxi_mission:{ready:true,runtime:m,progress:{taxis:0,couriers:0,pubs:0}}};
  const marks=[],actions=[];
  const ctx={stage(name){actions.push(name);},mark(name,status){
    marks.push(name);
    actions.push(name);
    if(name==='before-fourth-doors'||name==='before-fifth-doors') {
      const served=name==='before-fourth-doors'?3:4;
      assert.equal(status.trams.runtime.passengers.doors,false);
      assert.equal(status.trams.runtime.passengers.at,'ABCDE'[served]);
      assert.equal(status.taxi_mission.runtime.tram_shift.served,served);
      assert.equal(status.taxi_mission.runtime.pay,78*served);
      assert.equal(status.progress.money,9954);
    }
  },shot:async()=>s,
    poll:async f=>{assert(f(s));return s;},
    async call(cmd){
      actions.push(cmd.op==='tram'?cmd.key:cmd.op);
      if(cmd.op==='interact')r.vehicle=71;
      if(cmd.key==='takeover'){r.driving=true;m.tram_vehicle=71;}
      if(cmd.action==='another'){
        assert.equal(m.id,'courier');m.id='tram';m.plan={pickup_limit:240,pay:0,bonus:0};
      }
      if(cmd.action==='job'){
        assert.equal(m.id,'tram');
        Object.assign(m,{state:'on',run:1,tram_shift:{served:0,next:'A'},left:240});
      }
      if(cmd.key==='doors'){assert.equal(m.tram_shift.next,r.passengers.at);r.passengers.doors=true;}
      if(cmd.op==='save'){s.save.completed++;s.save.last_slot=cmd.slot;}
      if(cmd.op==='pause_menu'&&cmd.action==='activate')s.saved_games.state.open=true;
      if(cmd.op==='saved_games'&&cmd.action==='activate'){
        if(!s.saved_games.state.confirming)s.saved_games.state.confirming=true;
        else {s.pause_menu.scene_epoch++;r.driving=false;r.vehicle=null;}
      }
      return s;
    },
    async step(input,n){
      actions.push([input,n]);
      s.progress.clock+=n/60;
      if(m.state==='on'){
        if(r.passengers.doors){
          r.passengers.doors=false;
          m.pay+=78;
          m.tram_shift.served++;
          if(m.tram_shift.served===5){
            m.state='idle';m.tram_shift=null;m.progress.tram_done++;
            m.progress.earned+=m.pay;s.progress.money+=m.pay;
          }else m.tram_shift.next='ABCDE'[m.tram_shift.served];
        } else if(input.throttle===1) r.passengers.at=m.tram_shift.next;
      }
      return s;
    }};
  const result=await journeys.tram(ctx);
  assert.equal(result.shift.paid,390);
  assert.equal(result.saved.money,10344);
  assert.equal(result.shift.stops.length,5);
  assert.deepEqual(marks,[
    'arrival','before-takeover','driver','tram-shift-source-offer',
    'tram-shift-stop-1','tram-shift-stop-2','tram-shift-stop-3',
    'before-fourth-doors','tram-shift-stop-4','before-fifth-doors','tram-shift-stop-5',
    'tram-shift-source-done','saved','reloaded'
  ]);
  const drive=[{throttle:1},24],wave=[{},18];
  assert.deepEqual(actions.slice(actions.indexOf('manual-stops'),actions.indexOf('save')),[
    'manual-stops','status',
    drive,'doors',wave,'tram-shift-stop-1',
    drive,'doors',wave,'tram-shift-stop-2',
    drive,'doors',wave,'tram-shift-stop-3',
    'fourth-approach',drive,'status','before-fourth-doors','doors',wave,'tram-shift-stop-4',
    'fifth-approach',drive,'status','before-fifth-doors','doors',wave,'tram-shift-stop-5',
    'tram-shift-source-done'
  ]);
});

test('native save returns a compact acknowledgement, then status must be read',async()=>{
  const ops=[];
  const driver={call:async cmd=>{ops.push(cmd.op);return cmd.op==='save'?{save:{busy:true}}:loaded;}};
  assert.equal(await send(driver,{op:'save',slot:'hand:2'}),loaded);
  assert.deepEqual(ops,['save','status']);
  await assert.rejects(send({call:async()=>({error:'save failed'})},{op:'save'}),/save failed/);
});

test('capture-only candidate cannot substitute draw totals for status.random_streams.session',()=>{
  assert.throws(()=>requireStatus({settings:{graphics:{population:{random_draws:0}}}}),/status.random_streams/);
  requireStatus({random_streams:{session:rng}});
  assert.throws(()=>requireStatus({random_streams:{session:{...rng,state:123}}}));
});

for(const variant of ['cancel','obstruction','accident']) {
  test('L1 separate taxi '+variant+' does not count as a journey',async()=>{
    const s=structuredClone(meter), blocker={generation:3,slot:44};
    s.taxi={state:'Off'};
    s.pointer_ui={panel:'none'};
    s.motion={poses:[]};
    s.traffic={poses:[{id:blocker,transform:{origin:[0,8,2]}}]};
    const ctx={config:{...config,variant,pickup:{edge:'A',station:4},blocker},
      mark(){},stage(){},poll:async f=>{assert(f(s));return s;},
      async call(cmd){
        if(cmd.op==='pad_step'){
          if(cmd.buttons===256)s.taxi=s.taxi.state==='Off'?{state:'Menu'}:
            {state:'Off',note:'Taxi cancelled',agent:null};
          if(cmd.buttons===8192)s.taxi.selected=1;
          if(cmd.buttons===1)s.taxi={state:'Coming',agent:{...cab,stop_edge:'A',stop_station:4}};
          s.batch={completed:1};
        }
        return s;
      },
      async step(input,n){
        if(s.taxi.state==='Coming' && n===1 && variant==='accident'){
          s.taxi={state:'Off',agent:null,note:'Your taxi had an accident on the way'};
          s.motion.poses=[{id,loose:true}];
        }
        if(s.taxi.state==='Coming' && n===60 && variant==='obstruction')s.taxi.state='Waiting';
        return s;
      }};
    assert.equal((await journeys.taxi(ctx)).variant,variant);
  });
}

test('Letná holds repeat the same confirmation, consume no controls and delay release',async()=>{
  const commands=[],waits=[];
  const statuses=['preparing','ground','complete','complete'];
  const call=async cmd=>{
    commands.push(structuredClone(cmd));
    const reason=statuses.shift();
    const batch={completed:reason==='complete'?1:0,reason,controls_draws_state:[]};
    if(!batch.completed) assert.deepEqual(traceRows({batch}),[]);
    return {batch};
  };
  await padSample(call,1,async ms=>waits.push(ms));
  await padSample(call,0,async ms=>waits.push(ms));
  assert.deepEqual(commands.map(c=>c.buttons),[1,1,1,0]);
  assert.deepEqual(commands[0],commands[1]);
  assert.deepEqual(commands[1],commands[2]);
  assert.deepEqual(waits,[100,100]);
});

test('unexpected or endless pad holds cannot advance, release or hang',async()=>{
  const wait=async()=>{};
  let calls=0;
  await assert.rejects(padSample(async cmd=>{
    assert.equal(cmd.buttons,1);calls++;
    return {batch:{completed:0,reason:'ground'}};
  },1,wait),/pad step held/);
  assert.equal(calls,600);
  await assert.rejects(padSample(async()=>({batch:{completed:0,reason:'guard'}}),1,wait),/unexpected pad/);
  await assert.rejects(padSample(async()=>({batch:{completed:2}}),1,wait),/invalid single pad/);
  assert.throws(()=>traceRows({batch:{completed:0,controls_draws_state:[[{},0,11]]}}));
});

function acceleratedTrip() {
  const agent={...cab,metres:0}, stale={...id,generation:1};
  const prior={...meter,taxi:{state:'Riding',agent,destination:0,metres:.78,scale:3.4},
    trams:{time:{world_steps:5566,real_frames:5531}},traffic:{poses:[{id}]}};
  const end={...meter,taxi:{state:'Off',agent:null,note:crashNote},
    trams:{time:{world_steps:6074,real_frames:5651}},traffic:{poses:[{id:stale}]},
    motion:{poses:[{id:stale,loose:true},{id,loose:true}]},
    physics:{r2:{contacts:[{source:stale,key:'stale'},{source:id,key:{Tram:{id:133,part:2}}}]}}};
  const watch=new RideObserver();
  watch.observe(meter);
  watch.observe(prior);
  return {watch,prior,end};
}

test('accelerated agent loss preserves identity and free exit without paid credit',()=>{
  const {watch,prior,end}=acceleratedTrip();
  const result=watch.observe(end);
  assert.equal(result.outcome,'normal gameplay supported by TypeScript');
  assert.equal(result.cause,'unresolved pending evidence');
  assert(result.freeExit && result.lost && !result.paidJourney);
  assert.deepEqual(result.before.taxi,prior.taxi);
  assert.deepEqual(result.after.loose.id,id);
  assert.deepEqual(result.after.contacts.map(c=>c.key),[{Tram:{id:133,part:2}}]);
  assert.equal(result.after.realFrames-result.before.realFrames,120);
  assert.equal(result.after.worldSteps-result.before.worldSteps,508);
  assert.throws(()=>settlement(prior,end,meter.progress.money),/riding crash/);
  assert.throws(()=>clocks({trams:{time:{world_steps:6074}}}));
});

test('debit, stale crash notice and retained ownership cannot establish normal free exit',()=>{
  const {watch,end}=acceleratedTrip();
  assert.throws(()=>new RideObserver().observe(end),/without prior/);
  const charged=watch.observe({...end,progress:{money:9909}});
  assert(!charged.freeExit && !charged.paidJourney);
  assert.equal(charged.outcome,'unresolved pending evidence');
  const present=watch.observe({...end,traffic:{poses:[{id}]}});
  assert.equal(present.lost,false);
  assert.equal(present.outcome,'unresolved pending evidence');
  assert.equal(watch.observe({...end,taxi:{...end.taxi,note:'Zipp   45 Kč   Arrived'}}),undefined);
});

test('Letná strafe tracks orbit-relative heading and uses the original run input',()=>{
  const v=approach({...meter,game:{...foot,orbit_yaw:Math.PI/2}});
  assert(v.run && Math.abs(v.steer)<1e-8 && v.throttle===1);
});

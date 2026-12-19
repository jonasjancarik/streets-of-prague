import test from 'node:test';
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {footDecisionWindow} from './foot-observations.mjs';
import {journeyStages} from './preflight.mjs';

const route={start:'7',name:'Test',point:[1,2]};
// Synthetic native replies for both receipt roles, independent of historical runs.
function footFixture() {
  const pause_menu={scene_epoch:1},pin={name:route.name,point:route.point};
  const rows=Array.from({length:3},()=>[{throttle:1},0,11]);
  const commands=rows.map((_,i)=>({cmd:{op:'step',dt:1/60,count:1},completed:1,
    frames:i+1,tick:i+1,epoch:1,at:10+i}));
  function step(t,x){
    return {pause_menu,physics:{scene:{epoch:1,steps:t}},navigation:{revision:7},
      trams:{time:{world_steps:t,real_frames:t,pending:null}},progress:{clock:133200+t/60},
      random_streams:{session:{seed:11,state:11,draws:0}},
      batch:{requested:1,completed:1,dt:1/60,reason:'complete',controls_draws_state:[structuredClone(rows[t-1])]},
      game:{driving:false,paused:false,walker:{x,y:2,flight:null},boarding:{play:null}},
      satnav:{plans:2,revision:7,walking:true,driving:false,hold:null}};
  }
  const previous=step(2,4.1),arrival=step(3,4);
  Object.assign(previous.satnav,{arrivals:0,goal:pin,target:{...pin,job:false},station:90,length:100,
    shown:true,walking_search:false,nearest_path:false,reached:true,pin_distance:3.1});
  Object.assign(arrival.satnav,{arrivals:1,last_arrival:'picked',goal:null,target:null,arrival_notice:null});
  arrival.batch.post_tick_foot_probes={from:[4.1,2],to:[4,2]};
  return {commands,rows,files:{
    'bench-selected':{navigation_map:{selected:pin},satnav:{plans:1,arrivals:0},pause_menu,trams:{time:{world_steps:0}}},
    'bench-walking':{game:{driving:false,walker:{x:100,y:2}},pause_menu,trams:{time:{world_steps:0}},
      satnav:{plans:2,goal:pin,walking:true,shown:true,arrivals:0}},
    'bench-previous':previous,'bench-arrival':arrival}};
}
const observe=({commands,rows,files})=>footDecisionWindow(commands,rows,
  files['bench-previous'],files['bench-arrival']);
const verify=({commands,rows,files},role)=>journeyStages(k=>files[k],role,'foot',route,rows,commands,1);

test('two actual single-step reply shapes expose the decision to both adapters',()=>{
  for(const role of ['original','pilot']){
    const f=footFixture();
    f.commands.splice(1,0,{...f.commands[0],completed:0});
    const result=observe(f);
    assert(result.observable&&result.adjacent&&result.holds===1);
    assert.equal(verify(f,role).arrival,f.files['bench-arrival']);
  }
});

test('a fabricated interior snapshot cannot split the recorded batch into adjacent commands',()=>{
  const f=footFixture(),end=f.commands.pop();
  f.commands.pop();
  f.commands.push({...end,cmd:{...end.cmd,count:2},completed:2});
  const b=f.files['bench-arrival'].batch;
  Object.assign(b,{requested:2,completed:2,controls_draws_state:f.rows.slice(-2)});
  assert.equal(observe(f).reason,'penultimate frame inside final batch');
  Object.assign(b,{requested:1,completed:1,controls_draws_state:f.rows.slice(-1)});
  assert.equal(observe(f).reason,'detached endpoint');
  for(const role of ['original','pilot'])assert.throws(()=>verify(f,role),/missing adjacent arrival commands/);
});

test('intervening holds, commands, partial requests and detached replies stay unverified',()=>{
  for(const change of [
    f=>f.commands.splice(2,0,{...f.commands[1],completed:0}),
    f=>f.commands.splice(2,0,{cmd:{op:'walk_route'}}),
    f=>f.commands[1].cmd.count=6,
    f=>delete f.files['bench-previous'],
    f=>f.files['bench-previous'].trams.time.pending={},
    f=>f.files['bench-previous'].random_streams.session.state++,
    f=>delete f.files['bench-arrival'].batch.post_tick_foot_probes,
    f=>f.rows[1][0].throttle=0,
    f=>delete f.files['bench-previous'].satnav.nearest_path
  ]){
    const f=footFixture();change(f);
    assert.equal(observe(f).observable,false,String(change));
    assert.throws(()=>verify(f,'pilot'));
  }
});

const lines=(d,k)=>readFileSync(join(d,k+'.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
const json=(d,k)=>JSON.parse(readFileSync(join(d,k+'.json'),'utf8'));
const old=process.env.SOP_R1180A,ground=process.env.SOP_R1198A;
test('all six R1180A picked endpoints hide the penultimate frame',{skip:!old},()=>{
  for(const [name,end,holds] of [
    ['samplepairedfoot-1797620212737',2964,38],['samplepilotfoot-1797620106885',2964,43],
    ['samplepairedfoot-1797622224497',3024,37],['samplepilotfoot-1797622118213',2964,46],
    ['samplepairedfoot-1797624054113',3023,34],['samplepilotfoot-1797624155347',2965,41]
  ]){
    const d=join(old,name),result=footDecisionWindow(lines(d,'actual-commands'),lines(d,'actual-controls'),
      undefined,json(d,'bench-arrival'));
    assert.equal(result.reason,'penultimate frame inside final batch');
    assert.equal(result.holds,holds);
    assert.equal(result.reportedEvent,'picked');
    assert.equal(result.firstFrame,end-5);
    assert.equal(result.endpoint,end);
    assert(!result.probePresent&&!result.observable);
  }
});

test('R1198A t163–164 is an adjacent observed pair but no picked arrival',{skip:!ground},()=>{
  const d=join(ground,'footgroundreplay-1797649385810'),commands=lines(d,'actual-commands');
  const end=commands.findIndex(x=>x.tick===164&&x.completed===1);
  const result=footDecisionWindow(commands.slice(0,end+1),lines(d,'actual-controls').slice(0,164),
    json(d,'junction-163'),json(d,'junction-164'));
  assert.equal(result.reason,'missing live nearest_path');
  assert(result.adjacent&&result.probePresent&&!result.observable);
  assert.equal(result.reportedEvent,null);
});

test('only completed frames remain adjacent across a hold or status, for either role',()=>{
  for(const kind of ['hold','status'])for(const role of ['original','pilot']){
    const f=footFixture(),gap={...f.commands[1],completed:0};
    if(kind==='status'){gap.cmd={op:'status'};delete gap.completed;}
    f.commands.splice(2,0,gap);
    const result=observe(f);
    assert(result.framesAdjacent&&!result.adjacent&&!result.observable);
    assert.deepEqual(result.intervening,[gap.cmd.op]);
    assert.throws(()=>verify(f,role),/missing adjacent arrival commands/);
    gap.tick++;
    assert.equal(observe(f).framesAdjacent,false);
    gap.tick--;
    f.files['bench-arrival'].trams.time.pending={completed:0,steps:1};
    assert.equal(observe(f).framesAdjacent,false);
    f.files['bench-arrival'].trams.time.pending=null;
    f.rows[1][0].throttle=0;
    assert.equal(observe(f).framesAdjacent,false);
  }
});

test('matching null controls cannot establish a completed frame pair',()=>{
  for(const i of [1,2]){
    const f=footFixture(),s=f.files[i===1?'bench-previous':'bench-arrival'];
    f.rows[i][0]=s.batch.controls_draws_state[0][0]=null;
    const result=observe(f);
    assert(!result.framesAdjacent&&!result.adjacent&&!result.observable);
    assert.equal(result.reason,'missing step controls');
    for(const role of ['original','pilot'])assert.throws(()=>verify(f,role),/missing arrival control/);
  }
});

test('R1195A t163 obstacle is a single step without a retained adjacent decision pair',
  {skip:!process.env.SOP_R1195A},()=>{
    for(const run of ['footatomiccontrol-1797644749960','footatomicreplay-1797644857442']){
      const dir=join(process.env.SOP_R1195A,run),commands=lines(dir,'actual-commands');
      const end=commands.findIndex(x=>x.tick===164&&x.completed===1);
      const segment=commands.slice(end-4,end+1);
      assert.deepEqual(segment.map(x=>x.tick),[160,161,162,163,164]);
      assert(segment.every(x=>x.cmd.op==='step'&&x.cmd.count===1&&x.completed===1));
      assert.equal(commands.filter(x=>x.completed===0).at(-1).tick,137);
      assert(!existsSync(join(dir,'junction-163.json')));
      const axes=lines(dir,'axes'),hit=axes.find(x=>x.tick===163);
      assert.deepEqual(hit.ground.from,hit.ground.to);
      for(const axis of ['x','y'])assert(hit.ground[axis].cell_doorstep.some(([cell,door])=>cell===255&&door));
      const result=footDecisionWindow(commands.slice(0,end+1),lines(dir,'actual-controls').slice(0,164),
        undefined,json(dir,'junction-164'));
      assert.equal(result.holds,10);
      assert.equal(result.reason,'missing previous live foot step');
      assert(!result.observable);
      assert.equal(result.reportedEvent,null);
      assert.equal(json(dir,'junction-405').satnav.arrivals,0);
    }
  });

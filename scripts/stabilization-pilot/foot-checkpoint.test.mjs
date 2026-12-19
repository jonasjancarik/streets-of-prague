import test from 'node:test';
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {diagnoseFoot,blockedSegment,pickedArrival} from './foot-checkpoint.mjs';

const root=process.env.SOP_R1192A,old=process.env.SOP_R1180A,aligned=process.env.SOP_R1187A;
const gate=()=>join(root,'footgatecontrol-1797639576152');
const successful=()=>join(old,'samplepilotfoot-1797620106885');
const lines=(dir,name)=>readFileSync(join(dir,name+'.jsonl'),'utf8').trimEnd().split('\n').map(line=>JSON.parse(line));

test('picked arrival rejects driving, duplicate events, nearest paths and the 7 m boundary',()=>{
  const point=[-4398.8,1187.7],route={reached:true,nearest_path:false,points:[point]};
  const s={game:{view:'eye',walker:{x:point[0]+1,y:point[1],flight:null},driving:false,
    paused:false,boarding:{play:null}},satnav:{walking:true,driving:false,arrivals:1,
    last_arrival:'picked',arrival_notice:{arrival:'picked'},goal:null,target:null}};
  assert(pickedArrival(s,0,route).insideDirectRadius);
  for(const change of [
    x=>x.game.driving=true,x=>x.game.walker.x=point[0]+7,x=>x.satnav.arrivals++,
    x=>x.satnav.last_arrival='nearest',x=>delete x.satnav.arrival_notice,x=>x.satnav.goal={point}
  ]) {
    const bad=structuredClone(s);change(bad);
    assert.throws(()=>pickedArrival(bad,0,route));
  }
  assert.throws(()=>pickedArrival(s,0,{...route,nearest_path:true}));
  assert.throws(()=>diagnoseFoot('absent',()=>{throw Error('missing receipt');}),/missing receipt/);
});

test('R1192A retained route, actual input and both post-step stencils through t405',{skip:!root},()=>{
  const r=diagnoseFoot(gate());
  assert(r.diagnosticOnly&&r.exercised&&!r.arrived);
  assert.equal(r.preJunction.tick,160);
  assert.equal(r.preJunction.revision,41);
  assert.equal(r.routes.length,1);
  assert.equal(r.routes[0].tick,0);
  assert.equal(r.freshJunctionRoute,'unobserved');
  assert.deepEqual(r.target,[-4470.07,1246.51]);
  const x=r.postTick;
  assert.equal(x.firstY,152);
  assert.equal(x.lastMoving.tick,162);
  assert.equal(x.lastMoving.command.tick,161);
  assert.deepEqual(x.lastMoving.command.cmd.input,{throttle:.8,run:true});
  assert.equal(x.firstBoth,163);
  assert.equal(x.turn.tick,164);
  assert.equal(x.stationary,243);
  assert.deepEqual(x.lastMoving.to,r.position);
  assert.equal(x.finalTick,405);
  assert.equal(x.rng.draws,458503);
  assert(x.distance>115);
});

test('missing samples, changed controls, stale revisions and incomplete cells fail closed',{skip:!root},()=>{
  const axes=lines(gate(),'axes'),samples=lines(gate(),'trial/source');
  for(const change of [
    (a,s)=>s[162].effective.throttle=0,
    (a,s)=>s[163].world.driving=true,
    (a,s)=>s[165].inputs.shift(),
    a=>a.splice(62,1),
    a=>a[63].ground.x.cell_doorstep[4]=null,
    a=>a[64].ground.y.cell_doorstep[1]=[0,false],
    a=>a[64].ground.x.fence=true,
    a=>a[64].revision++,
    a=>a.at(-1).satnav.arrivals++
  ]) {
    const a=structuredClone(axes),s=structuredClone(samples);
    change(a,s);
    assert.throws(()=>blockedSegment(a,s,41,0));
  }
});

test('both streaming rejections are before the walking gate',{skip:!root},()=>{
  const baseline=diagnoseFoot(gate());
  for(const suffix of ['1797639678803','1797639749469']) {
    const r=diagnoseFoot(join(root,'footgatereplay-'+suffix));
    assert(!r.exercised&&!r.arrived);
    assert.equal(r.difference.expected,baseline.initialStreaming);
    assert.notEqual(r.initialStreaming,baseline.initialStreaming);
    assert.equal(r.postTick,undefined);
  }
});

test('aligned L1 obstruction has the same controls but lacks R1192A step probes',{skip:!aligned||!root},()=>{
  const dir=join(aligned,'alignedpilotfoot-1797627750941');
  const r=diagnoseFoot(dir),a=lines(dir,'trial/effective'),b=lines(gate(),'trial/effective');
  assert.equal(r.level,'L1');
  assert.equal(r.postTick,null);
  assert.equal(r.routes[0].revision,40);
  assert.equal(r.frames,405);
  assert.deepEqual(a.map(x=>x.controls),b.map(x=>x.controls));
  assert.equal(a.findIndex((x,i)=>x.rng.state!==b[i].rng.state),26);
});

test('independent R1180A arrival has its own fresh route at t164',{skip:!old},()=>{
  const r=diagnoseFoot(successful());
  assert(r.exercised&&r.arrived);
  assert.equal(r.level,'L1');
  assert.equal(r.frames,2964);
  assert(r.arrival.metres<7&&!r.arrival.insideDirectRadius);
  const fresh=r.routes.find(x=>x.tick===164);
  assert.deepEqual(fresh.from,[-4475.224202684726,1274.585539608232]);
  assert.deepEqual(fresh.first,[-4496.956601047202,1270.4587135792167]);
  assert.equal(fresh.revision,38);
  assert.equal(r.junctionOrbit.yaw,-1.5717981861043193);
});

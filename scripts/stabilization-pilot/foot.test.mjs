import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { journeys,prepareFootMap } from './journeys.mjs';
import { audit } from './audit.mjs';
import { checkArrival } from './oracle.mjs';

function status(view='eye',available=true) {
  return {game:{view,paused:false,driving:false,boarding:{play:null}},
    start_screen:{open:false},restoring:false,save:{busy:false},ground_ready:true,
    physics:{ready:true,r2_ready:true},navigation_map:{active:false,available},
    satnav:{goal:null,walking:view==='eye'},progress:{clock:133200},
    trams:{epoch:1,runtime:{vehicle:null},time:{world_steps:0,real_frames:0,pending:null}},
    random_streams:{session:{seed:11,draws:33211,state:1570202013}}};
}

function driver(initial,...samples) {
  const commands=[];
  return {commands,config:{destination:'Bozděchova'},stage(){},
    async call(cmd){commands.push(cmd);return initial},
    async poll(predicate,ms){
      assert.equal(ms,15000);
      while(samples.length) {
        const s=samples.shift();
        if(predicate(s)) return s;
      }
      throw Error('status deadline');
    }};
}
const query={op:'status'},eye={op:'view',view:'eye'};
test('map availability precedes one ordinary eye input and walking confirmation',async()=>{
  const ready=status(),c=driver(status('third',false),status('third'),status('third'),ready);
  assert.equal(await prepareFootMap(c),ready);
  assert.deepEqual(c.commands,[query,eye]);
  const wrapped=driver(ready);
  assert.equal(await prepareFootMap(wrapped),ready);
  assert.deepEqual(wrapped.commands,[query]);
});

test('readiness timeout, unavailable walking and wrong views cannot open map',async()=>{
  for(const [c,pattern] of [
    [driver(status('third',false)),/status deadline.*"available":false/],
    [driver(status('third'),status('third')),/status deadline.*"view":"third"/],
    [driver({...status(),satnav:{goal:null,walking:false}}),/status deadline.*"walking":false/],
    [driver(status('overhead')),/unexpected foot view/],
    [driver(status('eye',null)),/status deadline/],
  ]) {
    await assert.rejects(journeys.foot(c),pattern);
    assert(!c.commands.some(cmd=>cmd.op==='map'));
  }
});
test('readiness cannot hide changed simulation state',async()=>{
  for(const change of [s=>s.trams.time.real_frames++,s=>s.trams.time.world_steps++,
    s=>s.trams.epoch++,s=>s.progress.clock++,s=>s.random_streams.session.draws++]) {
    const s=status();change(s);
    await assert.rejects(prepareFootMap(driver(status('third'),s)),/readiness changed/);
  }
});

const root=process.env.SOP_R1180A;
test('preserved R1180A taxi, tram and pedestrian failures and independent foot arrivals',
  {skip:!root},async()=>{
    assert.equal(audit('pilotloss',join(root,'pilottaxi-1797619221391')).qualification,false);
    assert.equal(audit('pilottram',join(root,'pilottram-1797619353402'),
      join(root,'pairedtram-1797619642664')).matchedRows,242);
    const tow=audit('towtram',join(root,'samplepilottram-1797622326361'));
    assert.equal(tow.lastCompleted.realFrames,15314);
    assert.equal(tow.retirement.removal.scene_step,15315);
    assert.equal(tow.retirement.removal.standing_seconds,60.5);
    assert.equal(tow.accrued,240);
    assert.deepEqual(tow.stops.map(x=>x.name),['Švandovo divadlo','Újezd']);
    assert.equal(tow.qualification,false);
    const jiri=audit('jiripilot',join(root,'jiripilot-1797621421534'));
    assert.equal(jiri.lastCompleted.realFrames,21211);
    assert.equal(jiri.owner.fire.credit,21212);
    assert.deepEqual(jiri.owner.people,[1,21212]);
    assert.equal(jiri.qualification,false);
    const crowd=audit('crowdtram',join(root,'samplepilottram-1797620919081'));
    assert.equal(crowd.lastCompleted.realFrames,9765);
    assert.deepEqual(crowd.owner.scope,[1,9766]);
    assert.equal(crowd.qualification,false);
    const read=(dir,file)=>JSON.parse(readFileSync(join(root,dir,file+'.json'),'utf8'));
    const pilot='pilotfoot-1797619405111',paired='pairedfoot-1797619571632';
    const failed=read(pilot,'trial/failed-state'),stalled=read(paired,'last');
    assert.match(read(pilot,'result').error,/Map is unavailable/);
    assert.equal(failed.navigation_map.available,false);
    assert.equal(failed.trams.time.world_steps,0);
    assert.match(read(paired,'result').error,/satnav.walking/);
    assert.equal(stalled.trams.time.world_steps,600);
    assert.equal(stalled.game.view,'third');
    assert.equal(stalled.satnav.walking,false);
    assert.equal(stalled.satnav.plans,0);
    const point=[-4398.8,1187.7];
    assert.deepEqual(stalled.satnav.goal.point,point);
    for(const dir of ['samplepilotfoot-1797620106885','samplepairedfoot-1797620212737']) {
      const wrapped=read(dir,'live'),c=driver(wrapped);
      await prepareFootMap(c);
      assert.deepEqual(c.commands,[query]);
      const unprepared=driver(read(dir,'bench-ready'),wrapped);
      await prepareFootMap(unprepared);
      assert.deepEqual(unprepared.commands,[query,eye]);
      const walking=read(dir,'bench-walking');
      assert.deepEqual(walking.satnav.goal.point,point);
      assert.equal(walking.satnav.goal.name,'Bozděchova');
      assert(walking.satnav.walking && walking.satnav.shown && !walking.satnav.hold);
      checkArrival(read(dir,'bench-arrival'),point,walking.satnav.arrivals);
    }
  });

import test from 'node:test';
import assert from 'node:assert/strict';
import {passed,pilotDigest,summary} from './rust-tram-series.mjs';

const pilot_sha256=pilotDigest();

function run(i,change={}){
  const first=i%2?38:0;
  return summary(String(i),{
    binary_sha256:'compiled',pilot_sha256,lines_sha256:'timetable',bank:'city',line:9,
    phase:'complete',daylight:i<4,auto_unchanged:true,
    departure:{direction:first?'to_repy':'to_spojovaci',minute:[485,990,1350][Math.floor(i/2)]},
    calls:Array.from({length:38},(_,k)=>({halt:first+k,served:true,missed:false,arrival_s:12})),
    served:38,missed:0,incidents:0,overspeed_s:0,last_delta_s:12,
    assistance:{reports:0,tows:0,waiting_s:0},
    traffic_holds:{total_s:43.1,longest_s:24,before:'Anděl'},...change,
  });
}
test('peak includes riders already aboard before other doors finish unloading',()=>{
  const calls=[{aboard:16},{aboard:14}];
  assert.equal(run(0,{calls,meters:{peak:17}}).peak,17);
  assert.equal(run(0,{calls}).peak,16);
});

test('require independent completed trips both ways by day and night on one build',()=>{
  const rows=Array.from({length:6},(_,i)=>run(i));
  assert.match(pilot_sha256,/^[a-f0-9]{64}$/);
  assert(passed(rows));
  assert(!passed(rows.map(row=>({...row,pilot:undefined}))));
  assert(!passed([...rows.slice(0,5),run(5,{pilot_sha256:'changed'})]));
  for(const change of [{binary_sha256:'other'},{lines_sha256:'old'},{bank:'elsewhere'},
    {calls:[]},{last_delta_s:10},{incidents:1},{missed:1},{overspeed_s:0.01},{traffic_holds:null},
    {daylight:true},{auto_unchanged:false},{incomplete:true},{dispatch_drill:true}]){
    assert(!passed([...rows.slice(0,5),run(5,change)]));
  }
  assert(!passed(rows.slice(1)));
  assert(!passed([...rows,rows[0]]));
  assert(!passed([...rows.slice(0,5),run(6)]));
});
test('reported obstructions always disqualify an otherwise complete duty',()=>{
  const rows=Array.from({length:5},(_,i)=>run(i));
  for (const assistance of [undefined,{}, {reports:1,tows:0,waiting_s:61},
    {reports:1,tows:1,waiting_s:106}, {reports:0,tows:1,waiting_s:0}, {reports:0,tows:0,waiting_s:1}]){
    const r=run(5,{assistance});
    assert(!passed([...rows,r]));
    assert.deepEqual([r.reports,r.tows,r.excused_s,r.arrival_s],
      [assistance?.reports,assistance?.tows,assistance?.waiting_s,12]);
  }
});
test('a failed handover keeps the delay evidence without using the previous departure as arrival',()=>{
  const r=summary('blocked',{incomplete:true,direction:'back',wetNight:false,
    traffic_holds:{total_s:167,longest_s:150,before:'Biskupcova'}},[
    {kind:'service',duty:{served:6,missed:0,overspeed_s:0,timing:{last_delta_s:13}},load:{aboard:5}},
    {kind:'notice',crime:'wreck'},{kind:'blocked'},
  ]);
  assert.equal(r.ok,false);
  assert.deepEqual([r.arrival_s,r.served,r.incidents,r.peak,r.held_s,r.longest_s,r.before],
    [undefined,6,1,5,167,150,'Biskupcova']);
  assert.equal(summary('unfinished',{incomplete:true}).minute,undefined);
});
test('an incident after reaching the terminus keeps the actual arrival and fails the run',()=>{
  const record={incomplete:true,direction:'out',afternoon:true};
  const terminal={kind:'service',halt:37,arrival_s:116,duty:{served:38,timing:{last_delta_s:131}}};
  const r=summary('handover',record,[{kind:'notice',crime:'wreck'},terminal,{kind:'handed-back'}]);
  assert.equal(r.arrival_s,116);
  assert.equal(r.incidents,1);
  assert.equal(r.ok,false);
  assert.equal(summary('short',record,[{...terminal,halt:36}]).arrival_s,undefined);
  assert.equal(summary('old',record,[{...terminal,arrival_s:undefined}]).arrival_s,undefined);
  assert.equal(summary('opposite',{...record,direction:'back'},[terminal]).arrival_s,undefined);
  assert.equal(summary('opposite',{...record,direction:'back'},[{...terminal,halt:75}]).arrival_s,116);
});

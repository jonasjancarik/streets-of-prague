import test from 'node:test';
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {matchPrefixTapes,matchTramSnapshot,tramPrefix} from './tram-prefix.mjs';

const fourth={commands:4,batches:3,samples:2},fifth={commands:6,batches:4,samples:3};
function fixture(){
  const commands=['step','step','mission','step','tram','step'].map(op=>({cmd:{op}}));
  const effective=[1,2,3].map(i=>({index:i-1,controls:{throttle:1},rng:{draws:i}}));
  const source=[{index:0},...effective.map((e,i)=>({...structuredClone(e),index:i+1}))];
  const attempts=[0,1,3,5].map((command,i)=>({command,offset:Math.max(0,i-1),
    completed:i===0?0:1,pending:i===0?{owner:'police'}:null,rng:{draws:i}}));
  return {commands,effective,source,'batch-trace':attempts};
}
const rows=x=>name=>x[name].map(row=>JSON.stringify(row));
const baseline=rows(fixture());

test('a divergence after door four cannot invalidate four or prove five',()=>{
  const trial=fixture();
  matchPrefixTapes(fifth,baseline,rows(trial));
  trial.source[3].rng.draws++;
  matchPrefixTapes(fourth,baseline,rows(trial));
  assert.throws(()=>matchPrefixTapes(fifth,baseline,rows(trial)),/different source row 3/);
  const stopped=fixture();
  for(const name of Object.keys(stopped)) stopped[name].pop();
  matchPrefixTapes(fourth,baseline,rows(stopped));
  assert.throws(()=>matchPrefixTapes(fifth,baseline,rows(stopped)),/missing commands/);
});

test('each recorded row matters including initial sample and retained zero-frame attempt',()=>{
  for(const change of [
    x=>x.commands[2].cmd.action='cancel',x=>x.effective[0].controls.throttle=0,
    x=>x.source[0].index++,x=>x.source[2].index++,x=>x['batch-trace'].shift(),
    x=>x['batch-trace'][0].pending.owner='fire',x=>x['batch-trace'][0].rng.draws++,
    x=>x['batch-trace'][1].offset++
  ]){
    const trial=fixture();change(trial);
    assert.throws(()=>matchPrefixTapes(fourth,baseline,rows(trial)),/different/);
  }
  for(const name of Object.keys(fixture())){
    const trial=fixture();trial[name]=[];
    assert.throws(()=>matchPrefixTapes(fourth,baseline,rows(trial)),/missing/);
  }
  assert.throws(()=>matchPrefixTapes({...fourth,batches:1},baseline,baseline),/counts/);
});

const root=process.env.SOP_R1192A;
test('R1192A independent replay reaches fourth only and still fails reload',{skip:!root},()=>{
  const a=join(root,'tramgatecontrol-1797636973898','trial');
  const b=join(root,'tramgatereplay-1797638276796','trial');
  const report=tramPrefix(a,b);
  assert.equal(report.longest,'before-fourth-doors',report.blocker);
  assert.deepEqual(report.verified,[{name:report.longest,tick:20437,commands:20651,batches:20633,
    frames:20437,stop:'Malostranské náměstí',served:3,accrued:288}]);
  assert.match(report.blocker,/before-fifth-doors/);
  assert.deepEqual(report.failure,{stage:'reload',tick:25522});
  assert.equal(report.continuationVerified,false);
  assert.equal(report.qualification,false);
  assert.equal(tramPrefix(a,a).longest,null);
  assert.equal(tramPrefix(b,a).longest,null);
});

test('matching public marks cannot hide changed native pre-door evidence',{skip:!root},()=>{
  const read=name=>JSON.parse(readFileSync(join(root,'tramgatecontrol-1797636973898','trial',name+'.json'),'utf8'));
  const m=read('result').marks[8],s=read('8-before-fourth-doors');
  for(const change of [
    x=>x.replay_checkpoint.draw_order_sha256='0'.repeat(64),
    x=>x.physics.held_source_prefix=true,x=>x.random_streams.session.draws++,
    x=>x.trams.runtime.passengers.doors=true,x=>x.taxi_mission.runtime.run++,
    x=>x.navigation.tiles[0].generation++,x=>x.physics.scene.static_colliders++,
    x=>x.replay_checkpoint.pending_input=true,x=>x.trams.time.pending={tick:20438}
  ]){
    const altered=structuredClone(s);change(altered);
    assert.throws(()=>matchTramSnapshot(m,s,altered),String(change));
  }
});

import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,existsSync} from 'node:fs';
import {join} from 'node:path';
import {bindWallet,replayWallet,compareWallet} from './benchmark.mjs';
import {receipt} from './pilot.mjs';
import {assertTaxiControl} from './taxi-checkpoint.mjs';
import {traceSnapshot} from './trace.mjs';
import {walletObservations} from './wallet-observations.mjs';

// The benchmark's 45 Kč journey with an accelerated frame and a held pad
// attempt. Journal counters are fixture observations, including quiet tails.
function taxiFixture(){
  const route={pickupEdge:'edge',pickupStation:45,destination:0};
  const agent={firm:'Zipp',id:{slot:73,generation:2},x:0,y:0,stop_edge:'edge',stop_station:45,
    fare:45,final:true,left:1};
  const history=[],tape=[];
  for(let frame=1;frame<=130;frame++){
    const phase=frame===1?'Menu':frame<4?'Coming':frame<6?'Waiting':frame<10?'Riding':'Off';
    const tick=frame+(frame>=8?3:0);
    history.push({frame,tick,epoch:1,rng:{seed:11,state:11,draws:0},phase,id:frame>1&&frame<10?agent.id:null,
      metres:frame>=6&&frame<10?frame-6:0,destination:frame>=7&&frame<10?0:null,
      money:frame<10?10000:9955,changes:frame===10?[{kind:'taxi',delta:-45}]:[]});
    tape.push([{throttle:0},0,11]);
  }
  function at(frame){
    const row=history[frame-1];
    return {wallet_sequence:frame<10?7:8,pause_menu:{scene_epoch:1},trams:{time:{world_steps:row.tick,real_frames:frame,pending:null}},
      random_streams:{session:{...row.rng}},progress:{money:row.money,clock:133200+row.tick/60},
      batch:{requested:1,completed:1,reason:'complete',dt:1/60,controls_draws_state:[structuredClone(tape[frame-1])]},
      game:{walker:{x:1,y:0},driving:false,boarding:{play:null}},
      taxi:{state:row.phase,agent:row.id?structuredClone(agent):null,wait:70,destination:row.destination,
        metres:row.metres,scale:1,note:row.phase==='Off'?'Zipp   45 Kč   Arrived':''}};
  }

  const stages={called:at(2),kerb:at(4),approach:at(5),seated:at(6),choice:at(7),
    terminal:at(9),exit:at(10),walk:at(130)};
  const physics=steps=>({scene:{epoch:1,steps},held_source_prefix:false});
  const initial={wallet_sequence:7,pause_menu:{scene_epoch:1},physics:physics(0),taxi:{state:'Off'},
    random_streams:{session:{seed:11,state:11,draws:0}},progress:{money:10000},
    trams:{time:{real_frames:0,world_steps:0,pending:null}}};
  const commands=[],attempts=[];
  let start=0;
  for(const end of [2,2,3,4,5,6,7,9,10,130]){
    const s=at(end),tick=s.trams.time.world_steps,completed=end-start;
    const cmd=(completed===0||end===3)?{op:'pad_step',count:1,buttons:[]}:
      {op:'step',dt:1/60,count:completed,input:{}};
    s.physics=physics(tick);
    Object.assign(s.batch,{completed,requested:cmd.count,controls_draws_state:tape.slice(start,end)});
    if(!completed){
      s.trams.time.pending={completed:0,steps:1};
      s.batch.reason='preparing';
    }
    const index=commands.length;
    commands.push({cmd:structuredClone(cmd),epoch:1,tick,frames:end,completed});
    s.wallet_sequence=end<10?7:8;
    s.batch.wallet_frames=history.slice(start,end).map(row=>({...row,sequence:row.frame<10?7:8}));
    s.batch.wallet_tail={sequence:s.wallet_sequence,changes:[]};
    attempts.push({index,cmd,s});
    start=end;
  }
  return {input:{initial,commands,tape,route,stages},attempts,history};
}

test('complete step and pad observations feed the benchmark payment validator',()=>{
  const {input,attempts,history}=taxiFixture();
  const result=walletObservations(input,attempts);
  assert.deepEqual(result.history,history);
  assert.equal(result.proof.paid,45);
  assert.equal(result.proof.payment.through,130);
});

test('reject absent, reordered, foreign and detached attempts or data',()=>{
  for(const mutate of [
    (a,c)=>delete c.initial.wallet_sequence,
    a=>a.splice(1,1),
    a=>a.push(a[1]),
    a=>a.reverse(),
    a=>delete a[1].s.batch.wallet_tail,
    a=>a[1].cmd.buttons.push('A'),
    a=>a[2].index--,
    a=>a[2].s.physics.scene.epoch++,
    a=>a[2].s.progress.money++,
    a=>a[3].s.taxi.metres++,
    a=>a[3].s.batch.wallet_frames[0].epoch++,
    a=>a[7].s.batch.wallet_frames[0].rng.draws++,
    a=>a[7].s.batch.wallet_frames[0].tick++,
    a=>a[7].s.batch.wallet_frames[0].frame++,
    a=>a[9].s.batch.wallet_frames.splice(0,1),
    a=>delete a[9].s.batch.wallet_frames[20].changes,
    a=>delete a[9].s.batch.wallet_frames[20].metres,
    a=>a[8].s.batch.wallet_frames[0].changes=[],
    a=>a[8].s.batch.wallet_frames[0].changes[0].kind='fine',
    a=>a[9].s.batch.wallet_frames[1].sequence+=2,
    a=>a[1].s.batch.wallet_tail.sequence+=2,
    (a,c)=>c.tape[0]=[{throttle:1},0,11]
  ]){
    const {input,attempts}=taxiFixture();
    mutate(attempts,input);
    assert.throws(()=>walletObservations(input,attempts),undefined,String(mutate));
  }
});

test('ordered writes in a held attempt survive through the next frame even at equal net cost',()=>{
  const {input,attempts}=taxiFixture();
  attempts[1].s.wallet_sequence=8;
  attempts[1].s.batch.wallet_tail={changes:[{kind:'taxi',delta:-45}],sequence:8};
  attempts[1].s.progress.money=9955;
  attempts[2].s.batch.wallet_frames[0].changes=[{kind:'refund',delta:45}];
  for(const a of attempts.slice(2)){
    a.s.wallet_sequence+=2;
    a.s.batch.wallet_tail.sequence+=2;
    for(const frame of a.s.batch.wallet_frames)frame.sequence+=2;
  }
  assert.throws(()=>walletObservations(input,attempts),/wrong taxi transaction history at 3/);
});

test('balance-only and truncated journals cannot prove a single payment',()=>{
  const {input,attempts}=taxiFixture();
  const exit=attempts[8].s.batch.wallet_frames[0];
  exit.sequence+=2;
  attempts[8].s.wallet_sequence+=2;
  attempts[8].s.batch.wallet_tail.sequence+=2;
  for(const frame of attempts[9].s.batch.wallet_frames)frame.sequence+=2;
  attempts[9].s.wallet_sequence+=2;
  attempts[9].s.batch.wallet_tail.sequence+=2;
  assert.throws(()=>walletObservations(input,attempts),/missing or duplicate wallet writes/);
  exit.changes.push({kind:'refund',delta:45},{kind:'taxi',delta:-45});
  assert.throws(()=>walletObservations(input,attempts),/wrong taxi transaction history at 10/);
  delete attempts[8].s.batch.wallet_frames;
  assert.throws(()=>walletObservations(input,attempts),/incomplete wallet batch/);
});

test('a partial batch keeps its completed balance separate from pending status',()=>{
  const {input,attempts}=taxiFixture();
  const a=attempts[0];
  a.s.batch.requested=a.cmd.count=input.commands[0].cmd.count=3;
  a.s.batch.reason='preparing';
  a.s.trams.time.pending={completed:0,steps:1};
  assert.equal(walletObservations(input,attempts).proof.paid,45);
  a.s.wallet_sequence=8;
  a.s.batch.wallet_tail={changes:[{kind:'taxi',delta:-45}],sequence:8};
  a.s.progress.money=9955;
  attempts[1].s.wallet_sequence=9;
  attempts[1].s.batch.wallet_tail={changes:[{kind:'refund',delta:45}],sequence:9};
  for(const later of attempts.slice(2)){
    later.s.wallet_sequence+=2;
    later.s.batch.wallet_tail.sequence+=2;
    for(const frame of later.s.batch.wallet_frames)frame.sequence+=2;
  }
  assert.throws(()=>walletObservations(input,attempts),/wrong taxi transaction history at 3/);
});

test('R1180A Platnéřská balance snapshots lack an owner journal baseline',
  {skip:!process.env.SOP_R1180A},()=>{
    const root=join(process.env.SOP_R1180A,'platnerpilot-1797623333163');
    const read=k=>JSON.parse(readFileSync(join(root,'bench-'+k+'.json'),'utf8'));
    const initial=read('ready'),exit=read('exit');
    assert.equal(initial.progress.money-exit.progress.money,50);
    assert.equal(existsSync(join(root,'bench-wallet.json')),false);
    assert.throws(()=>walletObservations({initial},[]),/missing initial wallet/);
  });

test('native zero-start and separate full hold retain sequence through quiet drains',()=>{
  const {input,attempts}=taxiFixture();
  input.initial.wallet_sequence=0;
  for(const s of Object.values(input.stages))s.wallet_sequence-=7;
  for(const {s} of attempts){
    s.wallet_sequence-=7;
    s.batch.wallet_tail.sequence-=7;
    for(const row of s.batch.wallet_frames)row.sequence-=7;
  }
  const hold=attempts[1].s;
  attempts[1].s=null;
  assert.throws(()=>walletObservations(input,attempts),/missing wallet reply 1/);
  const proof=walletObservations(input,attempts,index=>{
    assert.equal(index,1);
    return hold;
  }).proof;
  assert.equal(proof.paid,45);
  assert.throws(()=>walletObservations(input,attempts,()=>attempts[0].s),/detached wallet hold/);
});

test('native refused drains, unsafe counts and detached journal copies fail closed',()=>{
  for(const change of [
    (a,c)=>c.sequence=0,
    a=>delete a[1].s.wallet_sequence,
    a=>a[8].s.wallet_sequence++,
    a=>a[8].s.batch.wallet_frames[0].sequence=Number.MAX_SAFE_INTEGER+1,
    a=>a[0].s.batch.wallet_frames[0].changes=null,
    a=>Object.assign(a[8].s.batch.wallet_frames[0],{sequence:null,changes:null}),
    a=>a[1].s.batch.wallet_tail={sequence:null,changes:null},
    a=>a[1].s.batch.wallet_tail.changes=null,
    a=>a[0].frames=[],
    a=>a[1].tail={sequence:9,changes:[]},
    a=>{delete a[1].s.batch.wallet_frames;a[1].frames=[];},
    a=>{delete a[1].s.batch.wallet_tail;a[1].tail={sequence:7,changes:[]};}
  ]){
    const {input,attempts}=taxiFixture();
    change(attempts,input);
    assert.throws(()=>walletObservations(input,attempts),undefined,String(change));
  }
});

test('a taxi debit in the preceding pending tail cannot impersonate a settled automatic exit',()=>{
  const {input,attempts}=taxiFixture(),prior=attempts[7],exit=attempts[8].s;
  input.commands[7].cmd.count=prior.cmd.count=prior.s.batch.requested=3;
  prior.s.batch.reason='preparing';
  prior.s.trams.time.pending={completed:0,steps:1};
  prior.s.wallet_sequence=8;
  prior.s.progress.money=9955;
  prior.s.batch.wallet_tail={sequence:8,changes:exit.batch.wallet_frames[0].changes};
  exit.batch.wallet_frames[0].changes=[];
  assert.throws(()=>walletObservations(input,attempts),/detached wallet boundary terminal/);
});

test('settlement and stable walk require the observed counters and exit note',()=>{
  for(const name of ['terminal','exit','walk']){
    const {input,attempts}=taxiFixture();
    input.stages[name].wallet_sequence+=2;
    assert.throws(()=>walletObservations(input,attempts),new RegExp('detached wallet boundary '+name));
  }
  const {input,attempts}=taxiFixture();
  attempts[8].s.taxi.note='Zipp   45 Kč';
  assert.throws(()=>walletObservations(input,attempts),/different observed exit note/);
});

// Reduce the R1220A terminal observations to the held-pad fixture's clock.
function reducedWallet(){
  const {input,attempts}=taxiFixture();
  const id={slot:13,generation:1};
  for(const s of [...Object.values(input.stages),...attempts.map(a=>a.s)]){
    if(s.taxi.agent)s.taxi.agent.id=id;
    if(s.taxi.metres===3){s.taxi.metres=230.54434001314388;s.taxi.agent.fare=50;}
    if(s.progress.money===9955){
      s.progress.money=9950;
      s.taxi.note='Zipp   50 Kč   Arrived';
    }
    for(const row of s.batch.wallet_frames??[]){
      if(row.id)row.id=id;
      if(row.metres===3)row.metres=s.taxi.metres;
      if(row.money===9955)row.money=9950;
      if(row.changes.length)row.changes[0].delta=-50;
    }
  }
  const ref=structuredClone({
    inputs:input.commands.map(({cmd},i)=>({cmd,tick:input.commands[i-1]?.tick??0})),
    effective:input.tape.map(([controls,draws,state])=>({controls,rng:{draws,state,seed:11}})),
    receipt:{id,paid:50,destination:0},
    batches:attempts.map(({index,s})=>({command:index,...traceSnapshot(s),taxiFrame:{
      state:s.taxi.state,destination:s.taxi.destination,metres:s.taxi.metres,
      actor:s.taxi.agent,wallet:s.progress.money}}))
  });
  const held=attempts[1].s;
  attempts[1].s=null;
  return {input,attempts,held,ref,run:()=>bindWallet(input,attempts,()=>held,ref).summary};
}

test('equal net debit and completed frames cannot hide native counter or intermediate meter changes',()=>{
  const base=reducedWallet().run();
  assert.equal(base.paid,50);
  compareWallet(base,reducedWallet().run());
  const x=reducedWallet();
  x.input.initial.wallet_sequence++;
  for(const s of [...Object.values(x.input.stages),...x.attempts.map(a=>a.s??x.held)]){
    s.wallet_sequence++;
    if(s.batch.wallet_tail)s.batch.wallet_tail.sequence++;
    for(const row of s.batch.wallet_frames??[])row.sequence++;
  }
  const offset=x.run();
  assert.deepEqual(offset.payment,base.payment);
  assert.throws(()=>compareWallet(base,offset),/initialSequence/);
  const y=reducedWallet();
  y.attempts[7].s.batch.wallet_frames[0].metres+=0.1;
  assert.throws(()=>compareWallet(base,y.run()),/payment/);
});

test('wallet replay rejects detached charge, owner, held drain and RNG despite identical end balance',()=>{
  for(const [mutate,issue] of [
    [x=>x.attempts[8].s.batch.wallet_frames[0].frame--,/wrong wallet frame/],
    [x=>x.ref.batches[7].taxiFrame.actor.id.generation++,/owner or state/],
    [x=>x.held.batch.wallet_tail.sequence++,/unbound wallet drain/],
    [x=>x.ref.batches[1].rng.draws++,/different wallet batch/],
    [x=>x.ref.effective[8].rng.state++,/effective frame/],
    [x=>x.ref.inputs[8].tick--,/wallet command/]
  ]){
    const x=reducedWallet();
    mutate(x);
    assert.throws(x.run,issue);
  }
});

const root1220=process.env.SOP_R1220A;
test('R1220A instrumented uninterrupted wallet binds to actual trial and archived holds',{skip:!root1220},()=>{
  const dir=join(root1220,'platwallet-1797691298501');
  const ref=receipt(join(dir,'trial'),'before-boarding');
  assertTaxiControl(ref);
  assert.equal(ref.readBoundary('before-boarding').trams.time.world_steps,1553);
  assert.equal(ref.marks.at(-1).name,'end');
  const ready=JSON.parse(readFileSync(join(dir,'bench-ready.json'),'utf8'));
  const initial=ref.readBoundary('initial');
  assert.equal(ready.replay_checkpoint.start_synchronized,false);
  assert.equal(initial.replay_checkpoint.start_synchronized,true);
  assert.deepEqual(initial,JSON.parse(readFileSync(join(dir,'live.json'),'utf8')));
  const summary=replayWallet(dir,ref);
  assert.equal(summary.paid,50);
  assert.equal(summary.payment.tick,8633);
  assert.equal(summary.payment.through-summary.payment.frame,120);
  assert.equal(summary.payment.history,'f36e23063b59e087762f6a74dc2ba089fe678d364a0cde6d500603497daeff57');
});

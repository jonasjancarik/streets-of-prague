// Read-only bounded Letná diagnostic. The native debug records describe
// post-solve ownership. Keep world_step distinct from contact_sequence.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {RideObserver,lossSample} from './meter.mjs';
import {unresolved} from './oracle.mjs';

function tramContact(group,actor,epoch,detached){
  const [owner,solve,event]=group;
  assert(group.length===3&&solve.message==='cab solve'&&event.message==='cab tram',
    'missing or ambiguous cab contact');
  const match=/^Contact \{ source: Some\(([^)]+)\), already_solved: false, key: Tram\(TramKey \{ epoch: (\d+), id: \[(\d+), 0\], part: (\d+) \}\), .*?, closing_speed: ([^,]+),/.exec(solve.contact);
  assert(match&&match[1]===actor&&Number(match[2])===epoch,'different solve actor or epoch');
  const tram={epoch,id:Number(match[3]),part:Number(match[4])},speed=Number(match[5]);
  assert(Number.isFinite(speed)&&speed>0);
  const record=event.event;
  assert(record.startsWith('Contact { tram: TramKey { scope: (), epoch: '+epoch+', id: TramId('+tram.id+
    ') }, car: City('+actor+'), contact: Contact { hit: '+match[5]+', '),'different tram event');
  const release=detached?'Some('+actor+')':'None';
  assert(record.includes('impulse: true }, detached: '+release+', mass: '),'unverified detachment');
  return {sequence:owner.contact_sequence,worldStep:owner.world_step,tram,speed,detached};
}

export function lossContact(dir,read=readFileSync){
  const load=name=>read(join(dir,name),'utf8'),json=name=>JSON.parse(load(name+'.json'));
  const observer=new RideObserver();
  for(const name of ['replay-kerb','prior'])observer.observe(json(name));
  const report=observer.loss(json('missing'));
  for(const name of ['postbatch0','postbatch1'])lossSample(report,json(name));
  const result={report,detachment:null,later:null,cause:unresolved,qualification:false};
  try {
    const log=load('native.log').split(/\r?\n/).filter(x=>x.includes('sop_native::cab')||
      x.includes('native test API listening')).map(x=>JSON.parse(x));
    const rows=log.filter(x=>x.target==='sop_native::cab').map(x=>x.fields);
    assert(rows.length,'missing cab solve window');
    const args=json('owner').args,port=args.indexOf('--test-port');
    const launches=log.filter(x=>x.fields.message==='native test API listening');
    assert(port>=0&&launches.length===1&&launches[0].fields.port===Number(args[port+1]),'different launch');
    const {id,before,loss,following,origin}=report;
    const actor='CityActorId { slot: '+id.slot+', generation: '+id.generation+' }';
    assert(before.controlled&&loss.loose&&!loss.controlled&&loss.trafficObserved);
    const groups=[];
    for(const row of rows){
      const last=groups.at(-1);
      if(row.message==='cab ownership'){
        assert(row.id===actor&&Number.isSafeInteger(row.contact_sequence)&&
          row.sequence===row.contact_sequence&&row.world_step+1===row.sequence&&
          (!last||row.sequence===last[0].sequence+1),'unbound cab ownership');
        groups.push([row]);
      }else{
        assert(last&&last[0].sequence===row.contact_sequence,'detached contact sequence');
        last.push(row);
      }
    }
    const change=groups.findIndex(([x])=>!x.controlled);
    assert(change>0&&groups.every(([x],i)=>x.controlled===(i<change)&&x.loose===(i>=change)),
      'missing controlled to loose transition');
    const prior=groups[change-1][0],transition=groups[change][0];
    const observed=load('cab-observations.jsonl').trim().split('\n').map(JSON.parse);
    const owned=observed.findLast(x=>x.agent);
    assert.deepEqual(owned.agent.id,id);
    assert(owned.tick>=before.worldSteps&&owned.tick<=prior.sequence&&
      groups.some(([x])=>x.sequence===owned.tick&&x.controlled),'missing observed ownership');
    assert(before.worldSteps<=prior.world_step&&transition.sequence<=loss.worldSteps&&
      groups.at(-1)[0].sequence>=loss.worldSteps,'transition outside loss interval');
    result.detachment={id,previousSequence:prior.sequence,
      ...tramContact(groups[change],actor,origin.epoch,true)};
    const later=groups.find(([x],i)=>i>change&&x.sequence===following[0].worldSteps);
    assert(later,'missing later contact');
    const contact=tramContact(later,actor,origin.epoch,false);
    const [witness]=following[0].contacts;
    assert.deepEqual(witness.key.Tram,contact.tram);
    assert.equal(witness.closing_speed,contact.speed);
    result.later=contact;
  }catch(error){result.issue=error.message.split('\n')[0];}
  return result;
}

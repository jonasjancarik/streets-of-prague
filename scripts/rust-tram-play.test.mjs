import assert from 'node:assert/strict';
import test from 'node:test';
import {join,resolve} from 'node:path';
import {tramCityArgs} from './rust-tram-play.mjs';

const bank=resolve('prepared city'),profile=resolve('driver profile');
const local=join(bank,'praha_now');
const publicData=resolve(import.meta.dirname,'../public/data/praha_now');
const value=(args,key)=>args[args.indexOf(key)+1];

test('the playable roster has a persistent private profile and no automation flags',()=>{
  const args=tramCityArgs({bank,profile,exists:()=>true});
  assert.equal(value(args,'--start-screen'),'on');
  assert.equal(value(args,'--data'),local);
  assert.equal(value(args,'--assets'),resolve(import.meta.dirname,'../public'));
  assert.equal(value(args,'--save-dir'),profile);
  assert.equal(value(args,'--departures'),local);
  for(const key of ['stream','crowd','traffic','cycles','trams','buses','stop-waiting','police','rapier-r2']){
    assert(args.includes('--'+key),key);
  }
  for(const [key,file] of [['tram-model-cache','tram-services-v2.bin'],['bus-model-cache','bus-service-v1.bin'],
    ['near-traffic-cache','near-traffic-v1.bin'],['stop-bank-cache','stop-bank-v2']]){
    assert.equal(value(args,'--'+key),join(bank,file));
  }
  assert(!args.some(a=>['--resume','--go','--scripted','--mute'].includes(a)||a.startsWith('--test-')));
});

test('older banks use timetable shards from public and keep real platform queues',()=>{
  const exists=path=>path===join(publicData,'bus-timetable-0.json');
  const args=tramCityArgs({bank,profile,exists});
  assert.equal(value(args,'--departures'),publicData);
  assert(args.includes('--stop-waiting'));
  assert(!args.includes('--stop-bank-cache'));
  assert.throws(()=>tramCityArgs({bank,profile,exists:()=>false}),/timetable/);
});

test('the existing passenger relief still resumes at the saved stop without city assets',()=>{
  const args=tramCityArgs({bank,profile,city:false,slot:'hand:100',exists:()=>false});
  assert.equal(value(args,'--resume'),'hand:100');
  assert(!args.includes('--start-screen')&&!args.includes('--buses'));
  assert(args.includes('--trams')&&args.includes('--crowd'));
});

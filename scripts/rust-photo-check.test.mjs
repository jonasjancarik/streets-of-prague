import assert from 'node:assert/strict';
import {test} from 'node:test';
import {waitPhotoEntry} from './rust-photo-check.mjs';

function initial(){return {game:{view:'overhead',paused:false,car:{x:1},walker:{x:2},driving:false,elapsed:0},
  progress:{clock:43200,money:100,health:1},pause_menu:{scene_epoch:2},graphics:{generation:0,last_fault:null,observed_lost:false},
  photo:{active:false,available:false},restoring:false,exit_pending:false,presentation_error:null};}

test('Photo waits only for actual published admission, without ticks or action retries',async()=>{
  const first=initial();let calls=0,waits=0;
  const result=await waitPhotoEntry(async command=>{
    assert.deepEqual(command,{op:'status'});const s=structuredClone(first);s.photo.available=++calls===2;return s;
  },first,async ms=>{assert.equal(ms,50);waits++;});
  assert.equal(result.polls,2);assert.equal(calls,2);assert.equal(waits,2);assert(result.state.photo.available);
});

test('persistent actual admission refusal remains a bounded failure',async()=>{
  const first=initial();let calls=0;
  await assert.rejects(waitPhotoEntry(async()=>{calls++;return structuredClone(first);},first,async()=>{}),/remained unavailable/);
  assert.equal(calls,160);
});

test('an available response cannot hide changed gameplay, time or owner',async()=>{
  for(const mutate of [s=>s.game.walker.x++,s=>s.progress.clock++,s=>s.pause_menu.scene_epoch++,s=>s.graphics.generation++,s=>s.game.paused=true]){
    const first=initial(),changed=structuredClone(first);changed.photo.available=true;mutate(changed);
    await assert.rejects(waitPhotoEntry(async()=>changed,first,async()=>{}));
  }
});

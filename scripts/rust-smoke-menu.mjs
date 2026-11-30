// Real menu actions over the same owned native child as the traffic smoke.
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export async function checkMenu({call,step,shot,mark,profile,audio}) {
  const file=slot=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
  const receipts=[];
  async function choose(index){
    let s=await call({op:'status'});
    for(let i=0;i<5&&s.pause_menu.state.selected!==index;i++)s=await call({op:'pause_menu',action:'down'});
    assert.equal(s.pause_menu.state.selected,index);
    const until=Date.now()+15000;
    while(s.pause_menu.operation==='Saving'&&Date.now()<until){await sleep(30);s=await call({op:'status'});}
    assert.equal(s.pause_menu.operation,'Idle');
  }
  if(!existsSync(file('hand:1'))){
    let s=await call({op:'pause_menu',action:'toggle'});
    const frozen={game:s.game,progress:s.progress};
    await choose(2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;
    while(Date.now()<until){s=await call({op:'status'});if(!s.restoring)break;await sleep(30);}
    assert.equal(s.pause_menu.state.notice,'NoSave');
    assert.deepEqual({game:s.game,progress:s.progress},frozen,'failed load changed the live scene');
    await shot('menu-no-save','third');mark('menu-no-save-retained',s);
    await call({op:'pause_menu',action:'close'});
  }
  async function phase(label){
    let s=await call({op:'pause_menu',action:'toggle'});
    assert(s.pause_menu.state.open&&s.game.paused,'menu failed to own pause');
    const driving=s.game.driving;
    const frozen={game:s.game,progress:s.progress};
    for(let i=0;i<30;i++)s=await step({throttle:1});
    assert.deepEqual({game:s.game,progress:s.progress},frozen,'pause menu advanced gameplay');
    if(audio)assert(!s.audio_context.running);
    await shot(`menu-${label}`,'third');mark(`menu-${label}-paused`,s);
    if(audio){
      s=await call({op:'pause_menu',action:'sound'});
      assert(s.audio_settings.open&&s.pause_menu.state.open&&s.game.paused);
      s=await call({op:'audio_settings',action:'close'});
      assert(!s.audio_settings.open&&s.pause_menu.state.open&&s.game.paused,'nested sound close lost menu pause');
    }
    await choose(1);
    await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;
    while(Date.now()<until){s=await call({op:'status'});if(!s.save.busy)break;await sleep(30);}
    assert(!s.save.busy&&s.save.last_slot==='hand:1'&&s.pause_menu.state.notice==='Saved','menu did not finish its actual manual save');
    const raw=readFileSync(file('hand:1'),'utf8'),saved=JSON.parse(raw);
    const pose=driving?[s.game.car.x,s.game.car.y]:[s.game.walker.x,s.game.walker.y];
    const epoch=s.pause_menu.scene_epoch,serial=s.pause_menu.load_serial,generation=s.graphics.generation;
    s=await call({op:'pause_menu',action:'close'});
    assert(!s.pause_menu.state.open&&!s.game.paused);
    for(let i=0;i<75;i++)s=await step({throttle:driving?.35:1});
    for(let i=0;i<(driving?120:30);i++)s=await step(driving?{handbrake:true}:{});
    const changed=driving?[s.game.car.x,s.game.car.y]:[s.game.walker.x,s.game.walker.y];
    assert(Math.hypot(changed[0]-pose[0],changed[1]-pose[1])>1,'ordinary movement did not change the saved pose');
    await call({op:'pause_menu',action:'toggle'});
    await choose(2);
    await call({op:'pause_menu',action:'activate'});
    const loadedUntil=Date.now()+90000;
    while(Date.now()<loadedUntil){
      s=await call({op:'status'});
      assert(!s.error,JSON.stringify(s));
      if(!s.restoring&&s.pause_menu.state.notice==='Loaded'&&s.ground_ready)break;
      await sleep(30);
    }
    assert(!s.restoring&&!s.pause_menu.state.open&&s.pause_menu.state.notice==='Loaded','in-process menu load failed');
    assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(s.pause_menu.load_serial,serial+1);
    assert.equal(s.graphics.generation,generation,'menu load unexpectedly recreated the device');
    assert.equal(s.progress.clock,saved.clock,'menu load advanced the saved clock before simulation');
    assert.equal(s.progress.money,Math.max(0,Math.floor(saved.money)));
    assert.equal(readFileSync(file('auto'),'utf8'),raw,'loaded auto is not the exact source document');
    const actual=driving?[s.game.car.x,s.game.car.y]:[s.game.walker.x,s.game.walker.y];
    assert(Math.hypot(actual[0]-pose[0],actual[1]-pose[1])<.001,'menu load did not restore actual position');
    if(driving){
      for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await step();
      assert(s.game.driving&&!s.game.boarding.play,'loaded hatch timed entry failed');
    }
    await shot(`menu-loaded-${label}`,'third');mark(`menu-${label}-loaded`,s);
    receipts.push({label,driving,pose,epoch_before:epoch,epoch_after:s.pause_menu.scene_epoch,device_generation:generation});
    return s;
  }
  let s=await phase('foot');
  assert(!s.game.driving,'first menu scenario must begin on foot');
  for(let i=0;i<45;i++)s=await step({throttle:1});
  s=await call({op:'interact'});assert(s.game.boarding.play,'menu car case requires ordinary timed entry');
  for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await step();
  assert(s.game.driving&&!s.game.boarding.play);
  await phase('driving');
  return receipts;
}

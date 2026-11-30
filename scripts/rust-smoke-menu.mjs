// Real menu actions over the same owned native child as the traffic smoke.
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export async function checkMenu({call,step,shot,mark,profile,audio}) {
  const file=slot=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
  const receipts=[];
  async function catalog(){
    const until=Date.now()+15000;let s;
    while(Date.now()<until){s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')return s;await sleep(30);}
    assert.fail('saved games worker did not finish');
  }
  async function selectSlot(slot){
    let s=await catalog();
    for(let i=0;i<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==slot;i++)s=await call({op:'saved_games',action:'down'});
    assert.equal(s.saved_games.state.selected_slot,slot,'manual source slot missing from real catalog');return s;
  }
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
    s=await catalog();
    assert.equal(s.saved_games.state.entries,0);assert.equal(s.saved_games.state.issue,null);
    s=await call({op:'saved_games',action:'activate'});
    assert.deepEqual({game:s.game,progress:s.progress},frozen,'empty catalog changed the live scene');
    await shot('menu-no-save','third');mark('menu-empty-saves-retained',s);
    await call({op:'saved_games',action:'back'});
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
    assert(!s.save.busy&&s.save.last_slot.startsWith('hand:')&&s.save.last_slot!=='hand:1'&&s.pause_menu.state.notice==='Saved','menu did not finish its timestamped manual save');
    const slot=s.save.last_slot;
    assert(!receipts.some(r=>r.slot===slot),'new manual save overwrote an earlier timestamped slot');
    const raw=readFileSync(file(slot),'utf8'),saved=JSON.parse(raw);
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
    s=await selectSlot(slot);
    const beforeConfirm=s.pause_menu.scene_epoch;
    s=await call({op:'saved_games',action:'activate'});
    assert(s.saved_games.state.confirming&&!s.restoring&&s.game.paused,'first load press must only confirm');
    assert.equal(s.pause_menu.scene_epoch,beforeConfirm);
    await shot(`menu-confirm-${label}`,'third');mark(`menu-${label}-confirmed`,s);
    s=await call({op:'saved_games',action:'activate'});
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
    receipts.push({label,driving,slot,pose,epoch_before:epoch,epoch_after:s.pause_menu.scene_epoch,device_generation:generation});
    return s;
  }
  let s=await phase('foot');
  assert(!s.game.driving,'first menu scenario must begin on foot');
  for(let i=0;i<45;i++)s=await step({throttle:1});
  s=await call({op:'interact'});assert(s.game.boarding.play,'menu car case requires ordinary timed entry');
  for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await step();
  assert(s.game.driving&&!s.game.boarding.play);
  await phase('driving');
  // Ordinary two-press deletion removes only the selected manual save, while
  // the exact loaded auto and the running scene remain owned and unchanged.
  s=await call({op:'pause_menu',action:'toggle'});await choose(2);
  await call({op:'pause_menu',action:'activate'});s=await selectSlot(receipts[0].slot);
  const autoBefore=readFileSync(file('auto'),'utf8'),frozen={game:s.game,progress:s.progress};
  s=await call({op:'saved_games',action:'delete'});
  assert(s.saved_games.state.confirming&&existsSync(file(receipts[0].slot)),'first delete press removed a save');
  await shot('menu-delete-confirm','third');
  await call({op:'saved_games',action:'delete'});s=await catalog();
  assert(!existsSync(file(receipts[0].slot))&&existsSync(file(receipts[1].slot)),'deletion changed the wrong manual save');
  assert.equal(s.saved_games.state.notice,'Deleted');
  assert.equal(readFileSync(file('auto'),'utf8'),autoBefore,'manual deletion changed the loaded auto');
  assert.deepEqual({game:s.game,progress:s.progress},frozen,'manual deletion changed gameplay');
  await shot('menu-save-deleted','third');mark('menu-selected-save-deleted',s);
  await call({op:'saved_games',action:'back'});await call({op:'pause_menu',action:'close'});
  return receipts;
}

// Browser Settings through the shared Rust rows (sop_app::settings and
// sop_app::first_person): real keyboard Escape/arrows/Enter, pointer and
// select input, Source playerView/firstPersonOptions/minimap persistence, the
// applied first-person lens/look and minimap draw, reload and device recovery,
// and explicit gates. No world edits; not a device/XR receipt.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {bloomBytes,blurShare} from './rust-post-check.mjs';
import {carEnvironment} from './rust-browser-source-world-check.mjs';
const STORED=['playerView','motionBlur','minimap','crashSlowMo','firstPersonOptions','graphics','graphicsCustom','reflections','water'];
const LEVEL={auto:'Auto (high)',ultra:'Ultra',high:'High',medium:'Medium',low:'Low',lowest:'Lowest',custom:'Custom'};
const WET={none:'No reflections',lights:'Lights reflect',mirror:'Full mirror (demanding)'};
const near=(a,b,what)=>assert(Math.abs(a-b)<1e-9,`${what}: ${a} != ${b}`);
export async function observeSettings(page,out,record,options={}){
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('third');await __rust.step(1);});
 const settings=()=>page.evaluate(()=>__rust.settings.state());
 const status=()=>page.evaluate(()=>__rust.status());
 const stored=()=>page.evaluate(keys=>Object.fromEntries(keys.map(k=>[k,localStorage.getItem(k)])),STORED);
 const fpStored=async()=>JSON.parse(await page.evaluate(()=>localStorage.getItem('firstPersonOptions')));
 const before=await stored();
 let s=await settings(),st=await status();
 const minimap=st.minimap.supported;
 assert.equal(minimap,!!st.streaming&&st.minimap.capable,'minimap row must follow the actual streamed streets and renderer capability');
 assert(!s.open,'Settings open during play');assert.equal(s.handling,'physical');
 const glow=!!st.post?.ready&&!st.post.fixed,motion=!!st.post?.motion_blur_supported,ambient=!!st.post?.ambient_supported,originalAmbient=st.post?.ambient_level??0;
 // People and Moving cars only with a quiescent actual Source City.
 const population=!!s.population?.accepted&&s.population.edit_gate==null;
 assert.deepEqual(s.supports,{crowd_density:population,traffic_density:population,roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:!!st.resolution?.live_ready,textures:!!st.texture_resolution?.live_ready,antialiasing:false,people_shadows:false,probe:false,first_person:true,motion_blur:motion,minimap,glow,ambient,reflections:false,water:false,shadows:!!st.shadows?.ready,materials:false,street_detail:false},'browser claims an owner it lacks');
 if(minimap){
  // Source minimap.update with minimapOn(): drawn from the actual streamed streets.
  st=await page.evaluate(()=>__rust.step(30));
  assert.equal(st.minimap.enabled,before.minimap!=='off');
  if(st.minimap.enabled){const p=st.minimap.picture;assert(p.state.ready&&p.state.segments>0&&p.state.known_tiles>0,'minimap has no learnt streets: '+JSON.stringify(p));assert(p.render.visible&&p.render.segments===p.state.segments,'renderer did not take the minimap picture');}
 }
 // Source main.ts: Escape pauses the game by opening Settings.
 await page.keyboard.press('Escape');
 s=await settings();
 assert(s.open&&(await status()).game.paused,'Escape did not pause into Settings');
 assert(await page.locator('#settings').isVisible());
 assert.equal(await page.locator('#settings-rows [role=option]').count(),6);
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'settings-rows','Settings did not take keyboard focus');
 assert.equal(s.items.rows[0].row,'CameraView');assert(s.items.rows[0].selected&&s.items.rows[0].editable);
 // Camera view: Source chip order From above, First person, Third person.
 await page.keyboard.press('ArrowLeft');s=await settings();
 assert.equal(s.view,'eye');assert.equal((await status()).game.view,'eye');
 assert.equal(await page.evaluate(()=>localStorage.getItem('playerView')),'first','Source playerView not written');
 await page.keyboard.press('ArrowLeft');s=await settings();
 assert.equal(s.view,'overhead');assert.equal(s.items.rows[0].value,'From above');
 await page.screenshot({path:join(out,'settings-overhead.png')});
 await page.keyboard.press('Enter');s=await settings();assert.equal(s.view,'eye','Enter did not cycle like a chip press');
 await page.keyboard.press('ArrowRight');s=await settings();
 assert.equal(s.view,'third');assert.equal(s.last,'Stored');
 assert.equal(await page.evaluate(()=>localStorage.getItem('playerView')),'third');
 const held=(await status()).game;
 let fp=null,map=null;
 for(let i=1;i<6;i++){
  await page.keyboard.press('ArrowDown');s=await settings();
  const row=s.items.rows[i];assert(row.selected,`row ${i} not selected`);
  if(row.row==='Graphics'){
   // Opens the Graphics page (visited below); arrows change nothing here.
   assert(row.editable);assert.equal(s.items.message,'ENTER OPENS GRAPHICS');
   for(const key of ['ArrowLeft','ArrowRight'])await page.keyboard.press(key);
   s=await settings();assert.equal(s.items.page,'Main');continue;
  }
  if(row.row==='FirstPerson'){fp=await firstPersonPage(page,out,settings,status,fpStored,held);continue;}
  if(row.row==='Minimap'&&minimap){map=await minimapRow(page,out,settings,status,before);continue;}
  assert(!row.editable,`${row.row} is editable without an owner`);
  for(const key of ['ArrowLeft','ArrowRight','Enter'])await page.keyboard.press(key);
  s=await settings();
  assert.equal(s.items.message,row.row==='CarHandling'?'PHYSICAL IS THE ONLY HANDLING':'NOT AVAILABLE IN THIS GAME YET');
  assert.equal(await page.locator('#settings-message').textContent(),s.items.message);
 }
 assert(fp,'First-person controls row not visited');
 assert.equal(s.items.rows[2].value,LEVEL[before.graphics]??LEVEL.auto,'stored graphics choice not shown');
 // The Minimap row is left On by its own check; a gate shows the stored value.
 assert.equal(s.items.rows[3].value,minimap||before.minimap!=='off'?'On':'Off','stored minimap not shown');
 await page.screenshot({path:join(out,'settings-gates.png')});
 const after=await stored();
 for(const k of STORED.filter(k=>!['playerView','firstPersonOptions','minimap'].includes(k)))assert.equal(after[k],before[k],`gate wrote ${k}`);
 if(!minimap)assert.equal(after.minimap,before.minimap,'minimap gate wrote');
 const paused=record('settings-paused-held',await page.evaluate(()=>__rust.step(30,{throttle:1})));
 assert.deepEqual(paused.game,held,'Settings advanced gameplay');
 // Pointer/touch: a tap selects a row, a tap on the selected row chooses it.
 await page.locator('#settings-row-0').click();s=await settings();assert(s.items.rows[0].selected);assert.equal(s.view,'third');
 await page.locator('#settings-row-0').click();s=await settings();assert.equal(s.view,'overhead');
 await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowRight');s=await settings();assert.equal(s.view,'third');
 // Graphics page: genuine prepared Source post dependencies are editable here.
 // Every other missing owner retains its stored value and explicit gate.
 await page.keyboard.press('ArrowDown');await page.keyboard.press('ArrowDown');s=await settings();
 assert.equal(s.selected,'Graphics');
 await page.keyboard.press('Enter');s=await settings();
 assert.equal(s.items.page,'Graphics','Enter did not open the Graphics page');
 assert.equal(await page.locator('#settings-rows [role=option]').count(),6);
 assert.deepEqual(s.items.rows.map(r=>r.row),['Quality','Glow','Ambient','WetStreets','Water','MotionBlur']);
 for(let i=0;i<6;i++){
  s=await settings();const row=s.items.rows[i];
  if(row.row==='Glow'&&glow){
   assert(row.selected&&row.editable);const original=row.value==='On',held=(await status()).game,clock=(await status()).progress.clock;
   for(const wanted of [!original,original]){
    await page.keyboard.press('Enter');s=await settings();assert.equal(s.graphics.glow,wanted);
    assert.equal(await page.evaluate(()=>localStorage.getItem('graphics')),'custom');
    assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')).post),wanted);
    await page.waitForFunction(on=>{const s=__rust.status(),d=s.source_materials.draws;return s.post.ready&&s.post.glow===on&&d?.post_output===Number(on||s.post.ambient_level>0)&&d.post_passes===(on?12:0)+(s.post.ambient_level>0?1:0);},wanted,{timeout:15000});
    const drawn=await status();assert.deepEqual(drawn.game,held);assert.equal(drawn.progress.clock,clock);
    assert.equal(drawn.source_materials.draws.post_motion_blur,0);assert.equal(drawn.source_materials.draws.post_ambient,Number(originalAmbient>0));
    await page.screenshot({path:join(out,'settings-source-glow-'+(wanted?'on':'off')+'.png')});
   }
   await page.keyboard.press('ArrowDown');continue;
  }
  if(row.row==='Ambient'&&ambient){
   assert(row.selected&&row.editable);const held=(await status()).game,clock=(await status()).progress.clock;
   const select=async()=>{let s=await settings();for(let n=0;s.selected!=='Graphics'&&n<6;n++)s=await page.evaluate(()=>__rust.settings.key('down'));assert.equal(s.selected,'Graphics');await page.evaluate(()=>__rust.settings.key('activate'));for(let n=0;n<2;n++)await page.evaluate(()=>__rust.settings.key('down'));};
   const set=async wanted=>{
    for(let n=0;n<4;n++){let s=await settings();if(s.graphics.ambient===wanted)return;
     const next=s.graphics.ambient+(s.graphics.ambient<wanted?1:-1),key=s.graphics.ambient<wanted?'ArrowRight':'ArrowLeft';
     await page.keyboard.press(key);
     await page.waitForFunction(level=>{const s=__rust.status();return !__rust.contextStatus().resizing&&s.settings.ambient_pending==null&&s.settings.graphics.ambient===level&&(level===0||s.post.ambient_ready);},next,{timeout:45000});
     const after=await status();assert.deepEqual(after.game,held);assert.equal(after.progress.clock,clock);
     assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')).ao),next);
    }assert.equal((await settings()).graphics.ambient,wanted);
   };
   const captured=new Set();
   for(const wanted of [0,2,3,1,2]){
    await set(wanted);await page.waitForFunction(level=>{const s=__rust.status();return s.post.ambient_level===level&&s.source_materials.draws.post_ambient===Number(level>0);},wanted,{timeout:15000});
    const after=await status();assert.deepEqual(after.game,held);assert.equal(after.progress.clock,clock);
    if((wanted===0||wanted===2)&&!captured.has(wanted)){
     captured.add(wanted);
     await page.evaluate(()=>{__rust.settings.back();__rust.settings.back();__rust.pause(true);});
     for(const view of ['eye','overhead']){await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);},view);await page.screenshot({path:join(out,'settings-source-ao-'+wanted+'-'+view+'.png')});}
     await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);__rust.settings.open();},held.view);await select();
    }
   }
   await page.keyboard.press('ArrowDown');continue;
  }
  if(row.row==='MotionBlur'&&motion){
   assert(row.selected&&row.editable);const original=row.value==='On';
   for(const wanted of [!original,original]){await page.keyboard.press('Enter');s=await settings();assert.equal(s.motion_blur,wanted);assert.equal(await page.evaluate(()=>localStorage.getItem('motionBlur')),wanted?'on':'off');}
   await page.keyboard.press('ArrowDown');continue;
  }
  if(row.row==='Quality'&&(st.resolution?.live_ready||st.texture_resolution?.live_ready)){
   assert(row.selected&&row.editable);assert(!s.supports.materials,'Individual owners must not unlock complete presets or materials');
   await page.keyboard.press('ArrowDown');continue;
  }
  assert(row.selected&&!row.editable,`${row.row} is editable without an owner`);
  for(const key of ['ArrowLeft','ArrowRight','Enter'])await page.keyboard.press(key);
  s=await settings();
  assert.equal(s.items.message,row.row==='Quality'?(s.graphics.choice==='custom'?'SOME CUSTOM SETTINGS ARE NOT AVAILABLE YET':'GRAPHICS LEVELS ARE NOT IN THIS GAME YET'):'NOT AVAILABLE IN THIS GAME YET');
  await page.keyboard.press('ArrowDown');
 }
 s=await settings();
 assert.equal(s.items.rows[0].value,(glow||ambient)?LEVEL.custom:LEVEL[before.graphics]??LEVEL.auto);
 assert.equal(s.items.rows[3].value,WET[before.reflections]??WET.lights,'stored reflections not shown');
 assert.equal(s.items.rows[5].value,before.motionBlur==='off'?'Off':'On','stored motion blur not shown');
 await page.screenshot({path:join(out,'settings-graphics-gates.png')});
 const shadows=st.shadows?.ready?await shadowEdges(page,out,record,settings,status):null;
 const untouched=await stored();
 for(const k of STORED.filter(k=>!['playerView','firstPersonOptions','minimap',...((glow||ambient||shadows)?['graphics','graphicsCustom']:[]),...(motion?['motionBlur']:[])].includes(k)))assert.equal(untouched[k],before[k],`graphics gate wrote ${k}`);
 // Escape goes back: Graphics -> Settings (on the Graphics row) -> play.
 await page.keyboard.press('Escape');s=await settings();
 assert(s.open&&s.items.page==='Main'&&s.selected==='Graphics','Escape did not go back to the Settings rows');
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'settings-rows');
 await page.keyboard.press('Escape');s=await settings();
 assert(!s.open&&!(await status()).game.paused,'Escape did not close Settings and resume');
 assert(await page.locator('#settings').isHidden());
 await page.keyboard.press('KeyV');assert.equal((await status()).game.view,'eye','V did not continue from the Settings camera');
 await page.keyboard.press('KeyV');await page.keyboard.press('KeyV');assert.equal((await status()).game.view,'third');
 // P remains a plain pause without Settings; Escape then resumes.
 await page.keyboard.press('KeyP');s=await settings();assert(!s.open&&(await status()).game.paused);
 await page.keyboard.press('Escape');assert(!(await status()).game.paused);
 const resumed=record('settings-resumed',await page.evaluate(()=>__rust.step(1)));assert(!resumed.game.paused);
 const applied=await firstPersonApplied(page,out,record);
 const textures=options.textures?await nextStartTextures(page,out,record):null;
 const kept=await reloadAndRecover(page,out,record,minimap,fp.values,textures);
 if(ambient)await restoreAmbient(page,settings,originalAmbient);
 await restoreFirstPerson(page,settings,fpStored);
 return {passed:true,shadows,textures:kept.textures??null,source_glow:glow,motion_blur:motion,ambient_shading:ambient,stored_view:await page.evaluate(()=>localStorage.getItem('playerView')),lang:s.lang,first_person:{page:fp.receipt,applied,kept},minimap:map,
  scope:'Real browser keyboard/pointer/select Settings through shared Rust rows: Escape pause/open/back/close, Camera view with Source playerView, First-person controls with Source firstPersonOptions applied to the on-foot eye lens and look, Minimap with Source minimap drawn from streamed streets (where supported), reload and device recovery; genuine prepared Source glow on/off and Source preference, other gated rows unchanged. Controller/screen reader/physical touch/device acceptance remain unqualified here.'};
}
// Same ordinary Graphics page, immutable Source maps + acknowledged complete
// pipeline cohort. No simulation steps, direct preferences or GPU-state injection.
async function shadowEdges(page,out,record,settings,status){
 let s=await settings();assert.equal(s.items.page,'Graphics');
 await page.keyboard.press('Enter');s=await settings();assert.equal(s.items.page,'Shadows');
 assert.equal(s.items.rows[1].row,'ShadowEdges');assert(s.items.rows[1].editable);
 const original=s.graphics.shadows.edges;assert(original<=2,'actual Source edge chip');
 const held=(await status()).game,clock=(await status()).progress.clock;
 await page.keyboard.press('ArrowDown');
 for(const wanted of [0,1,2,original]){
  for(let n=0;n<3&&(await settings()).graphics.shadows.edges!==wanted;n++){
   const before=await settings(),next=before.graphics.shadows.edges+(wanted>before.graphics.shadows.edges?1:-1);
   await page.keyboard.press(next>before.graphics.shadows.edges?'ArrowRight':'ArrowLeft');
   await page.waitForFunction(()=>!__rust.contextStatus().resizing&&!__rust.settings.state().shadow_pending,null,{timeout:45000});
   s=await settings();assert.equal(s.graphics.refused,null,'actual complete shadow candidate refused: '+JSON.stringify(await status()));
   assert.equal(s.graphics.shadows.edges,next);
   const st=record('settings-shadow-edges-'+next,await status());
   assert.deepEqual(st.game,held);assert.equal(st.progress.clock,clock);
   assert(st.shadows.recipe_cpu_bytes>0,'installed portable recipe owner has no CPU loan');
   assert.equal(st.shadows.current.soft,next===2);assert.equal(st.shadows.current.sun_blur,next===0?1:2);
   const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')));
   assert.equal(saved.softShadows,next===2);assert.equal(saved.shadowBlur,next===0?1:2);
  }
  await page.screenshot({path:join(out,'settings-shadow-edges-'+wanted+'.png')});
 }
 await page.keyboard.press('Escape');assert.equal((await settings()).items.page,'Graphics');
 return {source_edges:[0,1,2],restored:original,held_game:true};
}
// Settings > First-person controls: keyboard rows, slider and select.
async function firstPersonPage(page,out,settings,status,fpStored,held){
 let s=await settings();const row=s.items.rows[1];
 assert(row.editable&&row.value==='','browser row must open its page, not name a native key');
 assert.equal(s.items.message,'ENTER OPENS FIELD OF VIEW AND WALKING CAMERA');
 for(const key of ['ArrowLeft','ArrowRight'])await page.keyboard.press(key);
 s=await settings();assert.equal(s.items.page,'Main');
 const start=s.first_person;
 await page.keyboard.press('Enter');s=await settings();
 assert.equal(s.page,'FirstPerson');assert.equal(s.items.page,'FirstPerson');
 assert.deepEqual(s.items.rows.map(r=>r.row),['FieldOfView','LookSensitivity','WalkingCamera']);
 assert.deepEqual(s.items.rows.map(r=>r.label),['Field of view','Look sensitivity','Walking camera']);
 assert(await page.locator('#settings-fp').isVisible()&&await page.locator('#settings-rows').isHidden());
 assert.equal(await page.locator('#settings-fp .fp-row').count(),3);
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'settings-fp','first-person page did not take focus');
 assert.equal(s.items.scope,'ON FOOT - FIRST PERSON VIEW ONLY');
 // Keyboard: Right moves the Field of view slider one Source step.
 const fov0=s.items.rows[0].control.value;
 await page.keyboard.press(fov0>=80?'ArrowLeft':'ArrowRight');s=await settings();
 const fov1=fov0>=80?fov0-1:fov0+1;
 assert.equal(s.first_person.fov,fov1);assert.equal((await fpStored()).fov,fov1,'Source firstPersonOptions not written');
 assert.equal(await page.locator('#settings-fp-fov').inputValue(),String(fov1));
 assert.equal(await page.locator('#settings-fp [data-row=fov] output').textContent(),fov1+'°');
 // Pointer/touch: the Source slider itself.
 await page.locator('#settings-fp-fov').fill('70');s=await settings();
 assert.equal(s.first_person.fov,70);assert.equal(s.items.rows[0].control.value,70);
 // Down selects Look sensitivity; Right is a Source step of 5.
 await page.locator('#settings-fp').focus();
 await page.keyboard.press('ArrowDown');s=await settings();assert(s.items.rows[1].selected);
 const sens0=s.items.rows[1].control.value;
 await page.keyboard.press(sens0>=200?'ArrowLeft':'ArrowRight');s=await settings();
 await page.locator('#settings-fp-sensitivity').fill('150');s=await settings();
 assert.equal(s.first_person.sensitivity,150);
 // Walking camera: the Source select (pointer) and Enter cycling (keyboard).
 await page.locator('#settings-fp-motion').selectOption('steady');s=await settings();
 assert.equal(s.first_person.motion,'steady');assert.equal(s.first_person.walking_motion,false);
 assert(s.items.rows[2].selected,'using a control selects its row');assert.equal(s.items.device,null);
 await page.locator('#settings-fp').focus();
 await page.keyboard.press('Enter');s=await settings();assert.equal(s.first_person.motion,'device','Enter did not cycle the select');
 assert(s.items.device?.startsWith('DEVICE')||s.items.device?.startsWith('NO DEVICE'),'Use device setting must say what the device asks');
 assert.equal(s.first_person.walking_motion,s.first_person.reduced_motion!==true);
 await page.keyboard.press('ArrowLeft');await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowRight');s=await settings();
 assert.equal(s.first_person.motion,'steady');
 const values=await fpStored();
 assert.deepEqual({fov:values.fov,sensitivity:values.sensitivity,motion:values.motion},{fov:70,sensitivity:150,motion:'steady'});
 assert.equal(values.vrShortView,start.vr_short_view,'VR-only Source value must be kept');
 await page.screenshot({path:join(out,'settings-first-person.png')});
 assert.deepEqual((await page.evaluate(()=>__rust.step(30,{throttle:1}))).game,held,'first-person page advanced gameplay');
 // Escape/B goes back to the Settings rows, on this row.
 await page.keyboard.press('Escape');s=await settings();
 assert(s.open&&s.page==='Main'&&s.selected==='FirstPerson','Escape did not return to the Settings rows');
 assert.equal(await page.evaluate(()=>document.activeElement?.id),'settings-rows');
 return {values,receipt:{keyboard_fov:fov1,pointer_fov:70,pointer_sensitivity:150,select_motion:'steady',enter_cycled:true,stored:values}};
}
// Settings > Minimap (Source setMinimap), drawn by the renderer's minimap.
async function minimapRow(page,out,settings,status,before){
 let s=await settings();const on=before.minimap!=='off';
 assert(s.items.rows[3].editable);assert.equal(s.items.rows[3].value,on?'On':'Off');
 await page.keyboard.press('ArrowRight');s=await settings();
 assert.equal(s.minimap,false);assert.equal(await page.evaluate(()=>localStorage.getItem('minimap')),'off','Source minimap not written');
 let st=await page.evaluate(()=>__rust.step(1));
 assert(!st.minimap.enabled&&!st.minimap.picture.state.visible&&!st.minimap.picture.render.visible,'minimap still drawn after Off');
 await page.screenshot({path:join(out,'settings-minimap-off.png')});
 await page.keyboard.press('ArrowLeft');s=await settings();
 assert.equal(s.minimap,true);assert.equal(await page.evaluate(()=>localStorage.getItem('minimap')),'on');
 st=await page.evaluate(()=>__rust.step(1));
 const p=st.minimap.picture;assert(p.state.visible&&p.render.visible&&p.render.segments>0,'minimap not drawn after On');
 await page.screenshot({path:join(out,'settings-minimap-on.png')});
 return {off_hidden:true,on_drawn:true,segments:p.render.segments,known_tiles:p.state.known_tiles,missing_tiles:p.state.missing_tiles,gpu:{buffer_bytes:p.render.buffer_bytes,texture_bytes:p.render.texture_bytes},cpu_bytes:p.state_cpu_bytes};
}
// The stored values applied in play: lens, look and walking camera.
async function firstPersonApplied(page,out,record){
 const eye=record('first-person-eye',await page.evaluate(()=>{__rust.view('eye');return __rust.step(2);}));
 assert.equal(eye.camera.fov,70,'Field of view not applied to the on-foot eye');
 assert(eye.first_person.frames>0&&!eye.first_person.error,'shared eye lens not used: '+JSON.stringify(eye.first_person));
 const third=await page.evaluate(()=>{__rust.view('third');return __rust.step(1);});
 assert.notEqual(third.camera.fov,70,'Field of view leaked into third person');
 // Look sensitivity: on foot in first person only (Source lookAround).
 const look=async(view)=>page.evaluate(v=>{__rust.view(v);const a=__rust.status().game.orbit_yaw;__rust.look(0.1,0);return __rust.status().game.orbit_yaw-a;},view);
 near(await look('eye'),0.15,'first-person look');near(await look('third'),0.1,'third-person look');
 await page.evaluate(()=>__rust.orbit(0,0));
 // Keep steady: walking moves the gait but never the lens.
 const from=(await page.evaluate(()=>{__rust.view('eye');return __rust.step(1);})).game.walker;
 const walked=record('first-person-walk',await page.evaluate(()=>__rust.step(40,{throttle:1})));
 const moved=Math.hypot(walked.game.walker.x-from.x,walked.game.walker.y-from.y);
 assert(walked.first_person.gait_active,'walking gait not active on foot in first person');
 if(moved>0.5)assert(walked.first_person.gait.strength>0,'walking gait did not advance from distance walked');
 assert.equal(walked.first_person.walking_motion,false);
 await page.screenshot({path:join(out,'first-person-applied.png')});
 await page.evaluate(async ()=>{__rust.view('third');await __rust.step(1);});
 return {fov:eye.camera.fov,look_first:0.15,look_third:0.1,walked_m:moved,gait_strength:walked.first_person.gait.strength,walking_motion:false};
}
// A fresh page reads the same Source keys; GPU recovery keeps CPU owners.
async function reloadAndRecover(page,out,record,minimap,values,textures){
 await page.reload({waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>globalThis.__rust&&__rust.status().frames>0,null,{timeout:120000});
 let st=record('settings-reloaded',await page.evaluate(()=>{__rust.view('eye');return __rust.step(2);}));
 assert.deepEqual({fov:st.settings.first_person.fov,sensitivity:st.settings.first_person.sensitivity,motion:st.settings.first_person.motion},{fov:values.fov,sensitivity:values.sensitivity,motion:values.motion});
 assert.equal(st.camera.fov,values.fov,'stored Field of view not applied after reload');
 if(minimap){st=await page.evaluate(()=>__rust.step(30));assert(st.minimap.enabled&&st.minimap.picture.render.visible,'stored minimap not drawn after reload');}
 let textureImages=null;
 if(textures){
  const t=st.texture_resolution;assert.equal(t.active,textures.requested?'Half':'Full');assert.equal(t.page_policy,t.active);assert.equal(t.next_start,false);
  assert.deepEqual(t.images.cloud_size,textures.requested?[1380,805]:[2760,1610]);assert.equal(t.row_cpu_bytes,textures.requested?5520:0);
  textureImages=t.images;
  // Ordinary next-start choice changes again; recovery must keep THIS page's
  // captured policy despite its now-different requested preference.
  await nextStartTextures(page,out,record,textures.original_requested??textures.original_active);
  st=await page.evaluate(()=>__rust.status());assert.deepEqual(st.texture_resolution.images,textureImages);
 }
 const post=st.post?.ready?{glow:st.post.glow,target:st.post.target_texture_bytes,custom:await page.evaluate(()=>localStorage.getItem('graphicsCustom')),ambient:st.post.ambient_ready,level:st.post.ambient_level,motion:st.post.motion_blur_supported,stored_motion:await page.evaluate(()=>localStorage.getItem('motionBlur'))}:null;
 if(post){assert.equal(post.target,bloomBytes(...(st.resolution?.render_extent??[st.width,st.height]))+(post.ambient?Math.max(1,Math.round((st.resolution?.render_extent?.[0]??st.width)*.5))*Math.max(1,Math.round((st.resolution?.render_extent?.[1]??st.height)*.5)):0));assert.equal(st.post.renderer.motion_blur,!!st.post.motion_blur_supported);if(post.ambient)assert(st.post.renderer.ambient);else assert.equal(st.post.renderer.ambient,null);}
 const shadow=st.shadows?.ready?st.shadows.current:null;
 const environment=carEnvironment(st);
 const backend=st.backend,generation=st.graphics.generation;
 await page.evaluate(()=>__rust.pause(true));
 await page.evaluate(()=>__rust.destroyDevice());
 await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
 await page.evaluate(async()=>await __rust.recoverGraphics());
 st=record('settings-recovered',await page.evaluate(()=>__rust.step(1)));
 assert(st.graphics.ready&&st.graphics.generation===generation+1);
 if(shadow){assert(st.shadows.ready);assert.deepEqual(st.shadows.current,shadow,'GPU recovery changed the accepted Source shadows');}
 if(textures){assert.deepEqual(st.texture_resolution.images,textureImages,'GPU recovery reread next-start preference');assert.equal(st.texture_resolution.active,textures.requested?'Half':'Full');assert.equal(st.texture_resolution.page_policy,st.texture_resolution.active);}
 if(environment){const next=carEnvironment(st);assert.deepEqual(next.word,environment.word,'accepted car area lost on GPU recovery');assert.deepEqual(next.control,environment.control);assert.equal(next.foreground_cpu,environment.foreground_cpu);}
 assert.equal(st.camera.fov,values.fov,'Field of view lost on device recovery');
 if(post){assert(st.post.ready);assert.equal(st.post.ambient_ready,post.ambient);assert.equal(st.post.ambient_level,post.level);assert.equal(st.source_materials.draws.post_ambient,Number(post.level>0));assert.equal(st.post.motion_blur_supported,post.motion);assert.equal(await page.evaluate(()=>localStorage.getItem('motionBlur')),post.stored_motion);assert.equal(st.post.glow,post.glow);assert.equal(st.post.target_texture_bytes,post.target);
  assert.equal(st.source_materials.draws.post_output,Number(post.glow||post.level>0));assert.equal(st.source_materials.draws.post_passes,(post.glow?12:0)+(post.level>0?1:0));
  assert.equal(await page.evaluate(()=>localStorage.getItem('graphicsCustom')),post.custom,'Source glow preference changed during GPU recovery');}
 if(minimap){const p=st.minimap.picture;assert(p.render.visible&&p.render.segments===p.state.segments&&p.render.rebuilds>=1,'minimap masks not rebuilt from the retained picture');}
 await page.screenshot({path:join(out,'settings-recovered.png')});
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('third');await __rust.step(1);});
 return {textures:textures?{requested_cold:textures.requested,images:textureImages,recovery_kept_captured:true,requested_restored:true}:null,reload_fov:values.fov,recovered_generation:st.graphics.generation,minimap_redrawn:minimap,source_glow:post};
}
// Leave Source defaults for later observers, through the same ordinary page.
async function restoreFirstPerson(page,settings,fpStored){
 await page.evaluate(()=>{__rust.settings.open();for(let i=0;i<5;i++){if(__rust.settings.state().selected==='FirstPerson')break;__rust.settings.key('down');}__rust.settings.key('activate');});
 await page.locator('#settings-fp-fov').fill('55');await page.locator('#settings-fp-sensitivity').fill('100');await page.locator('#settings-fp-motion').selectOption('device');
 const v=await fpStored();assert.deepEqual({fov:v.fov,sensitivity:v.sensitivity,motion:v.motion},{fov:55,sensitivity:100,motion:'device'});
 await page.keyboard.press('Escape');await page.keyboard.press('Escape');
 const s=await settings();assert(!s.open);
}

// The SAME ordinary entered road body and physical controls, before the existing
// boundary route. No pose/speed/frame injection or developer full-blur override.
export async function observeDrivingPost(page,out,record){
 let st=await page.evaluate(()=>__rust.status());
 if(!st.post?.ready)return {supported:false,reason:'Source post owner absent'};
 assert(st.post.motion_blur_supported&&st.post.motion_depth==='ready','actual Source depth/motion owner absent');
 if(st.post.motion_asked_off)return {supported:true,fixed_off:true,required:'ordinary non-overridden blur demonstration'};
 assert(st.game.driving,'post demo needs the genuinely entered Source road body');
 // Reach the effect through the actual accelerator. Partial pedal on the
 // starter car did not reach this threshold within the old three-second bound.
 // Retain each real step result so a road/support failure stays diagnosable.
 for(let n=0;Math.hypot(st.game.car.vx,st.game.car.vy)<8&&n<6;n++)st=record('post-drive-'+n,await page.evaluate(()=>__rust.step(30,{throttle:1})));
 assert(Math.hypot(st.game.car.vx,st.game.car.vy)>=8,'ordinary road did not reach Source blur speed');
 const stored=await page.evaluate(()=>localStorage.getItem('motionBlur'));
 await page.evaluate(async ()=>{__rust.pause(true);__rust.view('eye');await __rust.step(1);__rust.settings.open();});
 const select=async()=>{
  let s=await page.evaluate(()=>__rust.settings.state());
  for(let i=0;s.selected!=='Graphics'&&i<6;i++)s=await page.evaluate(()=>__rust.settings.key('down'));
  assert.equal(s.selected,'Graphics');s=await page.evaluate(()=>__rust.settings.key('activate'));
  for(let i=0;i<5;i++)s=await page.evaluate(()=>__rust.settings.key('down'));
  assert.equal(s.items.rows.find(r=>r.selected).row,'MotionBlur');assert(s.items.rows[5].editable);return s;
 };
 let s=await select();
 const held=(await page.evaluate(()=>__rust.status())).game,clock=(await page.evaluate(()=>__rust.status())).progress.clock;
 let on=null;
 for(const wanted of [false,true]){
  s=await page.evaluate(on=>{const s=__rust.settings.state();if(s.motion_blur!==on)__rust.settings.key('activate');return __rust.settings.state();},wanted);
  assert.equal(s.motion_blur,wanted);assert.equal(await page.evaluate(()=>localStorage.getItem('motionBlur')),wanted?'on':'off');
  // Existing real frame path continues paused. Source derives its shutter from
  // the held genuine velocity, never from simulation dt or camera orbit.
  // The preceding fixed-step picture cancels RAF; resume rendering while the
  // ordinary pause continues to hold gameplay and its clock.
  await page.evaluate(()=>__rust.resume());
  await page.waitForFunction(on=>{const s=__rust.status();return s.post.ready&&s.source_materials.draws.post_motion_blur===Number(on);},wanted,{timeout:15000});
  st=record('source-driving-blur-'+(wanted?'on':'off'),await page.evaluate(()=>__rust.status()));
  assert.deepEqual(st.game,held);assert.equal(st.progress.clock,clock);
  const share=blurShare(st,{motion_blur:wanted,blur_full:false});assert.equal(st.post.picture.accepted.scene.blur,share);if(wanted)assert(share>0.001);
  await page.evaluate(async ()=>{__rust.settings.back();__rust.settings.back();__rust.pause(true);await __rust.step(1);});
  await page.screenshot({path:join(out,'source-driving-blur-'+(wanted?'on':'off')+'-eye.png')});
  assert.deepEqual((await page.evaluate(()=>__rust.status())).game,held);
  await page.evaluate(()=>__rust.settings.open());s=await select();
  if(wanted)on={share,offered:st.post.picture.accepted.offered,others:st.post.picture.accepted.scene.others,epoch:st.post.picture.accepted.epoch};
 }
 // Restore the original Source choice through the same actual row, then leave
 // the ordinary route at its current body/pose (no teleport/reconstruction).
 if(stored==='off')await page.evaluate(()=>__rust.settings.key('activate'));
 await page.evaluate(async ()=>{__rust.settings.back();__rust.settings.back();__rust.view('third');__rust.pause(false);await __rust.step(1);});
 return {supported:true,...on,appearance_review_required:true,full_post_complete:false};
}

async function restoreAmbient(page,settings,wanted){
 await page.evaluate(()=>{__rust.settings.open();__rust.settings.page('main');});
 let s=await settings();for(let i=0;s.selected!=='Graphics'&&i<6;i++)s=await page.evaluate(()=>__rust.settings.key('down'));
 assert.equal(s.selected,'Graphics');await page.evaluate(()=>__rust.settings.key('activate'));for(let i=0;i<2;i++)await page.evaluate(()=>__rust.settings.key('down'));
 for(let i=0;i<4;i++){s=await settings();if(s.graphics.ambient===wanted)break;await page.keyboard.press(s.graphics.ambient<wanted?'ArrowRight':'ArrowLeft');}
 assert.equal((await settings()).graphics.ambient,wanted);await page.keyboard.press('Escape');await page.keyboard.press('Escape');
}

// The existing browser route's optional live-resolution check. All changes use
// the ordinary shared Settings keyboard/pointer UI; no world/actor placement.
export async function observeSharpness(page,out,record){
 const state=()=>page.evaluate(()=>__rust.settings.state());const status=()=>page.evaluate(()=>__rust.status());
 const focus=async row=>{for(let n=0;n<32;n++){const s=await state();if(s.items.rows.find(r=>r.selected)?.row===row)return s;await page.keyboard.press('ArrowDown');}throw Error('Settings row not reachable: '+row);};
 const settled=()=>page.waitForFunction(()=>{const c=__rust.contextStatus();return !c.resizing&&!c.draining&&!c.recovering&&__rust.settings.state().sharpness_pending==null;},null,{timeout:45000});
 let st=await status();assert(st.resolution?.live_ready,'actual Source target/credit absent');
 assert.equal(st.resolution.fixed_ratio,null,'live Sharpness needs an unfixed Source ratio');
 await page.evaluate(()=>__rust.settings.open());await focus('Graphics');await page.keyboard.press('Enter');
 await focus('Quality');await page.keyboard.press('ArrowRight');assert.equal((await state()).items.page,'Materials');
 await focus('RoofControls');await page.keyboard.press('Enter');assert.equal((await state()).items.page,'Roofs');
 await focus('Sharpness');let s=await state();assert(s.items.rows.find(r=>r.row==='Sharpness').editable);
 for(const row of s.items.rows.filter(r=>!['Sharpness','TextureResolution','RoofBack'].includes(r.row)))assert(!row.editable,row.row+' was unlocked with Sharpness');
 const held=(await status()).game,clock=(await status()).progress.clock;
 const source=await page.evaluate(()=>__rust.exportSource(1700000000031));
 const opaque=await page.evaluate(()=>{try{return JSON.parse(localStorage.getItem('graphicsCustom'));}catch{return null;}});
 const chips=[.75,1,1.5,2,3],pictures=[];
 for(let wanted=0;wanted<chips.length;wanted++){
  // Existing shared chips cycle; pointer activates the same selected row.
  for(let n=0;n<6&&(await state()).graphics.sharpness!==wanted;n++){
   if(n%2===0)await page.locator('#settings-rows [aria-selected=true]').click();else await page.keyboard.press('Enter');
   await settled();
  }
  s=await state();st=await status();const r=st.resolution;
  assert.equal(s.graphics.sharpness,wanted,'Sharpness request refused: '+JSON.stringify(r));assert.equal(r.max_ratio,chips[wanted]);
  assert.deepEqual(st.game,held);assert.equal(st.progress.clock,clock);
  assert.deepEqual(r.viewport,r.display_extent);assert.deepEqual([st.width,st.height],r.display_extent);
  assert.deepEqual(r.render_extent,r.display_extent.map(n=>Math.max(1,Math.floor(n/r.device_ratio*Math.min(r.device_ratio,chips[wanted])))));
  assert.equal(r.current_credit[1],r.target_owned_gpu_bytes);assert.equal(r.unacknowledged_credit,null);
  const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')));assert.equal(saved.maxRatio,chips[wanted]);
  if(opaque)for(const [key,value]of Object.entries(opaque))if(key!=='maxRatio')assert.deepEqual(saved[key],value,'opaque Custom changed: '+key);
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000031)),source,'Sharpness altered the Source game save');
  await page.screenshot({path:join(out,'settings-sharpness-'+wanted+'.png')});pictures.push({maxRatio:r.max_ratio,display:r.display_extent,world:r.render_extent,credit:r.current_credit});
 }
 // Leave a genuinely scaled world for the existing Settings/reload/recovery
 // continuation, while HUD and pointer coordinates keep their physical canvas.
 await page.keyboard.press('Enter');await settled();assert.equal((await status()).resolution.max_ratio,.75);
 const resized=()=>page.waitForFunction(()=>{const s=__rust.status(),c=__rust.contextStatus();return !c.resizing&&!c.draining&&s.width===Math.min(4096,Math.round(innerWidth*devicePixelRatio))&&s.height===Math.min(4096,Math.round(innerHeight*devicePixelRatio));},null,{timeout:45000});
 const size=page.viewportSize();await page.setViewportSize({width:840,height:600});await resized();
 st=await status();assert.deepEqual(st.resolution.viewport,[st.width,st.height]);assert.equal(st.resolution.max_ratio,.75);assert.deepEqual(st.game,held);
 await page.setViewportSize(size);await resized();
 for(let n=0;n<4&&(await state()).open;n++)await page.keyboard.press('Escape');
 return record('settings-sharpness',{pictures,scaled:(await status()).resolution,sourceSaveUnchanged:true});
}

// Settings > Graphics > Quality > People and moving cars on the actual Traffic
// City: shared chips and the bounded Other number through real keyboard and
// pointer input, reached through Quality by the population owner alone. Paused
// scalar changes only (shared NativeCrowd/NativeTraffic predicates); no roster/
// ID/draw/step/save change. A held City refuses before any write; a cancelled
// Source candidate keeps the accepted factors; a published one carries them
// with the SAME process-start room.
export async function observePopulation(page,out,record){
 const state=()=>page.evaluate(()=>__rust.settings.state());const status=()=>page.evaluate(()=>__rust.status());
 const focus=async row=>{for(let n=0;n<32;n++){const s=await state();if(s.items.rows.find(r=>r.selected)?.row===row)return s;await page.keyboard.press('ArrowDown');}throw Error('Settings row not reachable: '+row);};
 const stored=()=>page.evaluate(()=>({graphics:localStorage.getItem('graphics'),custom:localStorage.getItem('graphicsCustom')}));
 const quiescent=async()=>{let st=await status();for(let n=0;n<600&&st.streaming?.traffic?.population?.edit_gate!=null;n++)st=await page.evaluate(()=>__rust.step(1));assert.equal(st.streaming?.traffic?.population?.edit_gate,null,'City never reached a quiescent step boundary');return st;};
 const close=async()=>{for(let n=0;n<4&&(await state()).open;n++)await page.keyboard.press('Escape');};
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('third');await __rust.step(1);});
 const before=await stored();
 // 1. Held refusal: a live Crowd/Traffic/Scene phase closes both rows before
 // any scalar or preference change. Bounded; reported if never seen.
 const heldAt=await page.evaluate(async()=>{for(let n=0;n<240;n++){const st=await __rust.step(1);if(st.streaming?.traffic?.population?.edit_gate!=null){__rust.pause(true);return st.streaming.traffic.population;}}return null;});
 let refusal={observed:false};
 if(heldAt){
  await page.evaluate(()=>__rust.settings.open());let s=await state();
  assert(s.open&&(await status()).game.paused);assert(s.population.edit_gate,'held City published an open gate');
  assert(!s.supports.crowd_density&&!s.supports.traffic_density,'held City offered a population row: '+s.population.edit_gate);
  await focus('Graphics');await page.keyboard.press('Enter');s=await state();
  const quality=s.items.rows.find(r=>r.row==='Quality');assert.equal(quality.editable,s.supports.sharpness||s.supports.textures,'held population owner alone must not open Quality');
  if(quality.editable){
   await focus('Quality');await page.keyboard.press('ArrowRight');await focus('PopulationControls');await page.keyboard.press('Enter');s=await state();assert.equal(s.items.page,'Population');
   for(const row of ['CrowdDensity','TrafficDensity']){await focus(row);s=await state();assert(!s.items.rows.find(r=>r.row===row).editable);assert.equal(s.items.message,'PEOPLE AND TRAFFIC CANNOT CHANGE RIGHT NOW');for(const key of ['ArrowLeft','ArrowRight','Enter'])await page.keyboard.press(key);assert(!(await state()).population_entry);}
  }
  s=await state();assert.deepEqual([s.population.accepted.crowd,s.population.accepted.traffic],[heldAt.crowd,heldAt.traffic]);assert.deepEqual(await stored(),before,'held City wrote a preference');
  refusal={observed:true,gate:s.population.edit_gate};await close();await page.evaluate(()=>__rust.pause(false));
 }
 // 2. Quiescent paused edits through the ordinary rows.
 let st=await quiescent();
 const start=st.streaming?.traffic?.population;assert(start,'actual Source City population snapshot absent');
 assert(start.constructor_room>=2&&start.constructor_room<=10);assert.equal(start.constructor_count,1200*start.constructor_room);
 assert.equal(start.logical_capacity,start.constructor_count+16);assert.equal(start.simple_capacity,start.logical_capacity+66);assert.equal(start.local_physics_limit,48);
 const openPopulation=async()=>{
  await page.keyboard.press('Escape');let s=await state();assert(s.open&&(await status()).game.paused);
  assert(s.supports.crowd_density&&s.supports.traffic_density,'People/Moving cars gate: '+s.population.edit_gate);
  await focus('Graphics');await page.keyboard.press('Enter');s=await state();
  assert(s.items.rows.find(r=>r.row==='Quality')?.editable,'Quality must open for the actual population owner alone (shared sop-app Quality navigation)');
  await focus('Quality');await page.keyboard.press('ArrowRight');await focus('PopulationControls');await page.keyboard.press('Enter');
  s=await state();assert.equal(s.items.page,'Population');assert.deepEqual(s.items.rows.map(r=>r.row),['CrowdDensity','TrafficDensity','PopulationBack']);
  assert(s.items.rows[0].editable&&s.items.rows[1].editable,'actual People/Moving cars rows');return s;
 };
 let s=await openPopulation();
 const game=(await status()).game,clock=(await status()).progress.clock,draws=await page.evaluate(()=>__rust.randomDraws());
 st=await status();const people=st.streaming.traffic.crowd,actors=st.streaming.traffic.actors,namespace=st.streaming.traffic.namespace_capacity,epoch=st.streaming.physics.epoch;
 assert.equal(people.source.factor,start.crowd,'shared Crowd owner and City snapshot disagree');
 const save=await page.evaluate(()=>__rust.exportSource(1700000000051));
 const opaque=before.custom?JSON.parse(before.custom):null;const sound=s.sound.on;
 const now={crowd:start.crowd,traffic:start.traffic};
 const unfactored=c=>({...c,source:{...c.source,factor:null}});
 const check=async(key,wanted)=>{
  now[key]=wanted;s=await state();st=await status();const p=st.streaming.traffic.population;
  assert.deepEqual([s.population.accepted.crowd,s.population.accepted.traffic],[now.crowd,now.traffic],key+' refused: '+JSON.stringify(s.population));
  assert.deepEqual([p.crowd,p.traffic],[now.crowd,now.traffic]);
  assert.deepEqual([p.constructor_room,p.constructor_count,p.logical_capacity,p.simple_capacity],[start.constructor_room,start.constructor_count,start.logical_capacity,start.simple_capacity],'paused edit changed the process room');
  const crowd=st.streaming.traffic.crowd;assert.equal(crowd.source.factor,now.crowd,'shared Crowd owner did not take the People factor');
  assert.deepEqual(unfactored(crowd),unfactored(people),'paused edit touched the Source Crowd roster/poses/steps');
  assert.deepEqual(st.streaming.traffic.actors,actors,'paused edit touched Traffic');assert.equal(st.streaming.traffic.namespace_capacity,namespace);assert.equal(st.streaming.physics.epoch,epoch);
  assert.equal(await page.evaluate(()=>localStorage.getItem('graphics')),'custom');
  const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')));assert.equal(saved[key],wanted);
  if(opaque)for(const [k,value]of Object.entries(opaque))if(k!=='traffic'&&k!=='crowd')assert.deepEqual(saved[k],value,'opaque Custom changed: '+k);
  assert.deepEqual(st.game,game);assert.equal(st.progress.clock,clock);assert.equal(await page.evaluate(()=>__rust.randomDraws()),draws,'paused edit drew random numbers');
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000051)),save,'population edit altered the Source game save');
 };
 // People in the streets: shared chips, then Other above the start room.
 await focus('CrowdDensity');
 for(let n=0;n<7&&(await state()).population.accepted.crowd!==.25;n++)await page.keyboard.press('ArrowLeft');
 await check('crowd',.25);await page.keyboard.press('ArrowRight');await check('crowd',.5);
 const over=Math.min(10,start.constructor_room+.5);
 for(let n=0;n<6&&!(await state()).population_entry;n++)await page.keyboard.press('ArrowRight');
 s=await state();assert(s.population_entry,'People Other field did not open');
 await page.keyboard.type(String(over).replace('.',','));await page.keyboard.press('Enter');await check('crowd',over);
 if(over>start.constructor_room){s=await state();assert.equal(s.items.message,'MORE PEOPLE NEED A RESTART - CURRENT ROOM KEPT');}
 // Moving cars: chips, then Other with Czech comma/controller tenths/Backspace.
 await page.keyboard.press('ArrowDown');s=await state();assert(s.items.rows[1].selected&&s.items.rows[1].editable);
 for(let n=0;n<7&&(await state()).population.accepted.traffic!==.25;n++)await page.keyboard.press('ArrowLeft');
 await check('traffic',.25);await page.keyboard.press('ArrowRight');await check('traffic',.5);
 for(let n=0;n<6&&!(await state()).population_entry;n++)await page.keyboard.press('ArrowRight');
 s=await state();assert(s.population_entry,'Other field did not open');assert.equal(s.items.message,'ENTER ACCEPTS NUMBER - ESC CANCELS');
 await page.keyboard.type('1,3');s=await state();assert.equal(s.items.rows[1].value,'1.3','Czech comma/digits not taken');
 await page.keyboard.press('ArrowUp');s=await state();assert.equal(s.items.rows[1].value,'1.4','controller tenths step');
 await page.keyboard.press('Backspace');await page.keyboard.type('7');s=await state();assert.equal(s.items.rows[1].value,'1.7');
 await page.keyboard.press('KeyM');s=await state();assert(s.population_entry&&s.sound.on===sound,'focused field leaked a gameplay key');
 await page.screenshot({path:join(out,'settings-population-other.png')});
 await page.keyboard.press('Enter');await check('traffic',1.7);
 // Escape cancels an open field; pointer focus cancels without applying.
 await page.keyboard.press('ArrowRight');await page.keyboard.type('9');await page.keyboard.press('Escape');
 s=await state();assert(s.open&&!s.population_entry&&s.items.page==='Population');await check('traffic',1.7);
 await page.keyboard.press('ArrowRight');await page.keyboard.type('4');await page.locator('#settings-row-0').click();
 s=await state();assert(!s.population_entry&&s.items.rows[0].selected,'pointer did not cancel the field');await check('traffic',1.7);
 const live={...now},liveStored=await stored();await close();
 // 3. Cancelled Source candidate: no edit while it is in flight; old City,
 // accepted factors and opaque preferences untouched.
 const canceled=await page.evaluate(async raw=>{
  __rust.pause(true);const before=__rust.status();
  const pending=__rust.importSource(raw).then(()=>({ok:true}),error=>({error:String(error)}));
  const middle=__rust.status(),settings=__rust.settings.state();__rust.settings.escape();const outcome=await pending;
  return{before,middle,settings,outcome,after:__rust.status()};
 },save);
 assert(canceled.middle.streaming.arrival_candidate.pending,'real Source replacement must stage before publication');
 assert.equal(canceled.settings.population.edit_gate,'Source arrival in flight');assert(!canceled.settings.supports.crowd_density&&!canceled.settings.supports.traffic_density);
 assert.match(canceled.outcome.error,/Arrival canceled/);assert.equal(canceled.after.streaming.physics.epoch,canceled.before.streaming.physics.epoch);
 {const p=canceled.after.streaming.traffic.population;assert.deepEqual([p.crowd,p.traffic,p.constructor_room],[live.crowd,live.traffic,start.constructor_room]);}
 assert.deepEqual(await stored(),liveStored,'cancelled candidate changed preferences');
 // 4. Published Source candidate (new Scene): CURRENT accepted factors, SAME
 // process room, even though saved Custom crowd now asks for a larger room.
 await page.evaluate(()=>__rust.pause(false));
 await page.evaluate(raw=>__rust.importSource(raw),save);await page.evaluate(()=>__rust.resume());
 await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
 st=await quiescent();
 const fresh=st.streaming.traffic.population;assert(st.streaming.physics.epoch>epoch,'Source load did not publish a new Scene');
 assert.deepEqual([fresh.crowd,fresh.traffic],[live.crowd,live.traffic],'new Scene reverted the accepted factors');
 assert.deepEqual([fresh.constructor_room,fresh.logical_capacity,fresh.simple_capacity],[start.constructor_room,start.logical_capacity,start.simple_capacity],'new Scene reread the process room');
 assert.equal(st.streaming.traffic.crowd.source.factor,live.crowd);assert.equal(st.streaming.traffic.crowd.source.constructor_room,start.constructor_room);
 assert.deepEqual(await stored(),liveStored,'Source load changed preferences');
 // 5. Restore the start factors through the same ordinary rows.
 s=await openPopulation();
 st=await status();
 const scene={crowd:st.streaming.traffic.crowd,actors:st.streaming.traffic.actors,epoch:st.streaming.physics.epoch,game:st.game,clock:st.progress.clock,
  draws:await page.evaluate(()=>__rust.randomDraws()),save:await page.evaluate(()=>__rust.exportSource(1700000000051))};
 for(const [row,key]of [['CrowdDensity','crowd'],['TrafficDensity','traffic']]){
  await focus(row);const target=start[key];
  for(let n=0;n<7&&(await state()).population.accepted[key]!==target;n++)await page.keyboard.press('ArrowLeft');
  if((await state()).population.accepted[key]!==target){for(let n=0;n<8&&!(await state()).population_entry;n++)await page.keyboard.press('ArrowRight');await page.keyboard.type(String(target));await page.keyboard.press('Enter');}
  s=await state();assert.equal(s.population.accepted[key],target,key+' restore refused');
 }
 // Same paused invariants against the new Scene's own roster/save.
 st=await status();
 assert.deepEqual(unfactored(st.streaming.traffic.crowd),unfactored(scene.crowd),'restore touched the new Scene Crowd');assert.deepEqual(st.streaming.traffic.actors,scene.actors);
 assert.equal(st.streaming.physics.epoch,scene.epoch);assert.deepEqual(st.game,scene.game);assert.equal(st.progress.clock,scene.clock);assert.equal(await page.evaluate(()=>__rust.randomDraws()),scene.draws);
 assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000051)),scene.save,'restore altered the Source game save');
 {const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')));assert.deepEqual([saved.crowd,saved.traffic],[start.crowd,start.traffic]);}
 await close();
 return record('settings-population',{reachable:true,start,refusal,people:{chips:[.25,.5],other:over},traffic:{chips:[.25,.5],other:1.7},
  canceled_candidate:{gate:canceled.settings.population.edit_gate,kept:live},new_scene:{epoch:st.streaming.physics.epoch,crowd:fresh.crowd,traffic:fresh.traffic,room:fresh.constructor_room},restored:{crowd:start.crowd,traffic:start.traffic},
  scope:'Paused People and Moving cars scalars through shared chips/Other with Source graphicsCustom; shared Crowd/Traffic edit predicates; no Crowd roster/Traffic/game/RNG/save change; cancelled candidate keeps and published candidate carries accepted factors with the process-start room. Live density outcome, R>2 fit and device acceptance remain Root gates.'});
}

// Reuses observeSettings' existing one reload/recovery continuation. The live
// action itself may only store Source next-start intent, never resize a bank.
async function nextStartTextures(page,out,record,desired){
 const state=()=>page.evaluate(()=>__rust.settings.state());const status=()=>page.evaluate(()=>__rust.status());
 let st=await status();const active=st.texture_resolution;assert(active?.live_ready,'actual Source image owner absent');
 const original_active=active.active==='Half',original_requested=active.requested_half,wanted=desired??!original_active;
 await page.evaluate(()=>__rust.settings.open());await page.locator('#settings-tab-main').click();
 const focus=async row=>{for(let n=0;n<32;n++){const s=await state();if(s.items.rows.find(r=>r.selected)?.row===row)return;await page.keyboard.press('ArrowDown');}throw Error('Settings row not reachable: '+row);};
 await focus('Graphics');await page.keyboard.press('Enter');await focus('Quality');await page.keyboard.press('ArrowRight');
 await focus('RoofControls');await page.keyboard.press('Enter');await focus('TextureResolution');
 let s=await state();assert(s.items.rows.find(r=>r.row==='TextureResolution').editable);
 st=await status();const held=st.game,source=await page.evaluate(()=>__rust.exportSource(1700000000041));
 const before=await page.evaluate(()=>{try{return JSON.parse(localStorage.getItem('graphicsCustom'));}catch{return null;}});
 if(s.graphics.textures_requested_half!==wanted)await page.locator('#settings-rows [aria-selected=true]').click();
 s=await state();st=await status();assert.equal(s.graphics.textures_requested_half,wanted,'next-start choice refused');
 assert.equal(st.texture_resolution.active,active.active);assert.deepEqual(st.texture_resolution.images,active.images);assert.equal(st.texture_resolution.row_cpu_bytes,active.row_cpu_bytes);
 assert.equal(st.texture_resolution.next_start,wanted!==original_active);assert.deepEqual(st.game,held);
 const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('graphicsCustom')));assert.equal(saved.textures,wanted?'half':'full');
 if(before)for(const [key,value]of Object.entries(before))if(key!=='textures')assert.deepEqual(saved[key],value,'opaque Custom changed: '+key);
 assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000041)),source,'next-start texture choice changed the Source save');
 await page.screenshot({path:join(out,'settings-textures-request-'+(wanted?'half':'full')+'.png')});
 for(let n=0;n<4&&(await state()).open;n++)await page.keyboard.press('Escape');
 return record('settings-textures-request',{original_active,original_requested,requested:wanted,live_images_unchanged:active.images});
}

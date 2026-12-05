// Browser Settings through the shared Rust rows (sop_app::settings): real
// keyboard Escape/arrows/Enter and pointer input, Source playerView
// persistence and explicit gates. No world edits; not a device/XR receipt.
import assert from 'node:assert/strict';
import {join} from 'node:path';
const STORED=['playerView','motionBlur','minimap','crashSlowMo','firstPersonOptions','graphics','graphicsCustom','reflections','water'];
const LEVEL={auto:'Auto (high)',ultra:'Ultra',high:'High',medium:'Medium',low:'Low',lowest:'Lowest',custom:'Custom'};
const WET={none:'No reflections',lights:'Lights reflect',mirror:'Full mirror (demanding)'};
export async function observeSettings(page,out,record){
 await page.evaluate(()=>{__rust.pause(false);__rust.view('third');__rust.step(1);});
 const settings=()=>page.evaluate(()=>__rust.settings.state());
 const status=()=>page.evaluate(()=>__rust.status());
 const stored=()=>page.evaluate(keys=>Object.fromEntries(keys.map(k=>[k,localStorage.getItem(k)])),STORED);
 const before=await stored();
 let s=await settings();
 assert(!s.open,'Settings open during play');assert.equal(s.handling,'physical');
 assert.deepEqual(s.supports,{first_person:false,motion_blur:false,minimap:false,glow:false,ambient:false,reflections:false},'browser claims an owner it lacks');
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
 // Rows without a browser owner: stored values shown, no edits, no writes.
 for(let i=1;i<6;i++){
  await page.keyboard.press('ArrowDown');s=await settings();
  const row=s.items.rows[i];assert(row.selected,`row ${i} not selected`);
  if(row.row==='Graphics'){
   // Opens the Graphics page (visited below); arrows change nothing here.
   assert(row.editable);assert.equal(s.items.message,'ENTER OPENS GRAPHICS');
   for(const key of ['ArrowLeft','ArrowRight'])await page.keyboard.press(key);
   s=await settings();assert.equal(s.items.page,'Main');continue;
  }
  assert(!row.editable,`${row.row} is editable without an owner`);
  for(const key of ['ArrowLeft','ArrowRight','Enter'])await page.keyboard.press(key);
  s=await settings();
  assert.equal(s.items.message,row.row==='CarHandling'?'PHYSICAL IS THE ONLY HANDLING':'NOT AVAILABLE IN THIS GAME YET');
  assert.equal(await page.locator('#settings-message').textContent(),s.items.message);
 }
 assert.equal(s.items.rows[2].value,LEVEL[before.graphics]??LEVEL.auto,'stored graphics choice not shown');
 assert.equal(s.items.rows[3].value,before.minimap==='off'?'Off':'On','stored minimap not shown');
 await page.screenshot({path:join(out,'settings-gates.png')});
 const after=await stored();
 for(const k of STORED.filter(k=>k!=='playerView'))assert.equal(after[k],before[k],`gate wrote ${k}`);
 const paused=record('settings-paused-held',await page.evaluate(()=>__rust.step(30,{throttle:1})));
 assert.deepEqual(paused.game,held,'Settings advanced gameplay');
 // Pointer/touch: a tap selects a row, a tap on the selected row chooses it.
 await page.locator('#settings-row-0').click();s=await settings();assert(s.items.rows[0].selected);assert.equal(s.view,'third');
 await page.locator('#settings-row-0').click();s=await settings();assert.equal(s.view,'overhead');
 await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowRight');s=await settings();assert.equal(s.view,'third');
 // Graphics page: the browser draws no post chain or reflections yet, so
 // every Source graphics row shows its stored value as a gate; nothing written.
 await page.keyboard.press('ArrowDown');await page.keyboard.press('ArrowDown');s=await settings();
 assert.equal(s.selected,'Graphics');
 await page.keyboard.press('Enter');s=await settings();
 assert.equal(s.items.page,'Graphics','Enter did not open the Graphics page');
 assert.equal(await page.locator('#settings-rows [role=option]').count(),6);
 assert.deepEqual(s.items.rows.map(r=>r.row),['Quality','Glow','Ambient','WetStreets','Water','MotionBlur']);
 for(let i=0;i<6;i++){
  s=await settings();const row=s.items.rows[i];assert(row.selected&&!row.editable,`${row.row} is editable without an owner`);
  for(const key of ['ArrowLeft','ArrowRight','Enter'])await page.keyboard.press(key);
  s=await settings();
  assert.equal(s.items.message,row.row==='Quality'?'GRAPHICS LEVELS ARE NOT IN THIS GAME YET':'NOT AVAILABLE IN THIS GAME YET');
  await page.keyboard.press('ArrowDown');
 }
 s=await settings();
 assert.equal(s.items.rows[0].value,LEVEL[before.graphics]??LEVEL.auto);
 assert.equal(s.items.rows[3].value,WET[before.reflections]??WET.lights,'stored reflections not shown');
 assert.equal(s.items.rows[5].value,before.motionBlur==='off'?'Off':'On','stored motion blur not shown');
 await page.screenshot({path:join(out,'settings-graphics-gates.png')});
 const untouched=await stored();
 for(const k of STORED.filter(k=>k!=='playerView'))assert.equal(untouched[k],before[k],`graphics gate wrote ${k}`);
 // Escape closes Settings and resumes; V continues from the applied camera.
 await page.keyboard.press('Escape');s=await settings();
 assert(!s.open&&!(await status()).game.paused,'Escape did not close Settings and resume');
 assert(await page.locator('#settings').isHidden());
 await page.keyboard.press('KeyV');assert.equal((await status()).game.view,'eye','V did not continue from the Settings camera');
 await page.keyboard.press('KeyV');await page.keyboard.press('KeyV');assert.equal((await status()).game.view,'third');
 // P remains a plain pause without Settings; Escape then resumes.
 await page.keyboard.press('KeyP');s=await settings();assert(!s.open&&(await status()).game.paused);
 await page.keyboard.press('Escape');assert(!(await status()).game.paused);
 const resumed=record('settings-resumed',await page.evaluate(()=>__rust.step(1)));assert(!resumed.game.paused);
 return {passed:true,stored_view:await page.evaluate(()=>localStorage.getItem('playerView')),lang:s.lang,
  scope:'Real browser keyboard/pointer Settings through shared Rust rows: Escape pause/open/close, Camera view with Source playerView, gated rows unchanged. Controller/screen reader/device acceptance and reload-applied start view remain unqualified here.'};
}

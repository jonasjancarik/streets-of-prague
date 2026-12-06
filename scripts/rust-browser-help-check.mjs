import assert from 'node:assert/strict';
import {join} from 'node:path';
const freeze=s=>({elapsed:s.game.elapsed,clock:s.progress.clock,
 walker:[s.game.walker.x,s.game.walker.y,s.game.walker.h],
 car:[s.game.car.x,s.game.car.y,s.game.car.h,s.game.car.vx,s.game.car.vy]});
// Reuses the ordinary browser route and its real current ownership. No actor,
// clock, car, language preference or collision receipt is injected.
export async function observeHelp(page,out,label,language){
 const before=await page.evaluate(()=>__rust.status()),url=page.url();
 assert(!before.game.paused,'ordinary help check starts in running play');
 await page.keyboard.down('w');await page.keyboard.press('F1');
 const card=await page.evaluate(()=>__rust.help.status()),held=await page.evaluate(()=>__rust.status());
 assert(card.open&&card.focused&&held.game.paused);
 assert.equal(card.mode==='foot',!held.game.driving);
 if(language)assert.equal(card.language,language);
 assert(card.keys.some(k=>k.key==='E')&&card.keys.some(k=>k.key==='F5'));
 await page.keyboard.down('q');await page.evaluate(()=>__rust.step(24,{throttle:1,steer:1,handbrake:true}));
 assert.deepEqual(freeze(await page.evaluate(()=>__rust.status())),freeze(held),'help advanced the real game');
 await page.keyboard.up('w');await page.keyboard.up('q');
 await page.keyboard.press('F5');assert.equal(page.url(),url);assert(await page.evaluate(()=>!!__rust&&__rust.help.status().open));
 await page.screenshot({path:join(out,'keyboard-help-'+label+'.png')});
 await page.keyboard.press('Escape');
 const closed=await page.evaluate(()=>({card:__rust.help.status(),state:__rust.status(),focused:document.activeElement?.id}));
 assert(!closed.card.open&&!closed.state.game.paused);assert.equal(closed.state.controls_help.cpu_bytes,0);
 assert.equal(closed.focused,'game','closing help did not restore game focus');
 // A pre-existing pause survives a nested keyboard card, without a world tick.
 await page.evaluate(()=>__rust.pause(true));const paused=freeze(await page.evaluate(()=>__rust.status()));
 await page.keyboard.press('F1');assert(await page.evaluate(()=>__rust.help.status().open));
 await page.locator('#keyboard-help button').click();
 assert((await page.evaluate(()=>__rust.status())).game.paused);
 assert.deepEqual(freeze(await page.evaluate(()=>__rust.status())),paused);
 await page.evaluate(()=>__rust.pause(false));
 return {mode:card.mode,language:card.language,keys:card.keys.map(k=>k.key),real_pause:true,prior_pause:true,focus_restored:true,f5_retained:true};
}

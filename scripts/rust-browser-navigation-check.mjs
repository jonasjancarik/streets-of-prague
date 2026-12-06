// Bounded browser Source directions observer (`--navigation`, with `--traffic`).
// Ordinary controls only: N/Enter/Escape/K/P/E keys, real pointer clicks on the
// displayed map and its buttons, and ordinary throttle/Shift steps. The route,
// target, pose and car are the game's own; nothing is injected. Correctness
// only: no performance, visual or device qualification is claimed here.
import assert from 'node:assert/strict';

// Source satnav.ts signal() recomputed from the published turns/station/speed.
function sourceSignal(turns,station,speed){
 if(!Number.isFinite(station)||!Number.isFinite(speed))return null;
 const ahead=Math.max(35,speed*4),next=turns.find(t=>t.at-station>-12);
 if(!next||next.at-station>ahead)return null;
 return next.kind==='right'||next.kind==='keep-right'?'right':'left';
}
const lit=clock=>((clock*1.5)%1+1)%1<.5;
const storage=page=>page.evaluate(()=>{const o={};for(let i=0;i<localStorage.length;i++){const k=localStorage.key(i);if(!k.startsWith('save:')&&k!=='rust-browser:last-slot')o[k]=localStorage.getItem(k);}return o;});
const keysOf=doc=>({top:Object.keys(doc).sort(),car:doc.car?Object.keys(doc.car).sort():null});

export async function observeNavigation(page,out,record){
 const status=()=>page.evaluate(()=>__rust.status());
 const nav=()=>page.evaluate(()=>__rust.navigation());
 const step=(n,input={})=>page.evaluate(([n,input])=>__rust.step(n,input),[n,input]);
 const report={ordinary_controls:['KeyN','pointer click on map','map button','Enter','Escape','KeyK','KeyP','KeyE','throttle+Shift steps'],picks:[]};
 const prefs=await storage(page);
 const saveBefore=JSON.parse(await page.evaluate(()=>__rust.saveSlot('hand:1700000000101',1700000000101)));
 // Availability is the real City/arrival readiness, explained when absent.
 const deadline=Date.now()+120000;
 for(let n=await nav();!n.map.available;n=await nav()){assert(Date.now()<deadline,'map availability: '+JSON.stringify(n.map));assert(n.map.text,'unavailable map must explain why');await step(30);}
 let s=await status();
 assert(s.directions,'traffic profile owns Source directions');
 report.funding=s.directions.funding;report.kit=s.directions.kit;
 assert(s.directions.kit.funded&&s.directions.kit.prepared===s.graphics.generation,'funded ribbon/indicator kit on the current renderer: '+JSON.stringify(s.directions.kit));
 assert.equal(s.directions.funding.queue_images,1,'browser one-submission Queue window');
 assert(s.directions.indicators.render.prepared&&s.directions.indicators.render.buffer_bytes===96,'indicator kit uniform');
 assert(s.directions.ribbon.render&&s.directions.ribbon.render.buffer_bytes>0,'prepared route ribbon');

 // Open with N, click an actual street of the displayed map, confirm with the button.
 async function choose(attempt){
  await page.keyboard.press('KeyN');
  await page.waitForFunction(()=>__rust.map.shown(),null,{timeout:10000});
  assert(await page.evaluate(()=>__rust.map.paused()),'map holds the page-owned pause');
  const frames=(await status()).frames;
  await page.waitForFunction(f=>__rust.status().frames>f+2&&__rust.map.segments(),frames,{timeout:20000});
  const pick=await page.evaluate(attempt=>{
   const v=__rust.map.view(),seg=__rust.map.segments(),c=__rust.map.canvas();
   const k=c.height/(2*v.half_height),[cx,cy]=v.picture.centre,want=[320,420,250][attempt]??300;let best=null;
   for(let i=0;i<seg.length;i+=4){
    const x=cx+(seg[i]+seg[i+2])/2,y=cy+(seg[i+1]+seg[i+3])/2,d=Math.hypot(x-v.me[0],y-v.me[1]);
    if(d<180||d>520)continue;
    const px=c.width/2+(x-v.centre[0])*k,py=c.height/2-(y-v.centre[1])*k;
    if(px<24||py<24||px>c.width-24||py>c.height-24)continue;
    if(!best||Math.abs(d-want)<Math.abs(best.d-want))best={x,y,px,py,d};
   }
   return best&&{clientX:c.left+best.px,clientY:c.top+best.py,point:[best.x,best.y],distance:best.d,metres_per_px:2*v.half_height/c.height,backing:c.backing,css:[c.width,c.height]};
  },attempt);
  assert(pick,'no displayed street at a drivable distance on the map');
  await page.mouse.click(pick.clientX,pick.clientY);
  await page.waitForFunction(()=>__rust.map.view()?.selected,null,{timeout:30000});
  const view=await page.evaluate(()=>__rust.map.view());
  const err=Math.hypot(view.selected.point[0]-pick.point[0],view.selected.point[1]-pick.point[1]);
  assert(err<=2*pick.metres_per_px,'CSS-pixel hit test lands on the clicked map point: '+err);
  await page.click('#map-go');
  await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
  assert(!(await page.evaluate(()=>__rust.map.paused())),'closing the map restores the previous (running) pause');
  report.picks.push({pick,selected:view.selected,hit_error_m:err});
  return view.selected;
 }

 // Shared route publication: the Satnav plans on the actual graph; the ribbon shows.
 let selected,d;
 for(let attempt=0;attempt<3;attempt++){
  selected=await choose(attempt);
  s=await status();assert.deepEqual(s.directions.satnav.goal?.point,selected.point,'picked goal is the Satnav goal');
  const until=Date.now()+90000;
  for(;;){
   s=await step(10);d=s.directions;
   if(d.satnav.shown&&d.ribbon.visible&&d.satnav.turns?.length)break;
   if(d.satnav.plans>0&&!d.satnav.hold&&d.satnav.shown&&!d.satnav.turns?.length)break;
   assert(Date.now()<until,'route publication: '+JSON.stringify({hold:d.satnav.hold,plans:d.satnav.plans,shown:d.satnav.shown,line:d.line,error:d.line_error}));
  }
  if(d.satnav.turns?.length)break;
 }
 record('navigation-route',s);
 assert(d.satnav.driving&&d.satnav.shown&&d.line.visible&&d.line.driving,'actual driving line');
 assert(d.ribbon.visible&&d.ribbon.render.visible&&d.ribbon.render.indices>0,'route ribbon drawn');
 assert(d.uploads.geometry>=1&&d.line_budget,'funded geometry upload and route values');
 assert(d.satnav.turns.length>0,'a route with a turn to indicate');
 const card=(await nav()).card;assert(card.length&&card[0],'directions card');report.card=card;

 // Drive the route with ordinary throttle and Shift (lane assist takes its turns).
 let seenLit=0,seenDark=0,expected=0,preference=false,owner=null;
 const driveUntil=Date.now()+150000;
 for(let n=0;n<300&&!(seenLit>2&&seenDark>2);n++){
  assert(Date.now()<driveUntil,'indicator drive deadline');
  s=await step(4,{throttle:.55,run:true});d=s.directions;
  preference||=d.lane_assist.satnav_preference===true;
  const f=d.indicators.frame;if(!f||!d.satnav.target)break;
  const want=d.ribbon.visible?sourceSignal(d.satnav.turns||[],d.satnav.station,f.input.speed):null;
  assert.equal(f.input.signal,want,'shared Source signal window');
  if(f.input.on){
   expected++;owner??=f.input.on[0];
   assert.deepEqual(f.input.on[0],owner,'one car owner while signalling');
   if(f.pose&&f.window){assert.equal(f.published,lit(f.clock),'1.5Hz half-beat');if(f.published)seenLit++;else seenDark++;}
  }else assert(!f.published,'no glow without signal');
 }
 report.indicators={expected,lit:seenLit,dark:seenDark,owner,satnav_preference:preference};
 assert(expected>0&&seenLit>0&&seenDark>0,'actual lit and dark indicator frames: '+JSON.stringify(report.indicators));
 assert(preference,'Shift assist borrowed the shown driving route');

 // Pause: the real fixed clock holds the phase; presentation continues.
 await page.keyboard.press('KeyP');
 const held=await status();const heldFrames=held.frames;
 const after=await step(30);
 assert.equal(after.directions.indicators.clock,held.directions.indicators.clock,'pause cannot advance the blink phase');
 assert.equal(after.directions.indicators.steps,held.directions.indicators.steps);
 await page.keyboard.press('KeyP');
 report.pause={clock:held.directions.indicators.clock,frames:[heldFrames,after.frames]};

 // The map over a pending route: rendering and the ribbon stay; Escape restores play.
 await page.keyboard.press('KeyN');
 await page.waitForFunction(()=>__rust.map.shown(),null,{timeout:10000});
 const mapFrames=(await status()).frames;
 await page.waitForFunction(f=>__rust.status().frames>f+3,mapFrames,{timeout:20000});
 s=await status();
 assert(s.directions.satnav.goal&&s.directions.ribbon.visible,'route stays shown while the map is up');
 await page.keyboard.press('Escape');
 await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
 assert(!(await page.evaluate(()=>__rust.map.paused())));

 // GPU recovery: same CPU Satnav and phase owner, kits re-prepared and funded.
 const before=await status();
 await page.evaluate(()=>__rust.recoverGraphics());
 s=await step(6,{throttle:.3,run:true});
 assert.equal(s.graphics.generation,before.graphics.generation+1);
 assert.equal(s.directions.kit.prepared,s.graphics.generation,'re-prepared kit');
 assert.deepEqual(s.directions.satnav.goal,before.directions.satnav.goal,'recovery keeps the picked place');
 assert(s.directions.ribbon.visible||!s.directions.satnav.shown,'ribbon re-uploaded on the new renderer');
 report.recovery={generation:s.graphics.generation,uploads:s.directions.uploads};

 // Exit and re-enter with E: no car, no indicator; the card asks for a car.
 await page.keyboard.press('KeyE');s=await step(180);
 assert(!s.game.driving);assert.equal(s.directions.indicators.owner,null,'exit resets the phase owner');
 assert(!s.directions.indicators.frame?.published,'no glow on foot');
 report.on_foot_card=(await nav()).card;
 await page.keyboard.press('KeyE');s=await step(180);assert(s.game.driving,'re-entered the same car');

 // Stop navigating from the map (K): no target, no line, no glow.
 await page.keyboard.press('KeyN');
 await page.waitForFunction(()=>__rust.map.shown(),null,{timeout:10000});
 await page.keyboard.press('KeyK');
 await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
 s=await step(10);
 assert(!s.directions.satnav.target&&!s.directions.ribbon.visible&&!s.directions.line_budget,'stop navigating releases the route');
 assert(!s.directions.indicators.frame?.published);

 // Source saves and preferences stay canonical: no navigation field is written.
 const saveAfter=JSON.parse(await page.evaluate(()=>__rust.saveSlot('hand:1700000000102',1700000000102)));
 assert.deepEqual(keysOf(saveAfter),keysOf(saveBefore),'Source save fields unchanged by navigation');
 assert.deepEqual(await storage(page),prefs,'stored preferences unchanged by navigation');
 report.cpu=(await status()).cpu_ledger?.owners?.directions??null;
 return report;
}

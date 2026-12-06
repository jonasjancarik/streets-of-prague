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
// Source dev.ts fold (NFD, combining marks removed, lowercase).
const fold=s=>s.normalize('NFD').replace(/[̀-ͯ]/g,'').toLowerCase();

// Find a place (F) on the open map with ordinary typing, arrows, Enter and
// the map's own "Drive here". Names come from the area's real names.json via
// the shared Rust parser; coordinates/links are Source forms. The centre of
// the actual Ujezd index bbox [14.3985,50.0765,14.4155,50.0865] is its map
// origin (a street block on Kampa/Ujezd); Vaclavske namesti (inside Prague,
// past this map) and Brno (outside Prague) must be refused plainly. Any
// geocoding request fails the check: this browser offers no online lookup.
async function observeFind(page,status,step){
 const report={};
 const external=[];const watch=r=>{if(/nominatim|geocod/i.test(r.url()))external.push(r.url());};page.on('request',watch);
 const ui=()=>page.evaluate(()=>__rust.map.search());
 const owner=async()=>(await status()).directions.map.search;
 const goal=async()=>(await status()).directions.satnav.goal;
 async function openFind(){
  await page.keyboard.press('KeyN');
  await page.waitForFunction(()=>__rust.map.shown(),null,{timeout:10000});
  await page.keyboard.press('KeyF');
  await page.waitForFunction(()=>{const s=__rust.map.search();return s.shown&&s.focused;},null,{timeout:10000});
  assert(await page.evaluate(()=>__rust.map.paused()),'Find a place keeps the map’s pause');
 }
 async function typeQuery(text){
  await page.keyboard.press('Control+A');await page.keyboard.press('Backspace');
  await page.keyboard.type(text,{delay:10});
  await page.waitForFunction(t=>__rust.map.search().view?.query===t,text,{timeout:10000});
  const u=await ui();
  assert(u.shown&&u.focused&&await page.evaluate(()=>__rust.map.shown()&&__rust.map.paused()),'typing stays in the field (no map, pause or game key)');
  return u;
 }
 const before=await goal();
 await openFind();
 await page.waitForFunction(()=>!['waiting','loading'].includes(__rust.status().directions.map.search?.names),null,{timeout:30000});
 let o=await owner();report.names=o.names;report.funding=o.funding;report.catalogue=o.catalogue;
 assert.equal(o.funding.ui,16384,'search owner prepaid from the Source Cache');assert(o.funding.ui_required<=o.funding.ui);
 assert.equal(o.address_lookup,'unavailable');
 if(o.names==='ready'){
  assert(o.catalogue.rows>0&&o.catalogue.credit>=o.catalogue.retained_bytes,'catalogue paid by its exact invoice: '+JSON.stringify(o.catalogue));
  // Accent-free typing finds the real Czech street name (Source fold/rank).
  let u=await typeQuery('vsehrd');
  assert(u.rows.length>0&&u.rows.length<=8,'at most eight local results');
  assert(u.rows.every(r=>fold(r.label).includes('vsehrd')),'every result contains the folded query');
  assert(u.rows.some(r=>r.label==='Všehrdova'),'the map’s own Všehrdova (named in its street tiles) is in its names.json: '+JSON.stringify(u.rows));
  for(let n=0;n<8&&!(u.rows.find(r=>r.selected)?.label==='Všehrdova');n++){await page.keyboard.press('ArrowDown');u=await ui();}
  assert.equal(u.rows.find(r=>r.selected)?.label,'Všehrdova','arrows select the result');
  o=await owner();const hit=o.hits.find(h=>h.label==='Všehrdova');assert(hit&&!hit.geographic);
  await page.keyboard.press('Enter');
  await page.waitForFunction(()=>!__rust.map.search().shown&&__rust.map.view()?.selected,null,{timeout:30000});
  let v=await page.evaluate(()=>__rust.map.view());
  assert(await page.evaluate(()=>__rust.map.shown()&&__rust.map.paused()),'choosing a result keeps the map up and paused');
  assert.equal(v.selected.name,'Všehrdova','the result keeps its own name on the map');
  assert.deepEqual(v.selected.point,hit.point,'selected at the names.json point (map metres)');
  assert.deepEqual(v.centre,hit.point,'the map centres on the result');
  assert.deepEqual(await goal(),before,'nothing reaches the Satnav before Drive/Walk here');
  const go=await page.evaluate(()=>document.querySelector('#map-go').textContent);assert.equal(go,v.go,'drive/walk choice preserved');
  const plans=(await status()).directions.satnav.plans;
  await page.click('#map-go');
  await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
  assert(!(await page.evaluate(()=>__rust.map.paused())),'Drive here restores the previous pause');
  const g=await goal();assert.equal(g?.name,'Všehrdova');assert.deepEqual(g.point,hit.point,'the chosen place is the shared Satnav goal');
  const until=Date.now()+60000;let s;
  for(;;){s=await step(10,{throttle:0});if(s.directions.satnav.plans>plans&&!s.directions.satnav.hold)break;assert(Date.now()<until,'Satnav plans to the chosen place');}
  report.named={hit,selected:v.selected,go,satnav:{plans:s.directions.satnav.plans,shown:s.directions.satnav.shown,driving:s.directions.satnav.driving}};
  await openFind();
  assert.equal((await ui()).value,'vsehrd','the last query is kept for the next search');
 }else{
  const u=await ui();assert(u.view.note,'unavailable names are explained, never shown as empty results: '+o.names);
  report.names_note=u.view.note;
 }
 const kept=await goal();
 // Coordinates (Source parseSpot, latitude first) select on the map only.
 let u=await typeQuery('50.0815, 14.4070');
 assert.deepEqual(u.rows.map(r=>r.label),['50.08150, 14.40700'],'one coordinate result');
 o=await owner();assert(o.hits[0].geographic);assert.deepEqual(o.hits[0].point,[14.407,50.0815]);
 await page.keyboard.press('Enter');
 await page.waitForFunction(()=>!__rust.map.search().shown&&__rust.map.view()?.selected?.name==='50.08150, 14.40700',null,{timeout:30000});
 const coord=(await page.evaluate(()=>__rust.map.view())).selected;
 assert(Math.hypot(...coord.point)<2,'the bbox centre is this map’s origin: '+JSON.stringify(coord.point));
 // Back without confirming: the Satnav keeps its place; reopening shows it.
 await page.keyboard.press('Escape');
 await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
 assert(!(await page.evaluate(()=>__rust.map.paused())));
 assert.deepEqual(await goal(),kept,'closing the map without confirming keeps the Satnav place');
 await openFind();
 if(kept)assert.deepEqual((await page.evaluate(()=>__rust.map.view())).selected,{name:kept.name,point:kept.point},'the map reopens on the current place');
 // A Mapy.cz link; then places this map cannot take, said plainly.
 u=await typeQuery('https://mapy.com/zakladni?x=14.4070&y=50.0815&z=19');
 assert.deepEqual(u.rows.map(r=>r.label),['50.08150, 14.40700'],'map link result');
 await typeQuery('50.0755, 14.4378');await page.keyboard.press('Enter');
 await page.waitForFunction(()=>__rust.status().directions.map.search.note==='beyond',null,{timeout:10000});
 assert((await ui()).shown&&(await ui()).view.note,'inside Prague but past this map: explained, search stays open');
 await typeQuery('49.1951, 16.6068');await page.keyboard.press('Enter');
 await page.waitForFunction(()=>__rust.status().directions.map.search.note==='outside',null,{timeout:10000});
 await typeQuery('Všehrdova 12');await page.keyboard.press('Enter');
 await page.waitForFunction(()=>__rust.status().directions.map.search.note==='address_unavailable',null,{timeout:10000});
 report.refusals=(await ui()).view.note;
 assert.deepEqual(await goal(),kept,'refused results never change the Satnav');
 // Escape: back to the map, then the map closes and restores play.
 await page.keyboard.press('Escape');
 await page.waitForFunction(()=>!__rust.map.search().shown&&__rust.map.shown(),null,{timeout:10000});
 await page.keyboard.press('Escape');
 await page.waitForFunction(()=>!__rust.map.shown(),null,{timeout:10000});
 assert(!(await page.evaluate(()=>__rust.map.paused())));
 page.off('request',watch);
 assert.deepEqual(external,[],'no online geocoding request');
 report.cpu=(await status()).directions.map.search.funding;
 return report;
}

export async function observeNavigation(page,out,record){
 const status=()=>page.evaluate(()=>__rust.status());
 const nav=()=>page.evaluate(()=>__rust.navigation());
 const step=(n,input={})=>page.evaluate(([n,input])=>__rust.step(n,input),[n,input]);
 const report={ordinary_controls:['KeyN','pointer click on map','map button','Enter','Escape','KeyK','KeyP','KeyE','throttle+Shift steps','KeyF','typing in the search field','ArrowDown'],picks:[]};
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

 report.search=await observeFind(page,status,step);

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

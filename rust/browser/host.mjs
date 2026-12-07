import {MetroUI} from './metro.mjs';
import {BusUI} from './bus.mjs';
import {keyboardHelp} from './keyboard-help.mjs';
import init, {WebGame} from './pkg/sop_web.js';
import {BrowserAudio} from './audio.mjs';
import {BrowserTouch} from './touch.mjs';
import {BrowserXR} from './xr.mjs';
import {BrowserHaptics} from './haptic-feedback.mjs';
import {RadioSettings} from './radio-settings.mjs';
const canvas=document.querySelector('#game'),message=document.querySelector('#message');
const query=new URLSearchParams(location.search),keys=new Set();
const sourceFormed=['sedan','coupe'].includes(query.get('owned'))?query.get('owned'):null;
const sourceTraffic=query.get('traffic')==='source';
const sourceBus=['bus','minibus'].includes(query.get('owned'))?query.get('owned'):null;
const sourceWorld=query.get('world')==='source',sourceMaterials=sourceWorld&&query.get('materials')==='source',sourceDetailed=sourceMaterials&&query.get('actors')==='detailed',sourceRapier=sourceWorld&&query.get('physics')==='rapier',sourceVan=query.get('owned')==='van',sourceOrdinary=query.get('owned')==='ordinary';let worldBusy=false,sourceDraining=false,sourceRestoring=false,sizing=false,pendingSize=null,sizingSnapshot=null;
let help,game,previous,raf,paused=false,drag=null,views=['third','eye','overhead'],viewIndex=0,stopped=false,recovering=false;
let contextLost=false,contextLosses=0,contextRestores=0,pendingRecovery=false;
let padLabel='';
let xrPreparing=false;
let stepping=false;
const metro=new MetroUI(()=>game,{allowed:()=>!!game&&!paused&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing&&!stopped&&!sourceRestoring&&!help?.shown(),changed:()=>{keys.clear();touch?.clear();previous=undefined;},failure:error=>fail(error)});
const bus=new BusUI(()=>game,{allowed:()=>!!game&&!paused&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing&&!stopped&&!sourceRestoring&&!help?.shown()&&!game.metro_active(),failure:error=>fail(error)});
addEventListener('keydown',e=>{if(e.ctrlKey||e.metaKey||!game)return;if(metro.key(e.code,e.repeat)||bus.key(e.code,e.repeat)){e.preventDefault();e.stopImmediatePropagation();}},true);
const fingers=new Map();let spread=0;
function clearCamera(){drag=null;fingers.clear();spread=0;}
function setView(v){if(xr.active||xr.busy||sizing||recovering||sourceDraining||contextLost||xrPreparing||sourceRestoring)return;clearCamera();game.view(v);}
// The Source world's data (create_source* below) also holds the footfall
// density the city ambience reads; the legacy world has no Source ambience.
const sourceArea=query.get('area')||'ujezd';
if(!['ujezd','praha'].includes(sourceArea))throw Error('This Source area is unavailable.');
if(query.has('start')&&!sourceTraffic)throw Error('A geographic start requires Source traffic.');
const DATA='/data/'+sourceArea+'_now';
// Source #radio: the car radio's station controls, shown only in a car with
// a radio (Rust decides); its media plays through the audio context below.
const radioBox=document.createElement('div');radioBox.id='radio';radioBox.hidden=true;radioBox.setAttribute('role','group');radioBox.setAttribute('aria-label','Car radio');
radioBox.style.cssText='position:fixed;left:50%;bottom:5rem;transform:translateX(-50%);z-index:5';document.body.append(radioBox);
const czech=()=>document.documentElement.lang==='cs';
const audio=new BrowserAudio(document.querySelector('#sound'),{data:sourceWorld?DATA:null,sourceDensity:sourceTraffic,
 radio:{controls:radioBox,command:(kind,value)=>radioCommand(kind,value),onFail:name=>{if(name)notify(czech()?name+' teď nehraje':name+' isn’t playing right now');}}});
// Source Sound.start: any trusted key press, click or tap starts sound, also
// inside Settings or on a toolbar button (gamepad buttons cannot).
for(const type of ['keydown','pointerdown'])addEventListener(type,e=>{if(!e.repeat)void audio.activate(e);},{capture:true});
const haptics=new BrowserHaptics(document.querySelector('#haptics'),{getXRInputSources:()=>xr.session?.inputSources||[]});
document.querySelector('#haptics').addEventListener('click',()=>haptics.setEnabled(!haptics.on));
const touch=new BrowserTouch(document.querySelector('#touch'),{force:query.has('touch'),allowed:()=>!!game&&!paused&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing&&!stopped&&!xr.active,activate:e=>void audio.activate(e),interact:()=>game.interact(),jump:()=>game.jump(),horn:on=>horn(on),beacon:()=>game.beacon(),view:()=>{viewIndex=(viewIndex+1)%views.length;setView(views[viewIndex]);},pause:()=>{if(game&&!mapShown&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing)pause(!paused);}});
const xr=new BrowserXR(document.querySelector('#vr'),{game:()=>game,controls,pollPad,notify,
 hold:()=>{if(settingsShown){game.settings_close();renderSettings(game.settings_state());}xrPreparing=true;cancelAnimationFrame(raf);keys.clear();touch.clear();bus.clear();clearCamera();previous=undefined;audioGate();},
 prepared:()=>{xrPreparing=false;audioGate();},
 visibility:()=>{keys.clear();touch.clear();bus.clear();game.gamepad_suspend();game.pause(paused||xr.session?.visibilityState!=='visible');audioGate();},
 resume:()=>{haptics.stop();xrPreparing=false;keys.clear();touch.clear();bus.clear();previous=undefined;if(!game)return;game.pause(paused);audioGate();if(!stopped&&!contextLost){if(game.graphics_lost())void recover();else raf=requestAnimationFrame(frame);}},advance});
if(sourceMaterials){document.querySelector('#vr').disabled=true;document.querySelector('#vr').title='VR is not available in this material preview.';}
function audioGate(){const visible=xr.active?xr.session?.visibilityState==='visible':!document.hidden;const running=!paused&&!recovering&&!sourceDraining&&!contextLost&&!stopped&&!xrPreparing&&!sourceRestoring&&!sizing&&visible;audio.gate(running);haptics.gate(running);if(game&&!recovering&&!sourceDraining&&!xrPreparing&&!sizing){const s=audio.state();game.audio_state(s.running,s.on,s.door,s.feet,s.output);}}
// Platform readings Rust applies: the minimap's pixel ratio and the live
// reduce-motion request Source's "Use device setting" walking camera follows.
// Sent from the frame path only, never while an async Rust borrow is held.
const reduceMotion=globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');let deviceSent='',deviceRatioSent=null;
function syncDevice(){const r=reduceMotion&&reduceMotion.media!=='not all'?reduceMotion.matches:undefined,d=windowRatio(),key=r+':'+d;if(key===deviceSent)return;
 const changed=deviceRatioSent!==null&&deviceRatioSent!==d;game.set_pixel_ratio(d);game.settings_reduced_motion(r);deviceSent=key;deviceRatioSent=d;
 // A DPR move changes the world policy even when the4096 physical guard kept
 // the same canvas size. Queue after this synchronous Rust frame borrow.
 if(sourceMaterials&&(changed||extent().some((n,i)=>n!==[canvas.width,canvas.height][i]))){pendingSize=extent();queueMicrotask(()=>void resizeMaterials());}
 if(settingsShown)renderSettings(game.settings_state());}
let arrivalShown=false,arrivalPaint=0;
let arrivalCanceled=false;
function showArrival(){
 if(!sourceTraffic||stopped||recovering||contextLost)return;
 if(!game.arriving()){if(arrivalShown){arrivalShown=false;message.hidden=true;}return;}
 const now=performance.now();if(now-arrivalPaint<250)return;arrivalPaint=now;arrivalShown=true;
 const s=JSON.parse(game.arrival_state()),p=s.city?.people;
 message.classList.remove('toast');message.hidden=false;
 message.textContent=s.error?'Arrival could not finish: '+s.error:!s.footfall?'Arriving · Reading the neighbourhood…':p?.constructed<p?.constructor_room*1200?`Arriving · Preparing people ${p.constructed}/${p.constructor_room*1200}…`:p?.scatter_pending?'Arriving · Placing people in the neighbourhood…':'Arriving · Preparing the streets…';
}
function advance(dt,...input){if(contextLost||recovering||sourceDraining||xrPreparing||sizing)throw Error('Graphics are unavailable');audioGate();syncDevice();touch.driving(game.driving());touch.beacon_available(game.beacon_available());game.touch_state(...touch.sample());const busInput=bus.input();input[2]=!!input[2]||busInput[0];input[3]=!!input[3]||busInput[1];game.frame(dt,...input);showArrival();metro.render();bus.render();touch.transit(bus.state.active,bus.state.can_leave);haptics.crash(game.take_haptic_impact());touch.driving(game.driving());touch.beacon_available(game.beacon_available());audio.consume(JSON.parse(game.take_audio()));audio.service(game,dt);serviceNav(false);void serviceWorld();}
// Source map and directions (satnav.ts, startmap.ts). Rust owns the choice,
// the Satnav and every rule; the page draws the street picture in CSS pixels
// (hit testing uses the same CSS pixels, never the world's Sharpness scale)
// and owns the pause the map holds, exactly like Settings.
const mapBox=document.querySelector('#map'),mapCanvas=document.querySelector('#map-canvas'),navBox=document.querySelector('#nav'),mapButton=document.querySelector('#map-button');
let mapShown=false,mapWasPaused=false,mapView=null,mapRevision=null,mapSegments=null,navPaint=0,navNotice='';
const mapKeys={ArrowLeft:'left',ArrowRight:'right',ArrowUp:'up',ArrowDown:'down',Enter:'confirm',KeyE:'confirm',Space:'confirm',KeyK:'stop',Equal:'zoom_in',NumpadAdd:'zoom_in',Minus:'zoom_out',NumpadSubtract:'zoom_out',Escape:'close'};
const mapPadKeys={Escape:'close',Enter:'confirm',KeyE:'confirm',ArrowLeft:'left',ArrowRight:'right',ArrowUp:'up',ArrowDown:'down',KeyF:'zoom_in',ShiftLeft:'zoom_out'};
function mapBusy(){return !game||game.metro_active()||sizing||recovering||sourceDraining||contextLost||xrPreparing||stopped||sourceRestoring||xr.active||xr.busy;}
function openMap(){
 if(help?.shown()||mapShown||settingsShown||mapBusy())return false;
 const nav=JSON.parse(game.navigation_state());
 if(!nav.map.available){if(nav.map.text)notify(nav.map.text);return false;}
 mapWasPaused=paused;pause(true);
 let s;try{s=JSON.parse(game.map_open());}catch{pause(mapWasPaused);notify(czech()?'Mapu teď nejde otevřít. Zkus to za chvíli.':'The map can’t open right now. Try again in a moment.');return false;}
 mapShown=true;mapBox.hidden=false;navBox.hidden=true;renderMap(s);mapCanvas.focus();return true;
}
function closeMapView(){mapShown=false;mapBox.hidden=true;mapView=null;mapRevision=null;mapSegments=null;searchShown=false;searchBox.hidden=true;searchRevision=null;pause(mapWasPaused);canvas.focus?.();serviceNav(true);}
function mapAction(action){
 if(!mapShown||mapBusy())return null;
 let s;try{s=JSON.parse(game.map_action(action));}catch(error){fail(error);return null;}
 if(!s.open){closeMapView();return s;}
 return renderMap(s);
}
function mapPointer(event){
 if(!mapShown||mapBusy())return null;
 const r=mapCanvas.getBoundingClientRect();
 try{return renderMap(JSON.parse(game.map_pointer(event.clientX-r.left,event.clientY-r.top,r.width,r.height)));}catch(error){fail(error);return null;}
}
function renderMap(s){
 mapView=s;
 const set=(id,text)=>{const e=document.querySelector(id);if(e.textContent!==(text||''))e.textContent=text||'';};
 set('#map-title',s.title);set('#map-question',s.question);set('#map-selected',s.selected?s.selected.name:s.hint);set('#map-note',s.note);set('#map-keys',s.search?.keys??s.keys);
 set('#map-go',s.go);set('#map-close',s.close);set('#map-find',s.find);const stop=document.querySelector('#map-stop');stop.hidden=!s.stop;set('#map-stop',s.stop);
 renderSearch(s.search,set);
 mapCanvas.setAttribute('aria-label',s.selected?s.question+' '+s.selected.name:s.question+' '+s.hint);
 const cs=czech(),labels={left:cs?'Posunout mapu na západ':'Move the map west',right:cs?'Posunout mapu na východ':'Move the map east',up:cs?'Posunout mapu na sever':'Move the map north',down:cs?'Posunout mapu na jih':'Move the map south',zoom_in:s.zoom_in,zoom_out:s.zoom_out};
 for(const b of mapBox.querySelectorAll('[data-map]'))b.setAttribute('aria-label',labels[b.dataset.map]);
 const revision=s.picture?.revision??null;
 if(revision!==mapRevision){mapRevision=revision;mapSegments=revision===null?null:game.map_segments();}
 drawMap();return s;
}
function drawMap(){
 const v=mapView;if(!v||!mapShown)return;
 const r=mapCanvas.getBoundingClientRect(),W=Math.max(1,r.width),H=Math.max(1,r.height),d=windowRatio();
 const w=Math.max(1,Math.min(4096,Math.round(W*d))),h=Math.max(1,Math.min(4096,Math.round(H*d)));
 if(mapCanvas.width!==w)mapCanvas.width=w;if(mapCanvas.height!==h)mapCanvas.height=h;
 const x=mapCanvas.getContext('2d');x.setTransform(w/W,0,0,h/H,0,0);
 const k=H/(2*v.half_height),sx=m=>W/2+(m-v.centre[0])*k,sy=m=>H/2-(m-v.centre[1])*k;
 x.fillStyle='#f1ead8';x.fillRect(0,0,W,H);
 if(mapSegments&&v.picture?.ends){const [cx,cy]=v.picture.centre;let start=0;x.lineCap='round';x.strokeStyle='rgba(20,13,12,.65)';
  [1.5,2.4,3.2].forEach((width,g)=>{const end=v.picture.ends[g];x.beginPath();for(let i=start;i<end;i++){const o=4*i;x.moveTo(sx(cx+mapSegments[o]),sy(cy+mapSegments[o+1]));x.lineTo(sx(cx+mapSegments[o+2]),sy(cy+mapSegments[o+3]));}x.lineWidth=width+1;x.stroke();start=end;});}
 x.strokeStyle='rgba(20,13,12,.5)';x.lineWidth=1;x.beginPath();x.moveTo(W/2-6,H/2);x.lineTo(W/2+6,H/2);x.moveTo(W/2,H/2-6);x.lineTo(W/2,H/2+6);x.stroke();
 const mx=sx(v.me[0]),my=sy(v.me[1]),hx=Math.cos(v.heading),hy=-Math.sin(v.heading);
 x.fillStyle='#1d6fd6';x.beginPath();x.moveTo(mx+hx*10,my+hy*10);x.lineTo(mx-hx*6-hy*6,my-hy*6+hx*6);x.lineTo(mx-hx*6+hy*6,my-hy*6-hx*6);x.closePath();x.fill();
 const p=v.selected?.point||v.pending;
 if(p){const px=sx(p[0]),py=sy(p[1]);x.fillStyle='rgb(200,36,29)';x.beginPath();x.arc(px,py-11,6,0,2*Math.PI);x.fill();x.beginPath();x.moveTo(px,py);x.lineTo(px-5,py-9);x.lineTo(px+5,py-9);x.closePath();x.fill();}
}
// The directions card, arrival notice and map availability (at most 4/s).
function serviceNav(force){
 if(!game||!sourceWorld||mapBusy())return;
 const now=performance.now();if(!force&&now-navPaint<250)return;navPaint=now;
 const s=JSON.parse(game.navigation_state());
 mapButton.hidden=false;if(mapButton.textContent!==s.label)mapButton.textContent=s.label;mapButton.setAttribute('aria-disabled',String(!s.map.available));mapButton.title=s.map.available?s.label:(s.map.text||s.label);
 const lines=(s.card||[]).filter(Boolean);if(s.assist)lines.push(s.assist.text);if(s.ribbon_note&&lines.length)lines.push(s.ribbon_note);
 const text=lines.join('\n');if(navBox.textContent!==text)navBox.textContent=text;navBox.hidden=!text||mapShown;
 if(s.notice&&s.notice!==navNotice)notify(s.notice);navNotice=s.notice||'';
 if(mapShown)renderMap(JSON.parse(game.map_state()));
 // A request prepared while graphics were held starts once they return.
 if(searchShown)void serviceAddress();
}
mapCanvas.addEventListener('click',e=>{if(mapShown){e.preventDefault();mapPointer(e);}});
mapCanvas.addEventListener('wheel',e=>{if(!mapShown)return;e.preventDefault();mapAction(e.deltaY<0?'zoom_in':'zoom_out');},{passive:false});
document.querySelector('#map-close').addEventListener('click',()=>mapAction('close'));
document.querySelector('#map-go').addEventListener('click',()=>mapAction('confirm'));
document.querySelector('#map-stop').addEventListener('click',()=>mapAction('stop'));
for(const b of mapBox.querySelectorAll('[data-map]'))b.addEventListener('click',()=>mapAction(b.dataset.map));
mapButton.addEventListener('click',()=>{mapButton.blur();if(mapShown)mapAction('close');else openMap();});
// Find a place (F, or the map's "Find a place" button). Rust owns the query,
// the area's names, the shared parser and the choice; the page forwards the
// field's whole text (typing, IME commits, ordinary paste) and its keys, and
// lists the results. A chosen result is only selected on the map: "Drive
// here"/"Walk here" (or Enter on the map) is what starts the directions.
const searchBox=document.querySelector('#map-search'),searchInput=document.querySelector('#map-search-input'),searchList=document.querySelector('#map-search-results'),mapButtons=document.querySelector('#map-buttons');
let searchShown=false,searchBusy=false,searchRevision=null,searchComposing=false;
const searchPadKeys={Escape:'close',Enter:'submit',KeyE:'submit',ArrowUp:'previous',ArrowDown:'next'};
function renderSearch(q,set){
 const open=!!q?.open,opened=open&&!searchShown;searchShown=open;searchBox.hidden=!open;mapButtons.hidden=open;
 if(!open){searchRevision=null;searchInput.setAttribute('aria-expanded','false');searchInput.removeAttribute('aria-activedescendant');return;}
 set('#map-search-title',q.title);set('#map-search-back',q.back);set('#map-search-note',q.note||(q.query?'':q.hint));set('#map-search-attribution',q.attribution);
 searchList.setAttribute('aria-busy',String(!!q.busy));
 if(searchInput.placeholder!==q.label){searchInput.placeholder=q.label;searchInput.setAttribute('aria-label',q.label);}
 searchList.setAttribute('aria-label',q.results);
 // Rust's query is authoritative (a refused text restores the previous one).
 if(!searchComposing&&searchInput.value!==q.query)searchInput.value=q.query;
 if(q.revision!==searchRevision||opened){searchRevision=q.revision;
  searchList.replaceChildren(...q.hits.map((h,i)=>{const li=document.createElement('li');li.id='map-search-hit-'+i;li.setAttribute('role','option');li.setAttribute('aria-selected',String(h.selected));li.dataset.index=String(i);li.textContent=h.label;return li;}));
  searchInput.setAttribute('aria-expanded',String(q.hits.length>0));
  if(q.selected===null||q.selected===undefined)searchInput.removeAttribute('aria-activedescendant');
  else{searchInput.setAttribute('aria-activedescendant','map-search-hit-'+q.selected);document.querySelector('#map-search-hit-'+q.selected)?.scrollIntoView({block:'nearest'});}}
}
function openSearch(){
 if(!mapShown||searchShown||mapBusy())return null;
 let s;try{s=JSON.parse(game.map_search_open());}catch(error){fail(error);return null;}
 const v=renderMap(s);if(searchShown){searchInput.focus();void serviceSearch();}return v;
}
function searchCall(call){
 if(!mapShown||!searchShown||mapBusy())return null;
 let s;try{s=JSON.parse(call());}catch(error){fail(error);return null;}
 if(!s.open){closeMapView();return s;}
 const v=renderMap(s);if(!searchShown)mapCanvas.focus();return v;
}
// Enter on an address: Rust prepares the funded request; the page starts it.
const searchAction=action=>{const v=searchCall(()=>game.map_search_action(action));if(action==='submit')void serviceAddress();return v;};
const searchChoose=index=>searchCall(()=>game.map_search_choose(index));
// Source dev.ts online address lookup: the owned Rust job (its prepaid loan
// and the page's one request slot ride with it) fetches and decodes; WebGame
// is never borrowed across that await. A cancelled or stale answer is still
// handed back, so Rust discards it and frees its loan and slot.
let addressBusy=false;
async function serviceAddress(){
 if(addressBusy||!searchShown||mapBusy())return;
 let job;try{job=game.map_search_address_job();}catch(e){fail(e);return;}if(!job)return;
 addressBusy=true;
 try{const result=await job.run();while(!stopped&&(recovering||xrPreparing||sizing||sourceDraining))await new Promise(r=>setTimeout(r,16));
  if(stopped){result.free();return;}const s=JSON.parse(game.map_search_address_finish(result));if(mapShown)renderMap(s);}
 catch(e){fail(e);}finally{addressBusy=false;}
}
// The area's names read: an owned Rust job (its prepaid loan rides with it);
// WebGame is never borrowed across the fetch, as serviceWorld.
async function serviceSearch(){
 if(searchBusy||!searchShown||mapBusy())return;
 let job;try{job=game.map_search_job();}catch(e){fail(e);return;}if(!job)return;
 searchBusy=true;
 try{const result=await job.run();while(!stopped&&(recovering||xrPreparing||sizing||sourceDraining))await new Promise(r=>setTimeout(r,16));
  if(stopped){result.free();return;}const s=JSON.parse(game.map_search_finish(result));if(mapShown)renderMap(s);}
 catch(e){fail(e);}finally{searchBusy=false;}
}
searchInput.addEventListener('compositionstart',()=>{searchComposing=true;});
searchInput.addEventListener('compositionend',()=>{searchComposing=false;searchCall(()=>game.map_search_text(searchInput.value));});
searchInput.addEventListener('input',e=>{if(searchComposing||e.isComposing)return;searchCall(()=>game.map_search_text(searchInput.value));});
searchList.addEventListener('click',e=>{const li=e.target.closest('li');if(li&&searchShown)searchChoose(Number(li.dataset.index));});
document.querySelector('#map-search-back').addEventListener('click',()=>searchAction('close'));
document.querySelector('#map-find').addEventListener('click',()=>openSearch());
// The owned Rust job holds its prepaid loan across IO; this host never borrows
// WebGame across that await. Publish only outside existing GPU/XR mutable awaits.
async function serviceWorld(){
 if(!sourceWorld||worldBusy||sourceDraining||!game||recovering||sourceDraining||xrPreparing||contextLost||stopped)return;
 let job;try{job=game.source_job();}catch(e){fail(e);return;}if(!job)return;
 worldBusy=true;
 try{const result=await job.run();while(recovering||xrPreparing||sizing)await new Promise(r=>setTimeout(r,16));game.source_finish(result);}
 catch(e){fail(e);}finally{worldBusy=false;}
}

// Gate new jobs separately from the mutable GPU borrow: the existing owned
// result must be allowed to publish its cancellation acknowledgement first.
async function acknowledgeSourceJob(){
 if(!sourceWorld)return;
 game.source_cancel();const until=performance.now()+30000;
 while(worldBusy){if(performance.now()>until)throw Error('Source graphics drain awaits owned job acknowledgement');await new Promise(r=>setTimeout(r,16));}
}

// Source M / Sound button: the shared preferences toggle and store `sound`.
function toggleSound(e){if(game&&(recovering||sourceDraining||xrPreparing||sizing))return;try{audio.setOn(game?game.audio_toggle():!audio.on);}catch(error){fail(error);return;}audioGate();void audio.activate(e);if(settingsShown)renderSettings(game.settings_state());}
document.querySelector('#sound').addEventListener('click',toggleSound);
async function importSource(raw){if(help?.shown())help.close();
 if(!sourceWorld){game.import_source(raw);return;}
 if(recovering||sourceDraining||xrPreparing||contextLost||sourceRestoring||sizing)throw Error('A browser restore is already active');
 game.source_restore_request(raw);arrivalCanceled=false;
 const wasPaused=game.paused(),pausedIntent=paused;sourceRestoring=true;game.pause(true);keys.clear();touch.clear();bus.clear();haptics.stop();audioGate();
 try{
  const until=performance.now()+90000;
  while(!game.source_restore_ready()){
   if(arrivalCanceled)throw Error('Arrival canceled');
   if(performance.now()>until)throw Error('Source save awaits indexed world support');
   if(recovering||sourceDraining||xrPreparing||contextLost)throw Error('Graphics changed during Source save preparation');
   game.frame(0,0,0,false,false,false);showArrival();void serviceWorld();
   const status=JSON.parse(game.status()).streaming;
   if(status.counts.failed)throw Error('Source save world preparation failed');
   await new Promise(r=>setTimeout(r,16));
  }
  if(arrivalCanceled)throw Error('Arrival canceled');
  sourceDraining=true;try{await acknowledgeSourceJob();game.import_source(raw);}finally{sourceDraining=false;}
 }finally{
  // Existing graphics/XR preparation owns a mutable Rust borrow until it returns.
  while(recovering||xrPreparing||sizing)await new Promise(r=>setTimeout(r,16));
  game.source_restore_cancel();game.pause(contextLost||stopped||((paused!==pausedIntent)?paused:wasPaused));
  sourceRestoring=false;previous=undefined;if(settingsShown)renderSettings(game.settings_state());audioGate();
 }
}

function contextLoss(event){message.classList.remove('toast');event.preventDefault();if(contextLost)return;contextLost=true;contextLosses++;cancelAnimationFrame(raf);keys.clear();touch.clear();bus.clear();clearCamera();previous=undefined;audioGate();if(game&&!recovering&&!sourceDraining&&!xrPreparing&&!sizing)game.pause(true);message.hidden=false;message.textContent='Graphics interrupted. Waiting for the browser to restore them…';document.querySelector('#save').disabled=true;document.querySelector('#load').disabled=true;}
function contextRestore(){if(!contextLost)return;contextLost=false;contextRestores++;if(game){pendingRecovery=true;if(!recovering&&!sourceDraining&&!sizing){pendingRecovery=false;void recover();}}}
canvas.addEventListener('webglcontextlost',contextLoss);
canvas.addEventListener('webglcontextrestored',contextRestore);
addEventListener('pagehide',event=>{help?.close({restore:false});if(xr.session)void xr.session.end();clearCamera();touch.clear();haptics.stop();if(!event.persisted)haptics.dispose();audio.dispose();if(!event.persisted){if(game&&!recovering&&!sourceDraining&&!xrPreparing&&!sizing)game.source_cancel();canvas.removeEventListener('webglcontextlost',contextLoss);canvas.removeEventListener('webglcontextrestored',contextRestore);}});
function windowRatio(){const d=globalThis.devicePixelRatio||1;return Number.isFinite(d)&&d>0?d:1;}
function extent(){const d=sourceMaterials?windowRatio():Math.min(windowRatio(),2);return [Math.max(1,Math.min(4096,Math.round(innerWidth*d))),Math.max(1,Math.min(4096,Math.round(innerHeight*d)))];}
function resize(){const [w,h]=extent();if(sourceMaterials&&game){pendingSize=[w,h];void resizeMaterials();return;}canvas.width=w;canvas.height=h;if(game&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing)game.resize(w,h);}
async function resizeMaterials(){
 if(!pendingSize||sizing||recovering||sourceDraining||xrPreparing||contextLost||stopped)return;
 const [w,h]=pendingSize;pendingSize=null;sizingSnapshot=JSON.parse(game.status());
 cancelAnimationFrame(raf);game.pause(true);sizing=true;keys.clear();touch.clear();bus.clear();clearCamera();audioGate();
 try{await game.resize_materials(w,h);}
 catch(e){notify(czech()?"Velikost obrazu se nepodařilo změnit. Původní obraz zůstal.":"Could not resize the world. Kept the previous picture.");}
 finally{sizing=false;sizingSnapshot=null;previous=undefined;}
 if(contextLost)return;
 if(pendingRecovery){pendingRecovery=false;void recover();return;}
 game.pause(paused);audioGate();
 if(pendingSize){void resizeMaterials();return;}
 if(!stopped&&!xr.active)raf=requestAnimationFrame(frame);
}
// The same graphics hold/drain as recovery: first acknowledge the one owned
// Source job, then take the mutable GPU borrow. No new scheduler or tile owner.
async function prepareGraphics(kind){
 if(!game||sizing||recovering||sourceDraining||contextLost||stopped||sourceRestoring)return;
 sizingSnapshot=JSON.parse(game.status());sizingSnapshot.settings=JSON.parse(game.settings_state());
 const cancel=new AbortController(),abort=e=>{if(e.type==='pagehide'||e.key==='Escape'){if(e.type==='keydown'){e.preventDefault();e.stopImmediatePropagation();}cancel.abort();}};
 addEventListener('keydown',abort,true);addEventListener('pagehide',abort);
 sourceDraining=true;cancelAnimationFrame(raf);keys.clear();touch.clear();bus.clear();clearCamera();previous=undefined;audioGate();
 try{
  await acknowledgeSourceJob();
  if(contextLost||stopped||cancel.signal.aborted)throw Error('Graphics changed before shading preparation');
  sizing=true;sourceDraining=false;
  if(kind==='sharpness')await game.prepare_pending_sharpness(cancel.signal);else if(kind==='shadows')await game.prepare_pending_shadows(cancel.signal);else await game.prepare_pending_ambient(cancel.signal);
 }catch(error){if(kind==='sharpness')game.cancel_pending_sharpness();else if(kind==='shadows')game.cancel_pending_shadows();else game.cancel_pending_ambient();if(!contextLost&&!cancel.signal.aborted)notify(sizingSnapshot?.settings?.lang==='cs'?'Zobrazení se nepodařilo změnit. Původní nastavení zůstalo.':'Could not change display. Kept the previous setting.');}
 finally{removeEventListener('keydown',abort,true);removeEventListener('pagehide',abort);sourceDraining=false;sizing=false;sizingSnapshot=null;previous=undefined;}
 if(contextLost)return;
 if(pendingRecovery){pendingRecovery=false;void recover();return;}
 renderSettings(game.settings_state());game.pause(paused);audioGate();
 if(pendingSize){void resizeMaterials();return;}
 if(!stopped&&!xr.active)raf=requestAnimationFrame(frame);
}
function civil(){const p=Object.fromEntries(new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Prague',weekday:'short',year:'numeric',month:'numeric',day:'numeric',hour:'numeric',minute:'numeric',second:'numeric',hourCycle:'h23'}).formatToParts(new Date()).filter(x=>x.type!=='literal').map(x=>[x.type,x.value]));return [['Mon','Tue','Wed','Thu','Fri','Sat','Sun'].indexOf(p.weekday),Number(p.hour)*3600+Number(p.minute)*60+Number(p.second),[0,31,59,90,120,151,181,212,243,273,304,334][Number(p.month)-1]+Number(p.day)];}
function notify(text){message.classList.add('toast');message.textContent=text;message.hidden=false;setTimeout(()=>{if(!stopped&&!contextLost)message.hidden=true;},3000);}
// Source radio controls: R / left stick click (next, with the station's name
// as a banner) and the #radio box. Rust applies them only in a car with a
// radio while play runs; before sound starts there is no radio (Source).
function radioCommand(kind,value=0){if(!game||paused||recovering||sourceDraining||contextLost||xrPreparing||sizing||stopped)return null;try{return audio.radioCommand(game,kind,value);}catch(error){fail(error);return null;}}
function radioNext(){const r=radioCommand('next');if(r?.applied)notify(r.station??(czech()?'Rádio vypnuto':'Radio off'));return r;}
function save(){if(recovering||sourceDraining||contextLost||xrPreparing||sizing)throw Error('Graphics are restoring');const slot='hand:'+Date.now();game.save_slot(slot,Date.now());try{localStorage.setItem('rust-browser:last-slot',slot);}catch{}notify('Saved');return slot;}
function load(){if(help.shown())help.close();haptics.stop();touch.clear();clearCamera();if(recovering||sourceDraining||contextLost||xrPreparing||sizing)throw Error('Graphics are restoring');if(mapShown)mapAction('close');const slot=localStorage.getItem('rust-browser:last-slot')||'auto';if(sourceWorld)return importSource(game.source_slot_raw(slot)).then(()=>{previous=undefined;notify('Loaded');return slot;});game.load_slot(slot);previous=undefined;notify('Loaded');return slot;}
document.querySelector('#save').addEventListener('click',()=>{try{save();}catch(e){notify(String(e));}});
document.querySelector('#load').addEventListener('click',async()=>{try{await load();}catch(e){notify(String(e));}});
function pause(value){if(xrPreparing||help?.shown()&&!value)return;paused=value;xr.clearInput();touch.paused(value);keys.clear();touch.clear();bus.clear();clearCamera();previous=undefined;audioGate();if(!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing){game.pause(value);if(settingsShown)renderSettings(game.settings_state());}}
// Shared Rust Settings rows: the page only presents them and routes keys.
let settingsShown=false;
// The People/Moving cars Other number field is focused (Rust state).
let settingsEntry=false;
const radioSettings=new RadioSettings(settingsRadio);
const settingsKeys={ArrowUp:'up',ArrowDown:'down',ArrowLeft:'left',ArrowRight:'right',Enter:'activate'};
// The First-person controls page (shared sop_app::first_person rows): Source's
// sliders and select for pointer/touch, the same rows by keys/controller.
const fpNames={FieldOfView:'fov',LookSensitivity:'sensitivity',WalkingCamera:'motion'};
function fpReading(r){const c=r.control;return c.kind==='Range'?c.value+c.unit:c.options.find(o=>o.id===c.value)?.label||'';}
function renderFirstPerson(it,root,fresh){
 if(fresh||root.querySelectorAll('.fp-row').length!==it.rows.length){
  const scope=document.createElement('p');scope.className='fp-note';scope.id='settings-fp-scope';
  root.replaceChildren(scope,...it.rows.map(r=>{
   const name=fpNames[r.row],row=document.createElement('div'),label=document.createElement('label'),out=document.createElement('output');
   row.className='fp-row';row.dataset.row=name;label.htmlFor='settings-fp-'+name;out.htmlFor='settings-fp-'+name;
   let control;
   if(r.control.kind==='Range'){control=document.createElement('input');control.type='range';control.min=r.control.min;control.max=r.control.max;control.step=r.control.step;control.addEventListener('input',()=>settingsFirstPerson(name,control.value));}
   else{control=document.createElement('select');for(const o of r.control.options)control.add(new Option(o.label,o.id));control.addEventListener('change',()=>settingsFirstPerson(name,control.value));}
   control.id='settings-fp-'+name;control.dataset.camera=name;row.append(label,control,out);
   if(name==='motion'){const note=document.createElement('p');note.className='fp-note';note.id='settings-fp-device';row.append(note);}
   return row;}));
 }
 root.querySelector('#settings-fp-scope').textContent=it.scope;
 for(const r of it.rows){
  const name=fpNames[r.row],row=root.querySelector(`[data-row="${name}"]`),control=row.querySelector('input,select'),reading=fpReading(r);
  row.classList.toggle('selected',r.selected);row.querySelector('label').textContent=r.label;
  if(r.control.kind==='Range'){if(control.value!==String(r.control.value))control.value=r.control.value;control.setAttribute('aria-valuetext',reading);row.querySelector('output').textContent=reading;}
  else{[...control.options].forEach((o,n)=>{o.textContent=r.control.options[n].label;});if(control.value!==r.control.value)control.value=r.control.value;}
  if(name==='motion'){const note=row.querySelector('#settings-fp-device');note.textContent=it.device||'';note.hidden=!it.device;}
 }
}
// Settings > Sound (shared sop_app::sound_settings rows): Source onOff chips
// and mixer sliders for pointer/touch, the same rows by keys/controller.
function soundReading(r){const c=r.control;return c.kind==='Range'?c.value+' '+c.unit:(c.value?c.on:c.off);}
function renderSound(it,root,fresh){
 if(fresh||root.querySelectorAll('.snd-row').length!==it.rows.length){
  const status=document.createElement('p'),retry=document.createElement('p'),mixer=document.createElement('h3');
  status.id='settings-sound-status';status.setAttribute('role','status');retry.id='settings-sound-retry';mixer.id='settings-sound-mixer';
  const rows=it.rows.map(r=>{
   const row=document.createElement('div'),label=document.createElement('span'),note=document.createElement('p');
   row.className='snd-row';row.dataset.row=r.id;label.className='snd-label';label.id='settings-snd-label-'+r.id;note.className='snd-note';
   if(r.control.kind==='Range'){
    const input=document.createElement('input'),out=document.createElement('output');
    input.type='range';input.min=r.control.min;input.max=r.control.max;input.step=r.control.step;input.id='settings-snd-'+r.id;input.setAttribute('aria-labelledby',label.id);
    input.addEventListener('input',()=>settingsSound(r.id,input.value));out.htmlFor=input.id;row.append(label,input,out,note);
   }else{
    const chips=document.createElement('div');chips.className='snd-chips';chips.setAttribute('role','group');chips.setAttribute('aria-labelledby',label.id);
    for(const v of ['on','off']){const b=document.createElement('button');b.type='button';b.dataset.value=v;b.addEventListener('click',()=>settingsSound(r.id,v));chips.append(b);}
    row.append(label,chips,note);
   }
   row.addEventListener('pointerdown',e=>{if(settingsShown&&!e.target.closest?.('[data-radio-policy]'))settingsSoundFocus(r.id);});
   return row;});
  root.replaceChildren(status,retry,...rows.slice(0,3),mixer,...rows.slice(3));
 }
 root.querySelector('#settings-sound-status').textContent=it.status;
 const retry=root.querySelector('#settings-sound-retry');retry.textContent=it.retry||'';retry.hidden=!it.retry;
 root.querySelector('#settings-sound-mixer').textContent=it.mixer;
 for(const r of it.rows){
  const row=root.querySelector(`[data-row="${r.id}"]`),note=row.querySelector('.snd-note');
  row.classList.toggle('selected',r.selected);row.classList.toggle('readonly',!r.editable);row.querySelector('.snd-label').textContent=r.label;
  note.textContent=r.note||'';note.hidden=!r.note;
  if(r.control.kind==='Range'){const input=row.querySelector('input');if(input.value!==String(r.control.value))input.value=r.control.value;input.setAttribute('aria-valuetext',soundReading(r));row.querySelector('output').textContent=soundReading(r);}
  else for(const b of row.querySelectorAll('button')){const on=b.dataset.value==='on';b.textContent=on?r.control.on:r.control.off;b.setAttribute('aria-pressed',String(r.control.value===on));b.disabled=!r.editable;}
 }
}
// The Source tab list: the main rows and Settings > Sound.
function renderTabs(s){const bar=document.querySelector('#settings-tabs');
 if(bar.children.length!==s.tabs.length)bar.replaceChildren(...s.tabs.map(t=>{const b=document.createElement('button');b.type='button';b.setAttribute('role','tab');b.dataset.page=t.id;b.id='settings-tab-'+t.id;b.addEventListener('click',()=>settingsPage(t.id));return b;}));
 for(const t of s.tabs){const b=bar.querySelector(`[data-page="${t.id}"]`);b.textContent=t.label;b.setAttribute('aria-selected',String(t.selected));b.tabIndex=t.selected?0:-1;}}
let fpAnnounced='',soundAnnounced='';
function renderSettings(raw){
 const s=typeof raw==='string'?JSON.parse(raw):raw,box=document.querySelector('#settings');
 settingsShown=s.open;settingsEntry=s.open&&!!s.population_entry;box.hidden=!s.open;document.documentElement.lang=s.lang;
 const i=views.indexOf(s.view);if(i>=0)viewIndex=i;
 // Stored Source sound/mix/anc changed here or by M: the output graph follows.
 if(s.audio_prefs){audio.configure(s.audio_prefs);if(game)audioGate();}
 if(!s.open){radioSettings.close();box.dataset.page='';return s;}
 const it=s.items,list=document.querySelector('#settings-rows'),fp=document.querySelector('#settings-fp'),snd=document.querySelector('#settings-sound'),nested=it.page==='FirstPerson',sound=it.page==='Sound',was=box.dataset.page;box.dataset.page=it.page;
 renderTabs(s);
 document.querySelector('#settings-title').textContent=it.title[0];document.querySelector('#settings-sub').textContent=it.title[1];
 document.querySelector('#settings-close').setAttribute('aria-label',it.hints[1]);
 list.hidden=nested||sound;fp.hidden=!nested;snd.hidden=!sound;
 if(sound){
  renderSound(it,snd,was!=='Sound');
  radioSettings.render(snd,s.radio_policy,s.lang);
  const r=it.rows.find(r=>r.selected),say=r?r.label+' '+soundReading(r):'';
  if(was!=='Sound'){soundAnnounced=say;snd.focus();}else if(say!==soundAnnounced){soundAnnounced=say;document.querySelector('#settings-sound-live').textContent=say;}
 }else if(nested){
  radioSettings.close();
  renderFirstPerson(it,fp,was!=='FirstPerson');
  const r=it.rows.find(r=>r.selected),say=r?r.label+' '+fpReading(r):'';
  if(was!=='FirstPerson'){fpAnnounced=say;fp.focus();}else if(say!==fpAnnounced){fpAnnounced=say;document.querySelector('#settings-fp-live').textContent=say;}
 }else{
  radioSettings.close();
  list.replaceChildren(...it.rows.map((r,n)=>{const li=document.createElement('li'),a=document.createElement('span'),b=document.createElement('span');
   li.id='settings-row-'+n;li.dataset.index=n;li.setAttribute('role','option');li.setAttribute('aria-selected',String(r.selected));li.setAttribute('aria-disabled',String(!r.editable));
   if(r.row==='FirstPerson')li.setAttribute('aria-haspopup','true');
   a.textContent=r.label;b.className='value';b.textContent=r.value;li.append(a,b);return li;}));
  list.setAttribute('aria-activedescendant','settings-row-'+it.rows.findIndex(r=>r.selected));
  if(was==='FirstPerson'||was==='Sound')list.focus();
 }
 document.querySelector('#settings-message').textContent=it.message;document.querySelector('#settings-hints').textContent=it.hints.join(' · ');
 if(s.shadow_pending&&!sizing&&!sourceDraining&&!recovering)queueMicrotask(()=>void prepareGraphics('shadows'));
 else if(s.sharpness_pending!=null&&!sizing&&!sourceDraining&&!recovering)queueMicrotask(()=>void prepareGraphics('sharpness'));
 else if(s.ambient_pending!=null&&!sizing&&!sourceDraining&&!recovering)queueMicrotask(()=>void prepareGraphics('ambient'));
 return s;
}
function openSettings(){if(help?.shown()||!game||settingsShown||mapShown||sourceRestoring||sizing||recovering||sourceDraining||contextLost||xrPreparing||stopped||xr.active||xr.busy)return;pause(true);const s=renderSettings(game.settings_open());document.querySelector('#settings-rows').focus();return s;}
function closeSettings(){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;game.settings_close();renderSettings(game.settings_state());pause(false);canvas.focus?.();}
// Escape/B/the dialog's back button: a nested page returns to the main rows;
// the main rows close Settings and resume play (Source main.ts Escape).
function settingsBack(){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;if(radioSettings.open){radioSettings.close();return settingsRead();}const s=renderSettings(game.settings_back());if(!s.open){pause(false);canvas.focus?.();}return s;}
function settingsRead(){if(sizing||recovering||sourceDraining){if(sizingSnapshot?.settings?.items)return sizingSnapshot.settings;throw Error('Graphics are preparing');}return JSON.parse(game.settings_state());}
function settingsKey(name){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(radioSettings.key(name))return settingsRead();return renderSettings(game.settings_input(name));}
function settingsRadio(command,index=0,value=0){if(!settingsShown||sizing||recovering||sourceDraining||contextLost)return null;
 try{const result=JSON.parse(game.settings_radio_policy(command,index,value));audio.radio.apply(result.e);radioSettings.error='';return renderSettings(result.state);}
 catch(error){radioSettings.error=String(error);radioSettings.sync();notify(String(error));return null;}}
function settingsRadioToggle(){if(settingsShown&&settingsRead().items.page==='Sound')radioSettings.toggle();}
function settingsFirstPerson(name,value){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;try{return renderSettings(game.settings_first_person(name,String(value)));}catch(error){fail(error);}}
function settingsSound(name,value){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;try{return renderSettings(game.settings_sound(name,String(value)));}catch(error){fail(error);}}
// A tap on a Sound row selects it (same rows the keys move through).
function settingsSoundFocus(name){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();let s=JSON.parse(game.settings_state());const at=()=>s.items.rows?.find(r=>r.selected)?.id;
 for(let n=0;n<s.items.rows.length&&at()!==name;n++)s=settingsKey('down');return s;}
function settingsPage(page){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;try{radioSettings.close();return renderSettings(game.settings_page(page));}catch(error){fail(error);}}
// Source tab order from Rust (Game, Display and controls, Sound): step or jump, no wrap.
function settingsTab(step,end){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();if(!settingsShown)return;const tabs=JSON.parse(game.settings_state()).tabs,at=tabs.findIndex(t=>t.selected);
 const to=end===undefined?Math.max(0,Math.min(tabs.length-1,at+step)):end<0?0:tabs.length-1;if(to===at)return;settingsPage(tabs[to].id);return tabs[to].id;}
// Pointer/touch: a tap selects a row; a tap on the selected row chooses it.
function settingsPick(index){if(sizing||recovering||sourceDraining||contextLost)return settingsRead();let s=JSON.parse(game.settings_state());const at=()=>s.items.rows.findIndex(r=>r.selected);
 if(at()===index)return settingsKey('activate');
 // An open Other field: select the tapped row directly (cancels it); arrows would step its number.
 if(s.population_entry)return renderSettings(game.settings_pointer(index));
 for(let n=0;n<s.items.rows.length&&at()!==index;n++)s=settingsKey('down');return s;}
// Source main.ts: Escape pauses by opening Settings and closes them again.
function escape(){if(sourceRestoring){arrivalCanceled=true;return;}if(mapShown){mapAction('close');return;}if(settingsShown)settingsBack();else if(paused)pause(false);else openSettings();}

let helpReleasePending=false;
const helpIdle=()=>!!game&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing;
function releaseHelp(){if(helpIdle()){game.controls_help_close();helpReleasePending=false;}else helpReleasePending=true;}
help=keyboardHelp({canOpen:()=>helpIdle()&&!sourceRestoring&&!stopped&&!mapShown&&!xr.active&&!xr.busy,
 card:()=>JSON.parse(game.controls_help_card()),release:releaseHelp,pause,isPaused:()=>paused,canvas,
 save:()=>{try{save();}catch(error){notify(String(error));}},onError:error=>notify(String(error))});
function controls(){return [Number(keys.has('KeyW')||keys.has('ArrowUp'))-Number(keys.has('KeyS')||keys.has('ArrowDown')),Number(keys.has('KeyA')||keys.has('ArrowLeft'))-Number(keys.has('KeyD')||keys.has('ArrowRight')),keys.has('Space'),keys.has('ShiftLeft')||keys.has('ShiftRight'),keys.has('AltLeft')||keys.has('AltRight')];}
function pollPad(dt){
 if(help?.shown()){game.gamepad_suspend();return;}
 let raw=null;
 // One bounded standard device sample. IDs/names never leave this host.
 let pads=[];try{pads=navigator.getGamepads?.()||[];}catch{/* Optional device access may be restricted by embedding policy. */}
 for(let i=0;i<Math.min(pads.length,16);i++){const p=pads[i];if(!p?.connected||p.mapping!=='standard'||p.axes.length<4||p.buttons.length<16)continue;
  const axes=Array.from(p.axes).slice(0,4),triggers=[p.buttons[6].value,p.buttons[7].value];
  if(![...axes,...triggers].every(Number.isFinite)||axes.some(x=>Math.abs(x)>1)||triggers.some(x=>x<0||x>1))continue;
  raw={id:i,axes,triggers,buttons:p.buttons.slice(0,16).reduce((bits,b,j)=>bits|(b.pressed?1<<j:0),0)};break;
 }
 const state=JSON.parse(game.gamepad(JSON.stringify(raw),xr.active?xr.session?.visibilityState==='visible':document.hasFocus()&&!document.hidden,dt));
 if(state.horn_tick)haptics.emit('tick');
 for(const change of state.changes){if(!change.down)continue;
  if(metro.key(change.key,false)||bus.key(change.key,false))continue;
  // The open map takes the controller: B back, A/X choose, D-pad move, LB/RB zoom.
  if(mapShown&&searchShown){const a=searchPadKeys[change.key];if(a)searchAction(a);continue;}
  if(mapShown){const a=mapPadKeys[change.key];if(a)mapAction(a);continue;}
  if(change.key==='KeyE'&&!paused)game.interact();
  if(change.key==='Space'&&!paused)game.jump();
  if(change.key==='KeyR'&&!paused&&!settingsShown)radioNext();
  if(change.key==='KeyR'&&settingsShown)settingsRadioToggle();
  if(change.key==='Escape')escape();
  // LB/RB step through the Settings tabs (Game, main rows, Sound).
  else if(settingsShown&&(change.key==='ShiftLeft'||change.key==='KeyF'))settingsTab(change.key==='KeyF'?1:-1);
  else if(settingsShown&&settingsKeys[change.key])settingsKey(settingsKeys[change.key]);
  else if(change.key==='Enter'&&paused)pause(false);
 }
 const label=state.using?'Controller: left stick move · RT/LT pedals · X enter/exit · A jump/brake · Y horn · Menu settings · D-pad/A choose · LB/RB settings tabs · B back':'';
 if(label!==padLabel){padLabel=label;document.documentElement.classList.toggle('controller-input',!!label);const hint=document.querySelector('#controller');hint.textContent=label;hint.hidden=!label;}
}
function fail(error){message.classList.remove('toast');stopped=true;haptics.gate(false);audio.gate(false);cancelAnimationFrame(raf);keys.clear();touch.clear();bus.clear();clearCamera();if(xr.session)void xr.session.end();if(game&&!xrPreparing){try{game.pause(true);}catch{/* A fatal Wasm trap can retain its borrow; report the original fault. */}document.querySelector('#graphics').hidden=false;}message.hidden=false;message.textContent=String(error);console.error(error);}
async function recover(){
 if(sizing){pendingRecovery=true;return;}
 if(recovering||sourceDraining||contextLost||xrPreparing)return;
 if(xr.active){xr.stop(Error('Graphics restoration requested'));return;}
 cancelAnimationFrame(raf);keys.clear();touch.clear();bus.clear();clearCamera();game.pause(true);sourceDraining=true;audioGate();document.querySelector('#save').disabled=true;document.querySelector('#load').disabled=true;notify('Restoring graphics…');
 // A Source result owns its real cold loan through cancellation acknowledgement.
 // Do not hold a mutable WebGame GPU await while waiting for that publisher.
 try{
  await acknowledgeSourceJob();
  recovering=true;sourceDraining=false;audioGate();
  await game.recover_graphics();if(!contextLost&&!pendingRecovery){game.pause(paused);previous=undefined;stopped=false;document.querySelector('#graphics').hidden=true;notify('Graphics restored');}}
 catch(error){if(!contextLost&&!pendingRecovery)fail(error);}
 finally{recovering=false;sourceDraining=false;audioGate();document.querySelector('#save').disabled=contextLost;document.querySelector('#load').disabled=contextLost;}
 if(contextLost)return;
 if(pendingRecovery){pendingRecovery=false;void recover();return;}
 if(pendingSize&&!stopped){void resizeMaterials();return;}
 if(!stopped)raf=requestAnimationFrame(frame);
}
document.querySelector('#graphics').addEventListener('click',()=>void recover());
function frame(time){if(helpReleasePending&&helpIdle())releaseHelp();if(stepping||stopped||recovering||sourceDraining||contextLost||xrPreparing||sizing||xr.active||xr.busy)return;try{if(game.graphics_lost()){void recover();return;}const dt=previous===undefined?0:Math.min(Math.max(0,(time-previous)/1000),8/60);previous=time;pollPad(dt);advance(dt,...controls());raf=requestAnimationFrame(frame);}catch(error){let lost=false;try{lost=game.graphics_lost();}catch{/* Preserve the original frame fault when Rust cannot be borrowed. */}if(lost)void recover();else fail(error);}}
addEventListener('keydown',e=>{if(!game||recovering||sourceDraining||contextLost||xrPreparing||sizing||e.ctrlKey||e.metaKey)return;if(e.isTrusted)game.keyboard_used();
 if(help.shown())return;
 if(e.code==='F1'){e.preventDefault();if(!e.repeat&&!mapShown){void audio.activate(e);help.toggle();}return;}
 // The open map takes the keys (native map: arrows, +/-, Enter/E, K, F, Esc); F5 still saves.
 if(mapShown){const onButton=e.target instanceof HTMLButtonElement&&mapBox.contains(e.target),a=mapKeys[e.code];
  if(e.code==='F5'){e.preventDefault();if(!e.repeat)try{save();}catch(error){notify(String(error));}return;}
  // Find a place: other keys are the field's own text (never map or game
  // controls); an IME composition keeps its Enter/arrows/Escape.
  if(searchShown){if(e.isComposing||e.keyCode===229)return;const s={Escape:'close',Enter:'submit',NumpadEnter:'submit',ArrowDown:'next',ArrowUp:'previous'}[e.code];
   if(s&&!(onButton&&e.code==='Enter')){e.preventDefault();if(!e.repeat||s==='next'||s==='previous'){void audio.activate(e);searchAction(s);}}
   return;}
  if(e.code==='KeyF'){e.preventDefault();if(!e.repeat){void audio.activate(e);openSearch();}}
  else if(a&&!(onButton&&(e.code==='Enter'||e.code==='Space'))){e.preventDefault();const held=['left','right','up','down','zoom_in','zoom_out'].includes(a);if(!e.repeat||held){void audio.activate(e);mapAction(a);}}
  return;}
 // The focused People/Moving cars Other field owns the keyboard: digits, '.' or Czech ',' and
 // Backspace go to Rust; arrows/Enter/Escape keep their Settings meaning; nothing reaches play.
 if(settingsShown&&settingsEntry&&!e.isComposing&&!(e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement)){
  // A field Rust has already closed only refreshes the panel; the key is still consumed.
  if(e.key==='Backspace'||/^[0-9.,]$/.test(e.key)){e.preventDefault();try{renderSettings(e.key==='Backspace'?game.settings_backspace():game.settings_text(e.key));}catch{renderSettings(game.settings_state());}return;}
  if(e.code!=='Escape'&&!settingsKeys[e.code]){e.preventDefault();return;}}
 // Source N: the map and directions; the page pauses, closing restores its previous pause.
 if(e.code==='KeyN'&&!e.repeat&&!settingsShown&&sourceWorld){e.preventDefault();void audio.activate(e);openMap();return;}if(['KeyW','KeyS','KeyA','KeyD','ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Space','Tab','F5'].includes(e.code)&&!(settingsShown&&(e.code==='Tab'||e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement)))e.preventDefault();if(e.repeat)return;if(e.code==='KeyM'){toggleSound(e);return;}if(e.code==='KeyR'&&settingsShown&&!(e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement)){e.preventDefault();settingsRadioToggle();return;}if(settingsShown&&settingsKeys[e.code]&&!(e.target instanceof HTMLButtonElement||e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement)){e.preventDefault();try{settingsKey(settingsKeys[e.code]);}catch(error){fail(error);}return;}void audio.activate(e);keys.add(e.code);try{if(e.code==='F5'){save();return;}if(e.code==='KeyE'&&!paused)game.interact();if(e.code==='Space'&&!paused)game.jump();if(e.code==='KeyQ')horn(true);if(e.code==='KeyX')game.beacon();if(e.code==='KeyR'&&!paused)radioNext();if(e.code==='KeyP')pause(!paused);if(e.code==='Escape'){e.preventDefault();escape();}if(e.code==='KeyV'&&!settingsShown){viewIndex=(viewIndex+1)%views.length;setView(views[viewIndex]);}}catch(error){if(e.code==='F5')notify(String(error));else fail(error);}});
// Source honk: Q sounds your horn (a bicycle's bell) for as long as it is held.
// A release skipped during a hold is covered by game.pause/gamepad_suspend.
function hornAllowed(){return !!game&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sizing&&!stopped;}
function horn(on){if(hornAllowed()&&game.horn(on))haptics.emit('tick');}
addEventListener('keyup',e=>{keys.delete(e.code);if(e.code==='KeyQ')horn(false);});
addEventListener('blur',()=>{if(game&&!xr.active&&!xr.busy){if(!sizing)game.gamepad_suspend();pause(true);}});
document.addEventListener('visibilitychange',()=>{if(document.hidden&&game&&!xr.active&&!xr.busy){if(!sizing)game.gamepad_suspend();pause(true);}});
addEventListener('resize',()=>{try{resize();if(mapShown)drawMap();}catch(error){fail(error);}});
// Canvas gestures never share pointer ownership with the thumb or buttons.
const cameraAllowed=()=>game&&!paused&&!recovering&&!sourceDraining&&!contextLost&&!xrPreparing&&!sourceRestoring&&!sizing&&!stopped&&!xr.active;
const span=()=>{const[a,b]=fingers.values();return a&&b?Math.hypot(a[0]-b[0],a[1]-b[1]):0;};
canvas.addEventListener('wheel',e=>{if(!cameraAllowed()||!game.overhead())return;e.preventDefault();game.wheel(e.deltaY);},{passive:false});
canvas.addEventListener('pointerdown',e=>{
 if(!cameraAllowed())return;void audio.activate(e);
 if(e.pointerType==='touch'&&game.overhead()){
  if(fingers.size>=2)return;fingers.set(e.pointerId,[e.clientX,e.clientY]);spread=fingers.size===2?span():0;
 }else if(!game.overhead()&&!drag){drag={id:e.pointerId,x:e.clientX,y:e.clientY,touch:e.pointerType==='touch'};}else return;
 canvas.setPointerCapture(e.pointerId);
});
const lift=e=>{if(drag?.id===e.pointerId)drag=null;fingers.delete(e.pointerId);spread=0;};
for(const name of ['pointerup','pointercancel','lostpointercapture'])canvas.addEventListener(name,lift);
canvas.addEventListener('pointermove',e=>{
 if(!cameraAllowed())return;
 if(fingers.has(e.pointerId)){
  if(!game.overhead()){clearCamera();return;}
  fingers.set(e.pointerId,[e.clientX,e.clientY]);const next=span();
  if(fingers.size===2&&spread>0&&next>0)game.zoom_by(spread/next);spread=next;return;
 }
 if(drag?.id!==e.pointerId||game.overhead())return;
 // Rust applies Source's Look sensitivity (on foot in first person).
 const scale=drag.touch?Math.PI/Math.max(240,Math.min(innerWidth,innerHeight)):.005;
 game.look(-(e.clientX-drag.x)*scale,(e.clientY-drag.y)*scale);drag.x=e.clientX;drag.y=e.clientY;
});
try{
 if(sourceTraffic&&(!sourceRapier||!sourceDetailed||query.has('owned')))throw Error('traffic=source requires world=source&materials=source&actors=detailed&physics=rapier');
 if(query.has('owned')&&(!(sourceVan||sourceOrdinary||sourceFormed||sourceBus)||!sourceRapier||!sourceDetailed))throw Error('owned=van/ordinary/sedan/coupe/bus/minibus requires world=source&materials=source&actors=detailed&physics=rapier');
 if(query.has('physics')&&(!sourceWorld||query.get('physics')!=='rapier'))throw Error('physics=rapier requires world=source');
 if(query.get('actors')==='detailed'&&!sourceMaterials)throw Error('Detailed actors require world=source&materials=source');
 if(query.get('mist')==='volume'&&!sourceMaterials)throw Error('Mist volumes are unavailable in this view.');resize();const wasm=await init();if(sourceDetailed){const {prepareMeshopt}=await import('./meshopt.mjs');await prepareMeshopt(WebGame);}game=await (sourceTraffic?((...args)=>WebGame.create_source_traffic(...args,query.get('ao'),query.get('mist'),query.get('start'))):sourceBus?((...args)=>WebGame.create_source_bus(...args,sourceBus,query.get('ao'),query.get('mist'))):sourceFormed?((...args)=>WebGame.create_source_formed(...args,sourceFormed,query.get('ao'),query.get('mist'))):sourceOrdinary?((...args)=>WebGame.create_source_ordinary(...args,query.get('ao'),query.get('mist'))):sourceVan?((...args)=>WebGame.create_source_van(...args,query.get('ao'),query.get('mist'))):sourceRapier?((...args)=>WebGame.create_source_rapier(...args,sourceMaterials,sourceDetailed,query.get('ao'),query.get('mist'))):sourceDetailed?((...args)=>WebGame.create_source_detailed(...args,query.get('ao'),query.get('mist'))):sourceMaterials?((...args)=>WebGame.create_source_materials(...args,query.get('ao'),query.get('mist'))):sourceWorld?WebGame.create_source:WebGame.create)(canvas,DATA,'/',query.get('backend')||'webgpu',...civil());
 // Source preferences (language, stored camera choice) before the first frame.
 renderSettings(game.settings_start(query.get('lang'),navigator.language||'en',query.has('vr'),query.has('tps'),query.has('fps')));
 game.source_post_override(query.get('post'));
 game.source_motion_override(query.get('motionblur')); // Same Source one-visit override; no stored write.
 // Stored Source sound/mix/anc become the output graph's initial values.
 audio.configure(JSON.parse(game.audio_preferences()));
 syncDevice();

 if(document.hidden)pause(true);message.hidden=true;
 document.querySelector('#save').disabled=false;document.querySelector('#load').disabled=false;
 const opener=document.querySelector('#settings-open');opener.disabled=false;
 const guard=f=>(...a)=>{if(sizing||recovering||sourceDraining||contextLost)return;try{return f(...a);}catch(error){fail(error);}};
 opener.addEventListener('click',guard(()=>{opener.blur();openSettings();}));
 document.querySelector('#settings-close').addEventListener('click',guard(settingsBack));
 document.querySelector('#settings-rows').addEventListener('click',guard(e=>{const li=e.target.closest('li');if(li&&settingsShown)settingsPick(Number(li.dataset.index));}));
 // Source tab list keys: Left/Right (and Home/End) move between the tabs.
 document.querySelector('#settings-tabs').addEventListener('keydown',guard(e=>{const move={ArrowRight:[1],End:[0,1],ArrowLeft:[-1],Home:[0,-1]}[e.key];if(!move||!settingsShown)return;e.preventDefault();e.stopPropagation();const to=settingsTab(...move);if(to)document.querySelector('#settings-tab-'+to)?.focus();}));
 // Read-only state and ordinary-input fixed steps; no position/state mutation.
 globalThis.__rust={status:()=>sizing?{...sizingSnapshot,graphics:{...sizingSnapshot.graphics,ready:false,resizing:true}}:JSON.parse(game.status()),arrival:()=>JSON.parse(game.arrival_state()),randomDraws:()=>Number(game.source_random_draws()),contextStatus:()=>({lost:contextLost,losses:contextLosses,restores:contextRestores,recovering,draining:sourceDraining,sourceJobBusy:worldBusy,resizing:sizing}),audioStatus:()=>audio.status(),hapticsStatus:()=>haptics.status(),radio:{status:()=>audio.status().radio,command:(kind,value)=>radioCommand(kind,value),next:radioNext},touchStatus:()=>touch.status(),xrStatus:()=>xr.status(),endXR:()=>xr.session?.end(),memoryBytes:()=>wasm.memory.buffer.byteLength,pause,view:setView,
  settings:{open:openSettings,close:closeSettings,back:settingsBack,key:settingsKey,pick:settingsPick,page:settingsPage,sound:settingsSound,radio:settingsRadio,radioToggle:settingsRadioToggle,escape,state:settingsRead,shown:()=>settingsShown&&!document.querySelector('#settings').hidden},
  // Read-only map/directions views; the observer drives them with ordinary keys/pointer.
  navigation:()=>JSON.parse(game.navigation_state()),help:{open:()=>help.open(),close:()=>help.close(),status:()=>help.status()},map:{shown:()=>mapShown&&!mapBox.hidden,view:()=>mapView,segments:()=>mapSegments,paused:()=>paused,
   search:()=>({shown:searchShown&&!searchBox.hidden,busy:searchBusy,addressBusy,attribution:document.querySelector('#map-search-attribution').textContent,focused:document.activeElement===searchInput,value:searchInput.value,view:mapView?.search??null,rows:[...searchList.children].map(li=>({label:li.textContent,selected:li.getAttribute('aria-selected')==='true'}))}),canvas:()=>{const r=mapCanvas.getBoundingClientRect();return {left:r.left,top:r.top,width:r.width,height:r.height,backing:[mapCanvas.width,mapCanvas.height]};}},orbit:(y,p)=>game.orbit(y,p),look:(y,p)=>game.look(y,p),interact:()=>game.interact(),metro:()=>JSON.parse(game.metro_state()),bus:()=>JSON.parse(game.bus_status()),
  recoverGraphics:recover,destroyDevice:()=>game.destroy_device(),save,load,saveSlot:(slot,at)=>game.save_slot(slot,at),loadSlot:slot=>{haptics.stop();touch.clear();clearCamera();return sourceWorld?importSource(game.source_slot_raw(slot)):game.load_slot(slot);},exportSource:at=>game.export_source(at),importSource:raw=>{haptics.stop();touch.clear();clearCamera();return sourceWorld?importSource(raw):game.import_source(raw);},

  step:async(count,input={})=>{
   if(!Number.isInteger(count)||count<1||count>600)throw Error('bounded fixed-step count');
   if(stepping)throw Error('ordinary fixed-step call already active');
   stepping=true;cancelAnimationFrame(raf);previous=undefined;
   const ready=async()=>{const started=performance.now();for(;;){if(contextLost||recovering||sourceDraining||xrPreparing||sizing)throw Error('Graphics are unavailable');if(game.actor_queue_ready())return;if(performance.now()-started>30000)throw Error('actor Queue acknowledgement deadline');await new Promise(resolve=>setTimeout(resolve,4));}};
   // Match the native fixed-step observer: IO/readiness holds never consume
   // a requested step. Source may have already solved while its retained tail
   // waits, so use the accepted counter, not elapsed time or render frames.
   const deadline=performance.now()+90000;
   try{for(let completed=0;completed<count;){
    const requested=Math.min(8,count-completed);
    await ready();const before=game.completed_steps();pollPad(requested/60);
    // Rust's existing frame allowance runs up to eight identical 1/60s
    // simulation steps and publishes one picture. A loading hold can accept
    // fewer; count only that receipt, then yield for the actual Source job.
    advance(requested/60,input.throttle||0,input.steer||0,!!input.brake,!!input.run,!!input.strafe);
    const accepted=Number(game.completed_steps()-before);
    if(!Number.isInteger(accepted)||accepted<0||accepted>requested)throw Error('invalid accepted fixed-step count');
    completed+=paused?requested:accepted;
    if(!paused&&!accepted){
     if(stopped)throw Error(message.textContent||'Source host stopped');
     if(performance.now()>deadline)throw Error('fixed steps await actual Source readiness');
     await new Promise(resolve=>setTimeout(resolve,2));
    }
   }await ready();return JSON.parse(game.status());}
   finally{stepping=false;cancelAnimationFrame(raf);previous=undefined;}
  },
  resume:()=>{cancelAnimationFrame(raf);previous=undefined;raf=requestAnimationFrame(frame);}};
 raf=requestAnimationFrame(frame);
}catch(error){fail(error);}

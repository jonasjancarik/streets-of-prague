import init, {WebGame} from './pkg/sop_web.js';
import {BrowserAudio} from './audio.mjs';
const canvas=document.querySelector('#game'),message=document.querySelector('#message');
const query=new URLSearchParams(location.search),keys=new Set();
let game,previous,raf,paused=false,drag=null,views=['third','eye','overhead'],viewIndex=0,stopped=false,recovering=false;
let contextLost=false,contextLosses=0,contextRestores=0,pendingRecovery=false;
const audio=new BrowserAudio(document.querySelector('#sound'));
function audioGate(){audio.gate(!paused&&!recovering&&!contextLost&&!stopped&&!document.hidden);if(game&&!recovering){const s=audio.state();game.audio_state(s.running,s.on,s.seconds);}}
function advance(dt,...input){if(contextLost||recovering)throw Error('Graphics are unavailable');audioGate();game.frame(dt,...input);audio.consume(JSON.parse(game.take_audio()));}
document.querySelector('#sound').addEventListener('click',e=>{audio.toggle();audioGate();void audio.activate(e);});
function contextLoss(event){event.preventDefault();if(contextLost)return;contextLost=true;contextLosses++;cancelAnimationFrame(raf);keys.clear();drag=null;previous=undefined;audioGate();if(game&&!recovering)game.pause(true);message.hidden=false;message.textContent='Graphics interrupted. Waiting for the browser to restore them…';document.querySelector('#save').disabled=true;document.querySelector('#load').disabled=true;}
function contextRestore(){if(!contextLost)return;contextLost=false;contextRestores++;if(game){pendingRecovery=true;if(!recovering){pendingRecovery=false;void recover();}}}
canvas.addEventListener('webglcontextlost',contextLoss);
canvas.addEventListener('webglcontextrestored',contextRestore);
addEventListener('pagehide',event=>{audio.dispose();if(!event.persisted){canvas.removeEventListener('webglcontextlost',contextLoss);canvas.removeEventListener('webglcontextrestored',contextRestore);}});
function extent(){const d=Math.min(devicePixelRatio||1,2);return [Math.max(1,Math.min(4096,Math.round(innerWidth*d))),Math.max(1,Math.min(4096,Math.round(innerHeight*d)))];}
function resize(){const [w,h]=extent();canvas.width=w;canvas.height=h;if(game&&!recovering&&!contextLost)game.resize(w,h);}
function civil(){const p=Object.fromEntries(new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Prague',weekday:'short',year:'numeric',month:'numeric',day:'numeric',hour:'numeric',minute:'numeric',second:'numeric',hourCycle:'h23'}).formatToParts(new Date()).filter(x=>x.type!=='literal').map(x=>[x.type,x.value]));return [['Mon','Tue','Wed','Thu','Fri','Sat','Sun'].indexOf(p.weekday),Number(p.hour)*3600+Number(p.minute)*60+Number(p.second),[0,31,59,90,120,151,181,212,243,273,304,334][Number(p.month)-1]+Number(p.day)];}
function notify(text){message.textContent=text;message.hidden=false;setTimeout(()=>{if(!stopped&&!contextLost)message.hidden=true;},3000);}
function save(){if(recovering||contextLost)throw Error('Graphics are restoring');const slot='hand:'+Date.now();game.save_slot(slot,Date.now());try{localStorage.setItem('rust-browser:last-slot',slot);}catch{}notify('Saved');return slot;}
function load(){if(recovering||contextLost)throw Error('Graphics are restoring');const slot=localStorage.getItem('rust-browser:last-slot')||'auto';game.load_slot(slot);previous=undefined;notify('Loaded');return slot;}
document.querySelector('#save').addEventListener('click',()=>{try{save();}catch(e){notify(String(e));}});
document.querySelector('#load').addEventListener('click',()=>{try{load();}catch(e){notify(String(e));}});
function pause(value){paused=value;keys.clear();previous=undefined;audioGate();if(!recovering&&!contextLost)game.pause(value);}
function controls(){return [Number(keys.has('KeyW')||keys.has('ArrowUp'))-Number(keys.has('KeyS')||keys.has('ArrowDown')),Number(keys.has('KeyD')||keys.has('ArrowRight'))-Number(keys.has('KeyA')||keys.has('ArrowLeft')),keys.has('Space'),keys.has('ShiftLeft')||keys.has('ShiftRight'),keys.has('AltLeft')||keys.has('AltRight')];}
function fail(error){stopped=true;audio.gate(false);cancelAnimationFrame(raf);keys.clear();if(game){game.pause(true);document.querySelector('#graphics').hidden=false;}message.hidden=false;message.textContent=String(error);console.error(error);}
async function recover(){
 if(recovering||contextLost)return;
 cancelAnimationFrame(raf);keys.clear();game.pause(true);recovering=true;audioGate();document.querySelector('#save').disabled=true;document.querySelector('#load').disabled=true;notify('Restoring graphics…');
 try{await game.recover_graphics();if(!contextLost&&!pendingRecovery){game.pause(paused);previous=undefined;stopped=false;document.querySelector('#graphics').hidden=true;notify('Graphics restored');}}
 catch(error){if(!contextLost&&!pendingRecovery)fail(error);}
 finally{recovering=false;audioGate();document.querySelector('#save').disabled=contextLost;document.querySelector('#load').disabled=contextLost;}
 if(contextLost)return;
 if(pendingRecovery){pendingRecovery=false;void recover();return;}
 if(!stopped)raf=requestAnimationFrame(frame);
}
document.querySelector('#graphics').addEventListener('click',()=>void recover());
function frame(time){if(stopped||recovering||contextLost)return;try{if(game.graphics_lost()){void recover();return;}const dt=previous===undefined?0:Math.min(Math.max(0,(time-previous)/1000),8/60);previous=time;advance(dt,...controls());raf=requestAnimationFrame(frame);}catch(error){if(game.graphics_lost())void recover();else fail(error);}}
addEventListener('keydown',e=>{if(!game||recovering||contextLost||e.ctrlKey||e.metaKey)return;if(['KeyW','KeyS','KeyA','KeyD','ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Space','Tab','F5'].includes(e.code))e.preventDefault();if(e.repeat)return;if(e.code==='KeyM'){audio.toggle();audioGate();void audio.activate(e);return;}void audio.activate(e);keys.add(e.code);try{if(e.code==='F5'){save();return;}if(e.code==='KeyE'&&!paused)game.interact();if(e.code==='KeyP'||e.code==='Escape')pause(!paused);if(e.code==='KeyV'){viewIndex=(viewIndex+1)%views.length;game.view(views[viewIndex]);}}catch(error){if(e.code==='F5')notify(String(error));else fail(error);}});
addEventListener('keyup',e=>keys.delete(e.code));
addEventListener('blur',()=>{if(game)pause(true);});
document.addEventListener('visibilitychange',()=>{if(document.hidden&&game)pause(true);});
addEventListener('resize',()=>{try{resize();}catch(error){fail(error);}});
canvas.addEventListener('pointerdown',e=>{if(contextLost||recovering)return;void audio.activate(e);drag=[e.clientX,e.clientY];canvas.setPointerCapture(e.pointerId);});
canvas.addEventListener('pointerup',()=>{drag=null;});
canvas.addEventListener('pointercancel',()=>{drag=null;});
canvas.addEventListener('pointermove',e=>{if(!drag||!game||paused||recovering||contextLost)return;const s=JSON.parse(game.status()).game;game.orbit(s.orbit_yaw-(e.clientX-drag[0])*.005,s.orbit_pitch+(e.clientY-drag[1])*.005);drag=[e.clientX,e.clientY];});
try{
 resize();const wasm=await init();game=await WebGame.create(canvas,'/data/ujezd_now','/',query.get('backend')||'webgpu',...civil());
 if(document.hidden)pause(true);message.hidden=true;
 document.querySelector('#save').disabled=false;document.querySelector('#load').disabled=false;
 // Read-only state and ordinary-input fixed steps; no position/state mutation.
 globalThis.__rust={status:()=>JSON.parse(game.status()),contextStatus:()=>({lost:contextLost,losses:contextLosses,restores:contextRestores,recovering}),audioStatus:()=>audio.status(),memoryBytes:()=>wasm.memory.buffer.byteLength,pause,view:v=>game.view(v),orbit:(y,p)=>game.orbit(y,p),interact:()=>game.interact(),
  recoverGraphics:recover,destroyDevice:()=>game.destroy_device(),save,load,saveSlot:(slot,at)=>game.save_slot(slot,at),loadSlot:slot=>game.load_slot(slot),exportSource:at=>game.export_source(at),importSource:raw=>game.import_source(raw),
  step:(count,input={})=>{if(!Number.isInteger(count)||count<1||count>600)throw Error('bounded fixed-step count');cancelAnimationFrame(raf);previous=undefined;for(let i=0;i<count;i++)advance(1/60,input.throttle||0,input.steer||0,!!input.brake,!!input.run,!!input.strafe);return JSON.parse(game.status());},
  resume:()=>{cancelAnimationFrame(raf);previous=undefined;raf=requestAnimationFrame(frame);}};
 raf=requestAnimationFrame(frame);
}catch(error){fail(error);}

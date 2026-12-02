import init, {WebGame} from './pkg/sop_web.js';
const canvas=document.querySelector('#game'),message=document.querySelector('#message');
const query=new URLSearchParams(location.search),keys=new Set();
let game,previous,raf,paused=false,drag=null,views=['third','eye','overhead'],viewIndex=0,stopped=false;
function extent(){const d=Math.min(devicePixelRatio||1,2);return [Math.max(1,Math.min(4096,Math.round(innerWidth*d))),Math.max(1,Math.min(4096,Math.round(innerHeight*d)))];}
function resize(){const [w,h]=extent();canvas.width=w;canvas.height=h;game?.resize(w,h);}
function pause(value){paused=value;keys.clear();previous=undefined;game.pause(value);}
function controls(){return [Number(keys.has('KeyW')||keys.has('ArrowUp'))-Number(keys.has('KeyS')||keys.has('ArrowDown')),Number(keys.has('KeyD')||keys.has('ArrowRight'))-Number(keys.has('KeyA')||keys.has('ArrowLeft')),keys.has('Space'),keys.has('ShiftLeft')||keys.has('ShiftRight'),keys.has('AltLeft')||keys.has('AltRight')];}
function fail(error){stopped=true;cancelAnimationFrame(raf);keys.clear();if(game)game.pause(true);message.hidden=false;message.textContent=String(error);console.error(error);}
function frame(time){if(stopped)return;try{const dt=previous===undefined?0:Math.min(Math.max(0,(time-previous)/1000),8/60);previous=time;game.frame(dt,...controls());raf=requestAnimationFrame(frame);}catch(error){fail(error);}}
addEventListener('keydown',e=>{if(!game||e.ctrlKey||e.metaKey)return;if(['KeyW','KeyS','KeyA','KeyD','ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Space','Tab'].includes(e.code))e.preventDefault();if(e.repeat)return;keys.add(e.code);try{if(e.code==='KeyE'&&!paused)game.interact();if(e.code==='KeyP'||e.code==='Escape')pause(!paused);if(e.code==='KeyV'){viewIndex=(viewIndex+1)%views.length;game.view(views[viewIndex]);}}catch(error){fail(error);}});
addEventListener('keyup',e=>keys.delete(e.code));
addEventListener('blur',()=>{if(game)pause(true);});
document.addEventListener('visibilitychange',()=>{if(document.hidden&&game)pause(true);});
addEventListener('resize',()=>{try{resize();}catch(error){fail(error);}});
canvas.addEventListener('pointerdown',e=>{drag=[e.clientX,e.clientY];canvas.setPointerCapture(e.pointerId);});
canvas.addEventListener('pointerup',()=>{drag=null;});
canvas.addEventListener('pointercancel',()=>{drag=null;});
canvas.addEventListener('pointermove',e=>{if(!drag||!game||paused)return;const s=JSON.parse(game.status()).game;game.orbit(s.orbit_yaw-(e.clientX-drag[0])*.005,s.orbit_pitch+(e.clientY-drag[1])*.005);drag=[e.clientX,e.clientY];});
try{
 resize();const wasm=await init();game=await WebGame.create(canvas,'/data/ujezd_now','/',query.get('backend')||'webgpu');
 if(document.hidden)pause(true);message.hidden=true;
 // Read-only state and ordinary-input fixed steps; no position/state mutation.
 globalThis.__rust={status:()=>JSON.parse(game.status()),memoryBytes:()=>wasm.memory.buffer.byteLength,pause,view:v=>game.view(v),orbit:(y,p)=>game.orbit(y,p),interact:()=>game.interact(),
  step:(count,input={})=>{if(!Number.isInteger(count)||count<1||count>600)throw Error('bounded fixed-step count');cancelAnimationFrame(raf);previous=undefined;for(let i=0;i<count;i++)game.frame(1/60,input.throttle||0,input.steer||0,!!input.brake,!!input.run,!!input.strafe);return JSON.parse(game.status());},
  resume:()=>{cancelAnimationFrame(raf);previous=undefined;raf=requestAnimationFrame(frame);}};
 raf=requestAnimationFrame(frame);
}catch(error){fail(error);}

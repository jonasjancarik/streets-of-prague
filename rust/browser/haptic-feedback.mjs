import {createHaptics} from './haptics.mjs';

// Host devices only. Strength comes from the same real controlled-car step as
// native; sound activation/mute never decides whether an impact happened.
const patterns={tick:12,bump:30,thud:[60,30,40],boom:[140,40,90,40,50]};
export class BrowserHaptics {
 constructor(button,{getGamepads=()=>navigator.getGamepads?.()||[],getXRInputSources=()=>[],clock=()=>performance.now(),vibrate,storage}={}){
  this.button=button;this.clock=clock;this.vibrate=vibrate??(typeof navigator!=='undefined'&&typeof navigator.vibrate==='function'?p=>navigator.vibrate(p):null);this.storage=storage;this.playing=false;this.on=true;this.disposed=false;this.last=-Infinity;this.delivered=0;this.ticks=new Set();this.label=null;
  try{this.storage=storage??globalThis.localStorage;this.on=this.storage?.getItem('haptics')!=='off';}catch{}
  this.devices=createHaptics({getGamepads,getXRInputSources});this.paint();
 }
 paint(){this.button.textContent=this.on?'Vibration on':'Vibration off';this.button.setAttribute('aria-pressed',String(this.on));}
 setEnabled(value){if(this.disposed)return;this.on=!!value;try{this.storage?.setItem('haptics',this.on?'on':'off');}catch{}this.paint();if(this.on)this.emit('tick');else this.stop();}
 gate(playing){if(this.playing&&!playing)this.stop();this.playing=!!playing;}
 stop(){this.devices.stop();for(const timer of this.ticks)clearTimeout(timer);this.ticks.clear();try{this.vibrate?.(0);}catch{}}
 iosTick(){
  // Source fallback: Safari's switch tick works only when the browser permits
  // the user gesture. It is not a promise of autonomous iOS crash vibration.
  if(this.disposed||!this.on||!this.playing||typeof document==='undefined')return;
  if(!this.label){const label=document.createElement('label'),box=document.createElement('input');label.style.cssText='position:fixed;left:-100px;top:-100px;width:1px;height:1px;opacity:0;pointer-events:none';box.type='checkbox';box.setAttribute('switch','');label.append(box);document.body.append(label);this.label=label;}
  this.label.click();
 }
 emit(kind){
  if(this.disposed||!this.on||!this.playing||!Object.hasOwn(patterns,kind))return false;
  const now=this.clock();if(!Number.isFinite(now)||now-this.last<120)return false;this.last=now;
  try{
   if(this.vibrate)this.vibrate(patterns[kind]);
   else{this.iosTick();const extra=kind==='boom'?3:kind==='thud'?1:0;for(let i=1;i<=extra;i++){const timer=setTimeout(()=>{this.ticks.delete(timer);this.iosTick();},i*70);this.ticks.add(timer);}}
  }catch{}
  this.devices.pulse(kind==='tick'?.2:kind==='bump'?.4:.8,kind==='tick'?12:kind==='bump'?30:kind==='thud'?130:200);this.delivered++;return true;
 }
 crash(hit){return Number.isFinite(hit)&&hit>0?this.emit(hit>14?'thud':'bump'):false;}
 status(){return {on:this.on,playing:this.playing,disposed:this.disposed,events:this.delivered,devices:this.devices.status()};}
 dispose(){if(this.disposed)return;this.stop();this.disposed=true;this.playing=false;this.devices.dispose();this.label?.remove();this.label=null;}
}

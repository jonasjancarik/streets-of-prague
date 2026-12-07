// Presentation and ordinary actions only. Shared Rust owns routes, fares and ride.
const codes={KeyF:'takeover',KeyX:'doors',KeyW:'up',ArrowUp:'up',KeyS:'down',ArrowDown:'down',Digit1:'ticket1',Digit2:'ticket2',Digit3:'ticket3',Digit4:'ticket4',KeyB:'ticket2'};
export class BusUI {
 constructor(get,{allowed,failure}) {
  Object.assign(this,{get,allowed,failure});this.state={active:false};this.last='';this.holds=new Map();
  const style=document.createElement('style');style.textContent='#bus-hud[hidden]{display:none}#bus-hud{position:absolute;right:12px;bottom:12px;z-index:2;max-width:min(420px,90vw);padding:10px;background:#17222ee8;border:1px solid #aeb8bf;border-radius:8px}#bus-hud p{margin:2px 0;white-space:pre-wrap}#bus-hud nav{display:flex;flex-wrap:wrap;gap:4px}#bus-hud button{font:inherit;min-width:44px;min-height:44px}';document.head.append(style);
  this.box=document.createElement('aside');this.box.id='bus-hud';this.box.hidden=true;this.box.setAttribute('aria-label','Bus');this.rows=document.createElement('div');const nav=document.createElement('nav');nav.setAttribute('aria-label','Bus controls');
  for(const [key,label]of [['confirm','E · Board / exit'],['takeover','F · Take driver seat'],['doors','X · Passenger doors'],['up','↑'],['down','↓'],['ticket1','1'],['ticket2','2'],['ticket3','3'],['ticket4','4']]){const b=document.createElement('button');b.type='button';b.textContent=label;b.dataset.bus=key;b.addEventListener('click',()=>this.action(key));nav.append(b);}
  for(const [key,label]of [['wait','Hold · Wait'],['fast','Hold · Speed up']]){const b=document.createElement('button');b.type='button';b.textContent=label;nav.append(b);b.addEventListener('pointerdown',e=>{if(!this.allowed())return;e.preventDefault();b.setPointerCapture(e.pointerId);this.holds.set(e.pointerId,key);});for(const name of ['pointerup','pointercancel','lostpointercapture'])b.addEventListener(name,e=>this.holds.delete(e.pointerId));}
  this.box.append(this.rows,nav);document.body.append(this.box);addEventListener('blur',()=>this.clear());
 }
 clear(){this.holds.clear();}
 input(){if(!this.allowed()){this.clear();return [false,false];}const values=[...this.holds.values()];return [values.includes('wait'),values.includes('fast')];}
 render(){const game=this.get();if(!game?.bus_state)return;this.state=JSON.parse(game.bus_state());const shown=this.allowed()&&(this.state.rows?.length>0);this.box.hidden=!shown;if(!shown)this.clear();const text=JSON.stringify(this.state.rows||[]);if(text!==this.last){this.last=text;this.rows.replaceChildren(...(this.state.rows||[]).filter(Boolean).map(text=>{const p=document.createElement('p');p.textContent=text;return p;}));}}
 action(key,repeat=false){if(!this.allowed())return false;try{const consumed=!!this.get()?.bus_input(key,repeat);this.render();return consumed;}catch(error){this.failure(error);return true;}}
 key(code,repeat=false){if(!this.allowed()||!(this.state.active||this.state.driven))return false;const key=codes[code];if(key==='takeover'&&!this.state.active||key==='doors'&&!this.state.driven)return false;return key?this.action(key,repeat):false;}
}

// Pointer adapter only. Source thumb/pedal composition runs in shared Rust.
export class BrowserTouch {
 constructor(root,{force=false,allowed,activate,interact,jump,view,pause,horn=()=>{},beacon=()=>{}}){
  Object.assign(this,{root,allowed,activate,interact,jump,view,pause,beacon});this.hornOut=horn;this.horns=new Set();
  this.x=0;this.y=0;this.pedals=new Map();this.hands=new Set();this.stick=null;this.car=false;
  try{this.stickOnly=localStorage.getItem('touchDrive')==='stick';}catch{this.stickOnly=false;}
  root.innerHTML='<div id="thumb" role="group" aria-label="Movement stick"><div id="thumb-ring"><span id="thumb-knob"></span></div></div><div id="touch-buttons"><button data-tap="interact">Get in</button><button data-tap="jump">Jump</button><button id="touch-hand">Handbrake</button><button id="touch-horn">Horn</button><button data-tap="beacon" hidden>Lights / siren</button><div id="touch-pedals"><button data-pedal="1">Gas</button><button data-pedal="-1">Brake / reverse</button></div><button data-tap="view">Camera</button><button data-tap="pause">Pause</button><button id="touch-mode">Driving: pedals</button></div>';
  this.knob=root.querySelector('#thumb-knob');this.ring=root.querySelector('#thumb-ring');
  this.pad=root.querySelector('#thumb');this.pedalArea=root.querySelector('#touch-pedals');this.hand=root.querySelector('#touch-hand');this.hornButton=root.querySelector('#touch-horn');
  const enable=()=>{root.hidden=false;document.body.classList.add('touch');};
  if(force||matchMedia('(pointer:coarse)').matches)enable();
  addEventListener('pointerdown',e=>{if(e.pointerType==='touch')enable();},{capture:true});
  const capture=(el,e)=>{try{el.setPointerCapture(e.pointerId);}catch{}};
  const endStick=e=>{if(e.pointerId===this.stick)this.releaseStick();};
  this.pad.addEventListener('pointerdown',e=>{
   if(!allowed()||this.stick!==null)return;e.preventDefault();activate(e);this.stick=e.pointerId;
   const r=this.ring.getBoundingClientRect();this.origin=[r.left+r.width/2,r.top+r.height/2];
   if(Math.hypot(e.clientX-this.origin[0],e.clientY-this.origin[1])>r.width/2)this.origin=[e.clientX,e.clientY];
   this.ring.style.transform=`translate(${this.origin[0]-(r.left+r.width/2)}px,${this.origin[1]-(r.top+r.height/2)}px)`;
   capture(this.pad,e);this.moveStick(e);
  });
  this.pad.addEventListener('pointermove',e=>{if(e.pointerId===this.stick)this.moveStick(e);});
  for(const name of ['pointerup','pointercancel','lostpointercapture'])this.pad.addEventListener(name,endStick);
  const pedal=e=>{
   let value=0;for(const b of this.pedalArea.querySelectorAll('[data-pedal]')){const r=b.getBoundingClientRect();if(e.clientX>=r.left&&e.clientX<=r.right&&e.clientY>=r.top&&e.clientY<=r.bottom)value=Number(b.dataset.pedal);}
   this.pedals.set(e.pointerId,value);this.paintHolds();
  };
  this.pedalArea.addEventListener('pointerdown',e=>{if(!allowed()||!this.car||this.stickOnly||this.pedals.size>=8)return;e.preventDefault();activate(e);capture(this.pedalArea,e);pedal(e);});
  this.pedalArea.addEventListener('pointermove',e=>{if(this.pedals.has(e.pointerId))pedal(e);});
  for(const name of ['pointerup','pointercancel','lostpointercapture'])this.pedalArea.addEventListener(name,e=>{this.pedals.delete(e.pointerId);this.paintHolds();});
  this.hand.addEventListener('pointerdown',e=>{if(!allowed()||!this.car||this.hands.size>=8)return;e.preventDefault();activate(e);capture(this.hand,e);this.hands.add(e.pointerId);this.paintHolds();});
  for(const name of ['pointerup','pointercancel','lostpointercapture'])this.hand.addEventListener(name,e=>{this.hands.delete(e.pointerId);this.paintHolds();});
  for(const b of root.querySelectorAll('[data-tap]'))b.addEventListener('click',e=>{if(b.dataset.tap!=='pause'&&!allowed())return;activate(e);this[b.dataset.tap]();});
  for(const b of root.querySelectorAll('button'))b.addEventListener('keydown',e=>{if(['Space','Enter'].includes(e.code))e.stopPropagation();});
  for(const b of this.pedalArea.querySelectorAll('[data-pedal]')){
   const key='key:'+b.dataset.pedal,release=()=>{this.pedals.delete(key);this.paintHolds();};
   b.addEventListener('keydown',e=>{if(['Space','Enter'].includes(e.code)&&allowed()&&this.car&&!this.stickOnly){e.preventDefault();this.pedals.set(key,Number(b.dataset.pedal));this.paintHolds();}});
   b.addEventListener('keyup',e=>{if(['Space','Enter'].includes(e.code))release();});b.addEventListener('blur',release);
  }
  this.hand.addEventListener('keydown',e=>{if(['Space','Enter'].includes(e.code)&&allowed()&&this.car){e.preventDefault();this.hands.add('key');this.paintHolds();}});
  const handKeyUp=()=>{this.hands.delete('key');this.paintHolds();};this.hand.addEventListener('keyup',handKeyUp);this.hand.addEventListener('blur',handKeyUp);
  // Source touch.ts: the horn (a bicycle's bell) sounds for as long as it is held.
  this.hornButton.addEventListener('pointerdown',e=>{if(!allowed()||!this.car||this.horns.size>=8)return;e.preventDefault();activate(e);capture(this.hornButton,e);this.hold(e.pointerId,true);});
  for(const name of ['pointerup','pointercancel','lostpointercapture'])this.hornButton.addEventListener(name,e=>this.hold(e.pointerId,false));
  this.hornButton.addEventListener('keydown',e=>{if(['Space','Enter'].includes(e.code)&&!e.repeat&&allowed()&&this.car){e.preventDefault();this.hold('key',true);}});
  const hornKeyUp=()=>this.hold('key',false);this.hornButton.addEventListener('keyup',hornKeyUp);this.hornButton.addEventListener('blur',hornKeyUp);
  root.querySelector('#touch-mode').addEventListener('click',()=>{this.clear();this.stickOnly=!this.stickOnly;try{localStorage.setItem('touchDrive',this.stickOnly?'stick':'pedals');}catch{}this.paint();});
  this.paint();
 }
 moveStick(e){let x=e.clientX-this.origin[0],y=e.clientY-this.origin[1],length=Math.hypot(x,y);if(length>48){x*=48/length;y*=48/length;}this.x=x/48;this.y=-y/48;this.knob.style.transform=`translate(${x}px,${y}px)`;}
 releaseStick(){this.stick=null;this.x=this.y=0;this.knob.style.transform='';this.ring.style.transform='';}
 clear(){this.releaseStick();this.pedals.clear();this.hands.clear();const blown=this.horns.size>0;this.horns.clear();if(blown)this.hornOut(false);this.paintHolds();}
 // One press per held set: the first finger/key sounds, the last one releases.
 hold(id,on){const was=this.horns.size>0;if(on)this.horns.add(id);else this.horns.delete(id);if(this.horns.size>0!==was)this.hornOut(!was);this.paintHolds();}
 driving(value){if(value===this.car)return;this.clear();this.car=value;this.paint();}
 paused(value){this.root.querySelector('[data-tap="pause"]').textContent=value?'Resume':'Pause';}
 paint(){this.root.dataset.driving=String(this.car);this.root.dataset.drive=this.stickOnly?'stick':'pedals';this.root.querySelector('[data-tap="interact"]').textContent=this.car?'Get out':'Get in';this.root.querySelector('#touch-mode').textContent=this.stickOnly?'Driving: stick':'Driving: pedals';}
 paintHolds(){for(const b of this.pedalArea.querySelectorAll('[data-pedal]'))b.classList.toggle('held',[...this.pedals.values()].includes(Number(b.dataset.pedal)));this.hand.classList.toggle('held',this.hands.size>0);this.hornButton.classList.toggle('held',this.horns.size>0);}
 sample(){if(!this.allowed())return [0,0,0,false,this.stickOnly];const p=[...this.pedals.values()];return [this.x,this.y,Number(p.includes(1))-Number(p.includes(-1)),this.hands.size>0,this.stickOnly];}
 transit(active,canLeave){this.root.querySelector('[data-tap="interact"]').textContent=active?(canLeave?'Get off':'Request stop'):(this.car?'Get out':'Get in');}
 beacon_available(ready){this.root.querySelector('[data-tap="beacon"]').hidden=!ready;}
 status(){return {visible:!this.root.hidden,x:this.x,y:this.y,pedals:this.pedals.size,hand:this.hands.size,stick_only:this.stickOnly,driving:this.car};}
}

// WebXR compositor/input adapter. Rust/wgpu renders both ordinary and XR eyes;
// GPU blits copy each completed GL eye without readback or a second game.
export class BrowserXR {
 constructor(button,{game,hold,prepared,resume,visibility,advance,controls,pollPad,notify}){
  Object.assign(this,{button,game,hold,prepared,resume,visibility,advance,controls,pollPad,notify});
  this.active=false;this.busy=false;this.session=null;this.frames=0;this.eyes=0;this.error=null;
  this.daydream={x:0,y:0,touched:false,click:false,app:false,plus:false,minus:false};
  if(new URLSearchParams(location.search).has('daydream')&&navigator.bluetooth){
   const pair=document.createElement('button');pair.textContent='Pair Daydream (experimental)';button.parentElement.append(pair);pair.addEventListener('click',()=>void this.pairDaydream(pair));
  }
  button.addEventListener('click',()=>void(this.session?this.session.end():this.start()));
  const support=async()=>{try{button.hidden=!navigator.xr||!await navigator.xr.isSessionSupported('immersive-vr');}catch{button.hidden=true;}};
  void support();navigator.xr?.addEventListener('devicechange',support);
 }
 async start(){
  if(this.session||this.busy||!this.game())return;
  this.busy=true;this.hold();this.error=null;
  let session;
  try{
   // The request is issued in the button gesture, before any asynchronous GPU work.
   session=await navigator.xr.requestSession('immersive-vr',{optionalFeatures:['local-floor']});
   this.session=session;this.ended=false;this.ready=false;
   session.addEventListener('end',()=>this.end(),{once:true});
   session.addEventListener('visibilitychange',()=>{this.previous=undefined;this.clearInput();if(this.ready)this.visibility();});
   const canvas=document.createElement('canvas'),gl=canvas.getContext('webgl2',{alpha:false,antialias:false});
   if(!gl)throw Error('VR requires WebGL2');
   await gl.makeXRCompatible();if(this.ended)throw Error('VR session ended during preparation');
   const layer=new XRWebGLLayer(session,gl,{antialias:false,depth:false,stencil:false,ignoreDepthValues:true});
   session.updateRenderState({baseLayer:layer,depthNear:.2,depthFar:4000});
   let reference;try{reference=await session.requestReferenceSpace('local-floor');}catch{reference=await session.requestReferenceSpace('local');}
   reference.addEventListener('reset',()=>{this.recenter=true;this.previous=undefined;});
   const first=await new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(Error('VR tracking is unavailable')),30000);
    session.addEventListener('end',()=>{clearTimeout(timer);reject(Error('VR session ended'));},{once:true});
    const frame=(_time,f)=>{
     if(this.ended){clearTimeout(timer);reject(Error('VR session ended'));return;}
     const pose=f.getViewerPose(reference);
     if(!pose){session.requestAnimationFrame(frame);return;}
     const viewports=pose.views.map(v=>layer.getViewport(v));
     if(!viewports.length||viewports.length>4||viewports.some(v=>!v)){clearTimeout(timer);reject(Error('Unsupported VR view cohort'));return;}
     clearTimeout(timer);resolve({head:pose.transform.matrix,width:Math.max(...viewports.map(v=>v.width)),height:Math.max(...viewports.map(v=>v.height))});
    };session.requestAnimationFrame(frame);
   });
   await this.game().xr_begin(canvas,first.head,first.width,first.height);
   if(this.ended){this.game().xr_end();throw Error('VR session ended during preparation');}
   this.canvas=canvas;this.gl=gl;this.layer=layer;this.reference=reference;
   this.active=true;this.ready=true;this.busy=false;this.previous=undefined;this.lastInput=-Infinity;this.downFor=0;this.walking=false;
   this.prepared();
   this.button.textContent='Exit VR';
   session.addEventListener('selectstart',e=>{if(this.ready&&session.visibilityState==='visible'){if(e.inputSource.handedness==='left')this.game().jump();else this.game().interact();}});
   canvas.addEventListener('webglcontextlost',e=>{e.preventDefault();this.stop(Error('VR graphics interrupted'));});
   this.handle=session.requestAnimationFrame((t,f)=>this.frame(t,f));
  }catch(error){
   this.error=String(error);this.notify(this.error);
   if(session&&!this.ended){try{await session.end();}catch{this.end();}}else this.end();
  }finally{this.busy=false;if(this.ended||!this.active)this.end();}
 }
 input(now,dt,head){
  if(this.game().paused()){this.clearInput();return[0,0,false,false,!this.game().driving()];}
  const keyboard=this.controls();let throttle=0,steer=0,brake=false,turn=0,run=keyboard[3];
  const dead=(v=0)=>Number.isFinite(v)&&Math.abs(v)<=1&&Math.abs(v)>=.2?v:0;
  for(const s of this.session.inputSources){
   const p=s.gamepad;if(!p||p.mapping!=='xr-standard')continue;
   const offset=p.axes.length>=4?2:0;
   const x=p.axes[offset]??0,y=p.axes[offset+1]??0;
   if(s.handedness==='left'){steer=-dead(x);throttle=-dead(y);brake=!!p.buttons[1]?.pressed;}
   else if(s.handedness==='right')turn-=dead(x)*Math.PI/2*dt;
  }
  let pads=[];try{pads=navigator.getGamepads?.()??[];}catch{/* Optional device permission does not disable headset tracking. */}
  for(let i=0;i<Math.min(pads.length,16);i++){const p=pads[i];
   if(!p?.connected||p.mapping!=='standard')continue;
   throttle=throttle||-dead(p.axes[1]);steer=steer||-dead(p.axes[0]);turn-=dead(p.axes[2])*Math.PI/2*dt;
   if(this.game().driving())throttle=throttle||dead(p.buttons[7]?.value)-dead(p.buttons[6]?.value);
   brake=brake||!!p.buttons[0]?.pressed;break;
  }
  const d=this.daydream;
  if(d.touched){let y=Math.max(-1,Math.min(1,(.5-d.y)*2.6)),x=Math.max(-1,Math.min(1,(.5-d.x)*2.6));if(Math.abs(y)<.25)y=0;if(Math.abs(x)<.35)x=0;throttle=throttle||y;steer=steer||x;}
  run=run||d.app;
  if(d.click&&!this.ddClick)this.game().interact();
  if(d.plus&&!this.ddPlus)turn-=Math.PI/6;if(d.minus&&!this.ddMinus)turn+=Math.PI/6;
  this.ddClick=d.click;this.ddPlus=d.plus;this.ddMinus=d.minus;
  if(turn)this.game().xr_turn(turn);
  const touched=throttle||steer||turn||brake||run||d.touched||d.click||keyboard.some(Boolean);
  if(touched){this.lastInput=now;this.walking=false;}
  // Source phone/headset fallback: no controller is required. Looking down
  // for one second toggles walking; looking forward then follows the head.
  if(now-this.lastInput>3000&&!this.game().driving()){
   const pitch=Math.asin(Math.max(-1,Math.min(1,-head[9])));
   this.downFor=pitch<-.9?this.downFor+dt:0;
   if(this.downFor>1){this.walking=!this.walking;this.downFor=-2;}
   if(this.walking&&pitch>-.9)throttle=1;
  }
  return[throttle||keyboard[0],steer||keyboard[1],brake||keyboard[2],run,!this.game().driving()];
 }
 clearInput(){this.walking=false;this.downFor=0;this.lastInput=performance.now();this.ddClick=this.daydream.click;this.ddPlus=this.daydream.plus;this.ddMinus=this.daydream.minus;this.daydream.touched=false;this.daydream.app=false;}
 async pairDaydream(button){
  if(button.disabled)return;button.disabled=true;
  let device;
  try{
   device=await navigator.bluetooth.requestDevice({filters:[{name:'Daydream controller'}],optionalServices:[0xfe55]});
   const server=await device.gatt.connect(),service=await server.getPrimaryService(0xfe55),data=await service.getCharacteristic('00000001-1000-1000-8000-00805f9b34fb');
   data.addEventListener('characteristicvaluechanged',()=>{
    const v=data.value;if(!v||v.byteLength<19)return;const b=v.getUint8(18),x=((v.getUint8(16)&0x1f)<<3|(v.getUint8(17)&0xe0)>>5)/255,y=((v.getUint8(17)&0x1f)<<3|(b&0xe0)>>5)/255;
    Object.assign(this.daydream,{x,y,touched:x>0||y>0,click:!!(b&1),app:!!(b&4),minus:!!(b&8),plus:!!(b&16)});
   });
   await data.startNotifications();button.textContent='Daydream connected';
   device.addEventListener('gattserverdisconnected',()=>{Object.assign(this.daydream,{x:0,y:0,touched:false,click:false,app:false,plus:false,minus:false});this.clearInput();button.textContent='Pair Daydream (experimental)';button.disabled=false;this.notify('Daydream disconnected');},{once:true});
  }catch{try{device?.gatt?.disconnect();}catch{}button.disabled=false;button.textContent='Pair Daydream (experimental)';this.notify('Daydream could not connect. Tap to try again.');}
 }
 frame(time,frame){
  if(!this.active||this.ended)return;
  try{
   if(this.game().xr_lost())throw Error('VR graphics interrupted');
   const pose=frame.getViewerPose(this.reference);
   if(!pose||this.session.visibilityState!=='visible'){this.previous=undefined;this.handle=this.session.requestAnimationFrame((t,f)=>this.frame(t,f));return;}
   if(!pose.views.length||pose.views.length>4)throw Error('Unsupported VR view cohort');
   const dt=this.previous===undefined?0:Math.min(Math.max(0,(time-this.previous)/1000),8/60);this.previous=time;
   this.pollPad(dt);
   const input=this.input(time,dt,pose.transform.matrix);
   if(this.recenter){this.game().xr_recenter(pose.transform.matrix);this.recenter=false;}
   this.game().xr_head(pose.transform.matrix);
   this.advance(dt,...input);
   const gl=this.gl;
    for(const eye of pose.views){
     const v=this.layer.getViewport(eye);if(!v)throw Error('VR viewport unavailable');
     this.game().xr_eye(eye.projectionMatrix,eye.transform.matrix,v.width,v.height);
     const read=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING),draw=gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING),scissor=gl.isEnabled(gl.SCISSOR_TEST);
     try{
     // Keep the entire compositor operation within this XR callback. Never
     // touch opaque framebuffer attachments or retain an XR frame/texture.
     gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,this.layer.framebuffer);gl.disable(gl.SCISSOR_TEST);
     gl.blitFramebuffer(0,this.canvas.height-v.height,v.width,this.canvas.height,v.x,v.y,v.x+v.width,v.y+v.height,gl.COLOR_BUFFER_BIT,gl.NEAREST);
     }finally{gl.bindFramebuffer(gl.READ_FRAMEBUFFER,read);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,draw);if(scissor)gl.enable(gl.SCISSOR_TEST);else gl.disable(gl.SCISSOR_TEST);}
     this.eyes++;
    }
   this.frames++;this.handle=this.session.requestAnimationFrame((t,f)=>this.frame(t,f));
  }catch(error){this.stop(error);}
 }
 stop(error){this.error=String(error);this.notify(this.error);this.active=false;void this.session?.end().catch(()=>this.end());}
 end(){
  this.ended=true;this.active=false;this.previous=undefined;
  if(this.ready)this.game().xr_end();this.ready=false;
  // An outstanding wasm preparation owns its mutable borrow until it returns.
  if(this.busy)return;
  this.session=null;this.canvas=this.gl=this.layer=this.reference=null;
  this.button.textContent='Enter VR';this.resume();
 }
 status(){return{active:this.active,busy:this.busy,frames:this.frames,eyes:this.eyes,gazeWalking:!!this.walking,error:this.error};}
}

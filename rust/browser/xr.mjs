// WebXR compositor/input adapter. Rust/wgpu renders both ordinary and XR eyes;
// GPU blits copy each completed GL eye without readback or a second game.
export class BrowserXR {
 constructor(button,{game,hold,prepared,resume,visibility,advance,controls,notify}){
  Object.assign(this,{button,game,hold,prepared,resume,visibility,advance,controls,notify});
  this.active=false;this.busy=false;this.session=null;this.frames=0;this.eyes=0;this.error=null;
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
   session.addEventListener('visibilitychange',()=>{this.previous=undefined;if(this.ready)this.visibility();});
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
   this.active=true;this.ready=true;this.busy=false;this.previous=undefined;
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
 input(){
  const keyboard=this.controls();let throttle=0,steer=0,brake=false;
  for(const s of this.session.inputSources){
   const p=s.gamepad;if(!p||s.handedness!=='left'||p.mapping!=='xr-standard')continue;
   const offset=p.axes.length>=4?2:0;
   const x=p.axes[offset]??0,y=p.axes[offset+1]??0;
   if(Number.isFinite(x)&&Math.abs(x)<=1)steer=Math.abs(x)>.18?-x:0;
   if(Number.isFinite(y)&&Math.abs(y)<=1)throttle=Math.abs(y)>.18?-y:0;
   brake=!!p.buttons[1]?.pressed;
  }
  return[throttle||keyboard[0],steer||keyboard[1],brake||keyboard[2],keyboard[3],!this.game().driving()];
 }
 frame(time,frame){
  if(!this.active||this.ended)return;
  try{
   if(this.game().xr_lost())throw Error('VR graphics interrupted');
   const pose=frame.getViewerPose(this.reference);
   if(!pose||this.session.visibilityState!=='visible'){this.previous=undefined;this.handle=this.session.requestAnimationFrame((t,f)=>this.frame(t,f));return;}
   if(!pose.views.length||pose.views.length>4)throw Error('Unsupported VR view cohort');
   const dt=this.previous===undefined?0:Math.min(Math.max(0,(time-this.previous)/1000),8/60);this.previous=time;
   if(this.recenter){this.game().xr_recenter(pose.transform.matrix);this.recenter=false;}
   this.game().xr_head(pose.transform.matrix);
   this.advance(dt,...this.input());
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
 status(){return{active:this.active,busy:this.busy,frames:this.frames,eyes:this.eyes,error:this.error};}
}

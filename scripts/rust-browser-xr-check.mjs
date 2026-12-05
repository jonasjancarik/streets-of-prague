// Synthetic tracking/compositor provider, REAL Chrome GL/wgpu drawing and Rust
// Game. This checks adapter integration; it cannot qualify physical WebXR.
import assert from 'node:assert/strict';
import {join} from 'node:path';
export async function installXRProbe(page){
 await page.addInitScript(()=>{
  const identity=()=>{const p=globalThis.__xrProbe?.pitch??0,s=Math.sin(p),c=Math.cos(p);return new Float32Array([1,0,0,0,0,c,s,0,0,-s,c,0,0,1.6,0,1]);};
  const probe=globalThis.__xrProbe={reference:new EventTarget(),axes:[0,0,0,0],callbacks:0,errors:[]};
  const transform=x=>{const matrix=identity();matrix[12]=x;return{matrix};};
  const projection=new Float32Array([1.333333,0,0,0,0,1,0,0,0,0,-1.0001,-1,0,0,-.40002,0]);
  class Session extends EventTarget{
   constructor(){super();this.visibilityState='visible';this.inputSources=[{handedness:'left',gamepad:{mapping:'xr-standard',axes:probe.axes,buttons:[{},{}]}}];this.ended=false;}
   requestReferenceSpace(){return Promise.resolve(probe.reference);}
   updateRenderState(state){this.renderState=state;}
   requestAnimationFrame(fn){return requestAnimationFrame(time=>{if(this.ended)return;probe.callbacks++;if(probe.fastClock){probe.clock=(probe.clock??time+4000)+125;time=probe.clock;}fn(time,{getViewerPose:()=>({transform:transform(0),views:[{eye:'left',projectionMatrix:projection,transform:transform(-.032)},{eye:'right',projectionMatrix:projection,transform:transform(.032)}]})});});}
   async end(){if(!this.ended){this.ended=true;this.dispatchEvent(new Event('end'));}}
  }
  class Layer{
   constructor(session,gl){
    probe.gl=gl;probe.session=session;this.framebuffer=gl.createFramebuffer();probe.framebuffer=this.framebuffer;
    const old=gl.getParameter(gl.FRAMEBUFFER_BINDING),texture=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,texture);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA8,960,640,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
    gl.bindFramebuffer(gl.FRAMEBUFFER,this.framebuffer);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,texture,0);
    if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('real synthetic compositor target incomplete');gl.bindFramebuffer(gl.FRAMEBUFFER,old);
   }
   getViewport(eye){return{x:eye.eye==='left'?0:480,y:0,width:480,height:640};}
  }
  const xr=new EventTarget();xr.isSessionSupported=async()=>true;xr.requestSession=async()=>new Session();
  Object.defineProperty(navigator,'xr',{configurable:true,value:xr});globalThis.XRWebGLLayer=Layer;
  // The provider is synthetic. GL allocation, commands and pixels stay real.
  WebGL2RenderingContext.prototype.makeXRCompatible=async()=>{};
 });
}
export async function observeXR(page,out,record){
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('third');await __rust.step(1);});
 const before=await page.evaluate(()=>__rust.status());await page.locator('#vr').click();
 await page.waitForFunction(()=>__rust.xrStatus().eyes>=8||__rust.xrStatus().error,null,{timeout:30000});
 let xr=await page.evaluate(()=>__rust.xrStatus());assert(xr.active&&!xr.error,JSON.stringify(xr));
 const walked=await page.evaluate(()=>{__xrProbe.axes[3]=-1;return __rust.status().game.distance_walked;});
 await page.waitForFunction(distance=>__rust.status().game.distance_walked>distance+.25,walked,{timeout:10000});
 await page.evaluate(()=>{__xrProbe.axes[3]=0;Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>[globalThis.__xrPad||null]});
  globalThis.__xrPad={connected:true,mapping:'standard',axes:[0,0,.7,0],buttons:Array.from({length:17},()=>({pressed:false,value:0}))};});
 const heading=await page.evaluate(()=>__rust.status().game.walker.h);
 await page.waitForFunction(h=>Math.abs(__rust.status().game.walker.h-h)>.05,heading);await page.evaluate(()=>{__xrPad=null;__xrProbe.pitch=-1.1;__xrProbe.fastClock=true;});
 await page.waitForFunction(()=>__rust.xrStatus().gazeWalking,null,{timeout:5000});
 const gazeDistance=await page.evaluate(()=>{__xrProbe.pitch=0;return __rust.status().game.distance_walked;});
 await page.waitForFunction(d=>__rust.status().game.distance_walked>d+.02,gazeDistance,{timeout:5000});
 await page.evaluate(()=>__rust.pause(true));assert(!(await page.evaluate(()=>__rust.xrStatus())).gazeWalking,'pause kept hands-free walking latched');
 await page.evaluate(()=>{__xrProbe.axes[3]=0;__rust.pause(true);});
 const saved=await page.evaluate(()=>{const slot='hand:1910000000073';__rust.saveSlot(slot,1910000000073);__rust.loadSlot(slot);return __rust.status();});
 assert(saved.xr?.active&&saved.game.paused&&saved.game.view==='eye','Source load replaced the live headset eye owner');
 const held=await page.evaluate(()=>({game:__rust.status().game,progress:__rust.status().progress,frames:__rust.xrStatus().frames}));
 await page.evaluate(()=>__xrProbe.pitch=.2);
 await page.waitForFunction(f=>__rust.xrStatus().frames>=f+4,held.frames);
 let after=await page.evaluate(()=>__rust.status());assert.deepEqual(after.game,held.game);assert.deepEqual(after.progress,held.progress,'stereo eyes advanced paused world');
 await page.evaluate(()=>__xrProbe.pitch=0);
 const pixels=await page.evaluate(()=>{
  const gl=__xrProbe.gl,old=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,__xrProbe.framebuffer);
  const bytes=new Uint8Array(960*640*4);gl.readPixels(0,0,960,640,gl.RGBA,gl.UNSIGNED_BYTE,bytes);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,old);
  const error=gl.getError(),colours=new Set();for(let i=0;i<bytes.length;i+=160)colours.add(`${bytes[i]},${bytes[i+1]},${bytes[i+2]}`);
  const source=document.createElement('canvas');source.width=960;source.height=640;source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(bytes.buffer),960,640),0,0);
  const canvas=document.createElement('canvas');canvas.width=960;canvas.height=640;canvas.id='xr-compositor-probe';canvas.style='position:fixed;inset:0;z-index:10000';const ctx=canvas.getContext('2d');ctx.translate(0,640);ctx.scale(1,-1);ctx.drawImage(source,0,0);document.body.append(canvas);
  return{error,colours:colours.size};
 });assert.equal(pixels.error,0);assert(pixels.colours>8,'actual compositor pixels blank');
 await page.locator('#xr-compositor-probe').screenshot({path:join(out,'xr-synthetic-stereo.png')});await page.evaluate(()=>document.querySelector('#xr-compositor-probe').remove());
 await page.evaluate(()=>{__xrProbe.reference.dispatchEvent(new Event('reset'));__xrProbe.session.visibilityState='hidden';__xrProbe.session.dispatchEvent(new Event('visibilitychange'));});
 const hidden=await page.evaluate(()=>__rust.xrStatus().eyes);await page.waitForTimeout(100);assert.equal((await page.evaluate(()=>__rust.xrStatus())).eyes,hidden);
 await page.evaluate(()=>{__xrProbe.session.visibilityState='visible';__xrProbe.session.dispatchEvent(new Event('visibilitychange'));});
 await page.waitForFunction(f=>__rust.xrStatus().eyes>f,hidden);after=await page.evaluate(()=>__rust.status());assert.deepEqual(after.progress,held.progress,'visibility discarded explicit pause');
 await page.evaluate(async()=>await __rust.endXR());xr=await page.evaluate(()=>__rust.xrStatus());assert(!xr.active&&!xr.busy&&!xr.error);
 after=await page.evaluate(()=>__rust.step(1));assert.deepEqual(after.progress,held.progress);assert.equal(after.game.view,before.game.view);record('synthetic-XR-real-wgpu-compositor',after);
 // A second real GL context is disposable: losing it must return to the
 // retained ordinary renderer without moving the paused shared Game.
 await page.evaluate(()=>__rust.pause(false));await page.locator('#vr').click();
 await page.waitForFunction(()=>__rust.xrStatus().active&&__rust.status().xr?.eye_frames>2);
 const lost=await page.evaluate(()=>{__rust.pause(true);const state=__rust.status();const ext=__xrProbe.gl.getExtension('WEBGL_lose_context');if(!ext)throw Error('real XR context-loss extension unavailable');ext.loseContext();return{game:state.game,progress:state.progress};});
 await page.waitForFunction(()=>!__rust.xrStatus().active&&!__rust.xrStatus().busy);
 after=await page.evaluate(()=>__rust.step(1));assert.deepEqual(after.game,{...lost.game,view:before.game.view});assert.deepEqual(after.progress,lost.progress);assert(after.graphics.ready&&!after.graphics.lost);
 return{passed:true,scope:'Synthetic headset tracking/layer; actual Chrome GL framebuffer, same retained wgpu per-eye rendering, ordinary controller walking, pause/reset/visibility/end and same Source progress. No physical WebXR/session/headset/hand/controller/haptics qualification.',physical_device_qualified:false,pixels};
}

// Installed Source Photo actions, no actor/camera assignment or simulation shortcut.
import assert from 'node:assert/strict';
import {readFileSync,existsSync,statSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {join} from 'node:path';
const close=(a,b)=>assert(Number.isFinite(a)&&Math.abs(a-b)<1e-7,`${a} != ${b}`);
function owned(s){return {car:s.game.car,walker:s.game.walker,driving:s.game.driving,elapsed:s.game.elapsed,
  collisions:s.game.collisions,walked:s.game.distance_walked,driven:s.game.distance_driven,
  money:s.progress.money,health:s.progress.health,mission_sequence:s.taxi_mission?.runtime?.sequence};}
export function photoFrame(s){const p=s.photo;assert(p?.active&&p.profile==='native_source_photo'&&!p.error&&!p.waiting);
  assert.equal(s.game.view,'overhead');assert(s.game.paused);assert(!p.life_size);assert.equal(p.detail,p.picture.tilt>35);assert.equal(p.sky,p.picture.tilt>25);
  close(s.camera.fov,38);close(s.camera.near,1);close(s.camera.eye[1]-s.camera.target[1],p.picture.height);return p;}
export function sameFile(actual,expected){const a=statSync(actual,{bigint:true}),b=statSync(expected,{bigint:true});assert(a.isFile()&&b.isFile(),'Photo export is not an actual regular file');assert.deepEqual([a.dev,a.ino],[b.dev,b.ino],'Photo export receipt points to a different actual file');}
export function pngExtent(bytes){assert(bytes.subarray(0,8).equals(Buffer.from([137,80,78,71,13,10,26,10])));assert.equal(bytes.toString('ascii',12,16),'IHDR');return[bytes.readUInt32BE(16),bytes.readUInt32BE(20)];}
// A view command can precede the window's focus/visibility events. Observe the
// real admission result; never send a Photo retry, focus override or game tick.
export async function waitPhotoEntry(call, initial, wait=ms=>new Promise(resolve=>setTimeout(resolve,ms))){
  const before=owned(initial),clock=initial.progress.clock,epoch=initial.pause_menu?.scene_epoch,generation=initial.graphics?.generation;
  let s=initial;
  for(let polls=0;polls<=160;polls++){
    assert.equal(s.game.view,'overhead');assert.equal(s.game.paused,false,'Photo entry requires the unchanged unpaused game');
    assert(!s.photo.active&&!s.restoring&&!s.exit_pending,'Photo entry owner changed while waiting');
    assert.deepEqual(owned(s),before,'Photo admission wait advanced actual gameplay');
    assert.equal(s.progress.clock,clock,'Photo admission wait advanced Source time');
    assert.equal(s.pause_menu?.scene_epoch,epoch,'Photo admission wait replaced the scene');
    assert.equal(s.graphics?.generation,generation,'Photo admission wait replaced the GPU owner');
    assert(!s.graphics?.last_fault&&!s.graphics?.observed_lost,'Photo admission wait encountered device loss');
    assert(!s.presentation_error,'Photo admission wait encountered a presentation failure');
    if(s.photo.available)return {state:s,polls};
    if(polls===160)break;
    await wait(50);s=await call({op:'status'});
  }
  assert.fail('Photo admission remained unavailable after 160 status polls; preserve the real focus/visibility/modal/readiness guard');
}
export async function observePhoto({call,capture,record,out,ready}){
  let s=await call({op:'view',view:'third'});
  await assert.rejects(call({op:'photo',action:'toggle'}),/Photo requires actual ready overhead view/);
  s=await call({op:'status'});assert(!s.photo.active&&s.game.view==='third','Source Photo refusal changed actual view/owner');
  s=await call({op:'view',view:'overhead'});const entry=await waitPhotoEntry(call,s);s=entry.state;record('source-photo-admission-ready',s);
  const before=owned(s),minute=Math.floor((s.progress.clock%86400)/60)*60,day=Math.floor(s.progress.clock/86400),factor=s.overhead_zoom.factor;
  s=await call({op:'photo',action:'toggle'});photoFrame(s);assert.deepEqual(owned(s),before,'Photo entry changed actual gameplay');
  const clock=s.progress.clock;
  s=await call({op:'step',dt:1/60,input:{throttle:1,steer:1},count:30});
  assert.deepEqual(owned(s),before,'Photo let ordinary gameplay advance');assert.equal(s.progress.clock,clock);
  // Hit the installed 12x20 pixel HUD itself. A click on a range must
  // never turn into a camera drag, even if the pointer leaves the row.
  const mouse=async(kind,at={})=>{const r=await call({op:'pointer',kind,...at});assert.equal(r.pointer_consumed,true);return r;};
  const finger=async(phase,x,y)=>{const r=await call({op:'street_touch',id:71,phase,x,y});assert.equal(r.touch_consumed,true);return r;};
  const target=[s.photo.wanted.x,s.photo.wanted.y];
  await mouse('move',{x:262,y:42});await mouse('press');
  await mouse('move',{x:262+324*171/287,y:75});
  s=await mouse('release');photoFrame(s);close(s.progress.clock,day*86400+855*60);
  await finger('start',226,62);await finger('move',226+360*25/75,62);
  s=await finger('end',226+360*25/75,62);photoFrame(s);close(s.photo.picture.tilt,25);
  await mouse('move',{x:406,y:82});await mouse('press');await mouse('move',{x:431,y:82});
  s=await mouse('release');photoFrame(s);close(s.photo.wanted.heading,25);
  assert.deepEqual([s.photo.wanted.x,s.photo.wanted.y],target);
  await mouse('move',{x:406,y:82});await mouse('press');s=await mouse('release');close(s.photo.wanted.heading,0);
  assert.deepEqual(owned(s),before);record('source-photo-mouse-and-touch-sliders',s);
  s=await call({op:'photo',action:'time',minutes:855});photoFrame(s);close(s.progress.clock,day*86400+855*60);
  s=await call({op:'photo',action:'tilt',degrees:26});photoFrame(s);assert(s.photo.sky&&!s.photo.detail);
  await capture('photo-sky-threshold');
  s=await call({op:'photo',action:'tilt',degrees:60});photoFrame(s);assert(s.photo.detail);
  const h=s.photo.picture.height;
  s=await call({op:'wheel',delta_y:-Math.log(2)/.0012});photoFrame(s);close(s.photo.picture.height,h/2);close(s.overhead_zoom.factor,factor);
  s=await call({op:'photo',action:'rotation',degrees:25});photoFrame(s);
  s=await call({op:'photo',action:'drag',dx:7,dy:-4,turn:false});photoFrame(s);
  const shown=await capture('photo-oblique-bar');assert(shown.capture_draw.hud_draws>0&&shown.capture_draw.minimap_draws===0);
  const path=join(out,'photo-clean-export.png');s=await call({op:'photo',action:'save',path});photoFrame(s);
  const exported=s.photo.last_export;assert(exported?.full_framebuffer&&exported.hud_omitted&&exported.minimap_omitted);
  assert.equal(exported.draw.hud_draws,0);assert.equal(exported.draw.minimap_draws,0);sameFile(exported.path,path);
  assert.deepEqual([exported.width,exported.height],shown.size);assert.deepEqual(pngExtent(readFileSync(path)),[exported.width,exported.height]);assert(!existsSync(path.replace(/\.png$/,'.json')),'production Photo export wrote a diagnostic sidecar');
  const originalPng=readFileSync(path);
  await assert.rejects(call({op:'photo',action:'save',path}),/Photo destination already exists/);
  s=await call({op:'status'});assert(s.photo.active,'refused overwrite lost the active Photo owner');
  assert.deepEqual(s.photo.last_export,exported,'refused overwrite replaced the actual export receipt');
  assert.deepEqual(readFileSync(path),originalPng,'refused overwrite changed the actual PNG');
  s=await call({op:'photo',action:'hide'});const bare=await capture('photo-hidden-bar');assert.equal(bare.capture_draw.hud_draws,0);assert.equal(bare.capture_draw.minimap_draws,0);
  const generation=s.graphics.generation;s=await call({op:'gpu_destroy'});s=await ready('photo-recreated-device');
  assert.equal(s.graphics.generation,generation+1);photoFrame(s);assert.deepEqual(owned(s),before);close(s.progress.clock,day*86400+855*60);
  await capture('photo-recreated-clean');
  s=await call({op:'photo',action:'back'});assert(!s.photo.active&&!s.game.paused);assert.deepEqual(owned(s),before);close(s.progress.clock,day*86400+minute);close(s.overhead_zoom.factor,factor);
  s=await call({op:'pause',value:true});s=await call({op:'photo',action:'toggle'});photoFrame(s);
  await finger('start',62,122);s=await finger('cancel',62,122);photoFrame(s);
  await finger('start',62,122);s=await finger('end',62,122);
  assert(!s.photo.active&&s.game.paused,'Photo Back failed to restore prior pause');
  await call({op:'pause',value:false});await capture('photo-restored-normal-overhead','overhead');await capture('photo-returned-pedestrian-eye','eye');
  s=await call({op:'view',view:'third'});record('source-photo-controls-clean-export-and-restore',s);
  return{profile:'native_source_photo',entry_status_polls:entry.polls,export:exported,source_time_restore:'HH:mm minute precision',
    controls:'installed C/bar/pointer/wheel path via ordinary input adapters',hardware_dialog_qualified:false,
    view_unchanged:true,gameplay_held:true,figures_life_size:false,detail_threshold:35,sky_threshold:25,
    coverage:'eye radius2 and Source target circle, full free-camera coverage unqualified',visual_review_required:true};
}
export function selfTest(){const self=fileURLToPath(import.meta.url);const prefix=String.fromCharCode(92,92,63,92);sameFile(process.platform==='win32'&&!self.startsWith(prefix)?prefix+self:self,self);const bytes=Buffer.alloc(24);Buffer.from([137,80,78,71,13,10,26,10]).copy(bytes);bytes.write('IHDR',12);bytes.writeUInt32BE(960,16);bytes.writeUInt32BE(640,20);assert.deepEqual(pngExtent(bytes),[960,640]);assert.throws(()=>pngExtent(Buffer.alloc(24)));
  const s={game:{view:'overhead',paused:true},camera:{fov:38,near:1,eye:[0,31,0],target:[0,6,0]},photo:{active:true,profile:'native_source_photo',error:null,waiting:false,life_size:false,detail:true,sky:true,picture:{height:25,tilt:60}}};photoFrame(s);s.photo.life_size=true;assert.throws(()=>photoFrame(s));}

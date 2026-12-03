// Actual Home Restaurant A-frame: ordinary movement only; Root owns GPU execution.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export async function boardScenario({call,step,valid,mark,recordWalkRoute,onObstruction,out,pictures,paths,read}){
 const source=s=>s.physics?.boards?.active?.find(b=>b.source.ticket.tile.join('_')==='1_1'&&b.source.wall===1888&&b.source.bay===6);
 const requireSource=s=>{const b=source(s);assert(b,'actual Restaurant board Scene authority disappeared');return b;};
 let s=await call({op:'status'}),board;const deadline=Date.now()+90000;
 await call({op:'view',view:'eye'});
 while(Date.now()<deadline){s=await call({op:'status'});board=source(s);if(board&&s.close_facades?.boards?.some(b=>b.tile.join('_')==='1_1'&&b.wall===1888&&b.bay===6)){valid(s);break;}await new Promise(r=>setTimeout(r,30));}
 assert(board,'actual Restaurant board did not publish');assert(!board.detached,'ordinary unmodified board must start standing');
 const centre=board.centre,normal=s.close_facades.boards.find(b=>b.tile.join('_')==='1_1'&&b.wall===1888&&b.bay===6).outward,goal=[centre[0]+normal[0]*1.2,-centre[2]-normal[2]*1.2],body=board.body_handle;
 paths.push(await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,goalLevel:0,label:'actual-Restaurant-board-approach',endpointGap:.25,onObstruction,arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.2,guard:valid}));
 async function capture(label,target){for(const view of ['third','eye','overhead']){await call({op:'view',view});await step({},6);s=await call({op:'status'});const p=s.game.walker;if(view!=='overhead'){await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({},6);}const file=label+'-'+view,path=join(out,file+'.png');const captured=valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,file+'.json')));assert.deepEqual(raw.game,captured.game,'capture/current game mismatch');assert.deepEqual(source(raw),source(captured),'capture/current board mismatch');assert(captured.audio?.boards,'current typed board audio status absent');assert(source(raw),'actual Scene board missing');if(view!=='overhead'){assert(raw.capture_draw.frontage_board_draws>0,'actual board draw missing');assert.equal(raw.capture_draw.world_paint_fallback_draws,0);assert.equal(raw.capture_draw.world_shop_sign_fallback_draws,0);}assert(read(path).length>1000);pictures.push({label:file,camera:raw.camera,draw:raw.capture_draw,board:source(raw),audio:captured.audio.boards});}}
 await capture('Restaurant-board-standing',centre);
 await call({op:'view',view:'eye'});s=await step({},6);
 // Use the genuine Source wall outward direction to approach from the sidewalk. Run
 // towards its current centre, retaining ordinary terrain/collision controls.
 const before=s.audio.boards.observed;for(let i=0;i<120&&!requireSource(s).detached;i++){const p=s.game.walker,c=requireSource(s).centre;await call({op:'orbit',yaw:wrap(Math.atan2(-c[2]-p.y,c[0]-p.x)-p.h),pitch:0});s=await step({throttle:1,run:true},1);valid(s);assert(Math.hypot(p.x-centre[0],p.y+centre[2])<4,'bounded real foot contact');}
 board=requireSource(s);assert(board.detached,'ordinary run did not knock over actual board');assert.deepEqual(board.body_handle,body,'standing-to-moving must retain one real body');
 await step({},30);s=await call({op:'status'});board=requireSource(s);assert(board.detached);assert(Math.hypot(...board.centre.map((v,i)=>v-centre[i]))>.01||board.rotation.some((v,i)=>Math.abs(v-[0,0,0,1][i])>.01),'actual board pose must move');
 assert(s.audio.boards.observed>before,'typed timber receipt absent');const receipt=s.audio.boards.recent.find(r=>r.source.wall===1888&&r.source.bay===6);assert(receipt&&receipt.mass===12&&receipt.speed>=1.2,'actual Source first-knock timber parameters');
 mark('actual-Restaurant-board-ordinary-foot-knock',s);await capture('Restaurant-board-knocked',board.centre);
 // The fallen board can finish directly under the player's eye. Step back
 // along the genuine sidewalk before checking its visible recovery draw; the
 // ordinary Eye pitch clamp cannot look vertically through our own feet.
 const viewingPoint=[board.centre[0]+normal[0]*2.5,-board.centre[2]-normal[2]*2.5];
 paths.push(await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:viewingPoint,goalLevel:0,label:'actual-Restaurant-board-viewing-distance',endpointGap:.25,onObstruction,arrived:s=>Math.hypot(s.game.walker.x-viewingPoint[0],s.game.walker.y-viewingPoint[1])<.2,guard:valid}));
 // Recreate only GPU resources while the same real body is paused. No birth
 // page residency requirement is imposed on this independently retained actor.
 await call({op:'view',view:'eye'});s=await step({},6);board=source(s);
 const p=s.game.walker,target=board.centre;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});
 s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);
 const held=structuredClone({clock:s.progress.clock,walker:s.game.walker,board:source(s),steps:s.physics.scene.steps}),generation=s.graphics.generation;
 await call({op:'gpu_destroy'});const recoveredUntil=Date.now()+90000;let recovered=false;
 while(Date.now()<recoveredUntil){s=await call({op:'status'});if(s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.close_facades.authoritative_boards>0&&s.close_facades.board_gpu_bytes>0&&s.close_facades.board_materials_ready&&s.window_material?.ready){assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,walker:s.game.walker,board:source(s),steps:s.physics.scene.steps},held,'GPU recreation changed the paused real board authority/pose');recovered=true;break;}await new Promise(r=>setTimeout(r,30));}
 assert(recovered,'bounded actual board GPU recovery');assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');
 const path=join(out,'Restaurant-board-paused-recovered-eye.png');await call({op:'capture',path});const raw=JSON.parse(read(join(out,'Restaurant-board-paused-recovered-eye.json')));assert(raw.game.paused);assert(raw.capture_draw.frontage_board_draws>0,'current-pose independent board draw missing after recovery');assert.deepEqual(source(raw),held.board);pictures.push({label:'Restaurant-board-paused-recovered-eye',camera:raw.camera,draw:raw.capture_draw,board:source(raw),graphics:raw.graphics});mark('actual-Restaurant-board-paused-current-pose-recovery',raw);
 s=await call({op:'pause_menu',action:'close'});valid(s);
}

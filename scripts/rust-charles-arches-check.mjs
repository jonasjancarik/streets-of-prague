// Reuses the existing ordinary Na Kampe walk/capture/save runner.
import assert from'node:assert/strict';
import{readFileSync}from'node:fs';import{join}from'node:path';import{createHash}from'node:crypto';
const SHA='31deaa1dc0d36180d46ea2d631e175960f3e774c555878794483726baf75f50a';
export function auditCharlesArches(root){const paths=['public/charles-arches.glb','src/bridgeArches.ts','src/charlesBridge.json','rust/crates/sop-world/src/models/charles_arches.rs','rust/crates/sop-render/src/charles_arches.rs','rust/shaders/charles_arches.wgsl','rust/crates/sop-native/src/native_charles_arches.rs'];const files=Object.fromEntries(paths.map(path=>{const bytes=readFileSync(join(root,path));return[path,{bytes:bytes.length,sha256:createHash('sha256').update(bytes).digest('hex')}];}));assert.equal(files[paths[0]].sha256,SHA);return{files,source_sha256:SHA};}
export async function archesReady({call,step}){
 const until=Date.now()+30000;let s;
 do{s=await call({op:'status'});const a=s.charles_arches;assert(a&&!a.error,'actual Charles arches fault: '+a?.error);
  if(a.source_ready&&a.render?.ready){assert(a.current_owner);assert.equal(Buffer.from(a.source_sha256).toString('hex'),SHA);assert.equal(a.render.groups,4);assert.equal(a.render.vertices,20079);assert.equal(a.render.triangles,11081);assert.equal(a.render.gpu_bytes,12281592);assert(a.cpu_bytes>0&&a.render.cpu_bytes<=16384);return s;}
  await step({},1);await new Promise(r=>setTimeout(r,30));
 }while(Date.now()<until);throw Error('actual Charles arches preparation did not complete');
}
export async function archesPicture(c,label,view,night=true){
 const s=await archesReady(c),f=s.charles_arches.frame;await c.aim(view,[f.root[0],-f.root[2]],f.root[1]+6);
 const pic=await c.shot(label,view,night),d=pic.capture_draw;assert(d.charles_arch_draws>0&&d.charles_arch_draws<=4&&d.charles_arch_triangles>0&&d.charles_arch_triangles<=11081,'actual arch groups were not drawn from this camera');
 return{frame:f,draw:d,charles_arches:pic.charles_arches};
}
export async function observeCharlesArches(c){
 const third=await archesPicture(c,'charles-arches-night-third','third');const eye=await archesPicture(c,'charles-arches-night-eye','eye');
 await c.call({op:'pause',value:true});const paused=await c.call({op:'status'});await c.call({op:'gpu_destroy'});await c.ready('Charles actual GPU recovery');assert.deepEqual((await archesReady(c)).game,paused.game);
 const restored=await archesPicture(c,'charles-arches-recovered-eye','eye');assert.deepEqual(restored.frame,eye.frame);await c.call({op:'pause',value:false});
 const saved=await c.save('hand:2');await c.stop();const fresh=await c.launch('hand:2');assert(Math.hypot(fresh.game.walker.x-saved.game.walker.x,fresh.game.walker.y-saved.game.walker.y)<.001);
 const after=await archesPicture(c,'charles-arches-fresh-eye','eye');assert.deepEqual(after.frame,eye.frame);await c.stop();
 return{third,eye,restored,after,scope:'Authentic Charles vaults4groups/atlas/colors/Source street visibility, ordinary bank-side view, GPU recovery and Source foot restore; reflected draw seam only, river mirror and other bridge models remain separate'};
}

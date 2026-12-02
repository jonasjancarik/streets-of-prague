// Short ordinary night-view extension. No new save/recovery/performance cycle.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
const root=resolve(import.meta.dirname,'..');
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function auditGenerated(){
 const paths=['src/lamps.ts','public/data/ujezd_now/index.json','public/data/ujezd_now/tiles/2_1.json','public/data/ujezd_now/lit.bin.gz'];
 const files=paths.map(p=>{const f=join(root,p);assert(statSync(f).size<2*1024*1024);return readFileSync(f);});
 const raw=gunzipSync(files[3],{maxOutputLength:2*1024*1024}),tile=JSON.parse(files[2]);let at=4,segments=0;
 for(let w=raw.readUInt32LE(0);w>0;w--){assert(at+11<=raw.length);const n=raw.readUInt16LE(at+1);assert(n>=2);segments+=n-1;at+=11+(n-1)*4;}
 assert.equal(at,raw.length);assert.equal(segments,4003);assert.equal(JSON.parse(files[1]).area,'ujezd');
 assert(tile.drive.length&&tile.walk.length&&tile.buildings.length);
 return{scope:'Source generated street/path fill in existing native shared maps and canonical models, ordinary Foot approach plus Eye/TPV/top pictures. Existing save/GPU lifecycle evidence reused; cables use a separate short framing extension; banners, close shadows and post physics remain separate work',tile,segments,files:Object.fromEntries(paths.map((p,i)=>[p,{bytes:files[i].length,sha256:createHash('sha256').update(files[i]).digest('hex')}]))};
}
export function generatedPicture(s,id,view){
 const l=s.street_lamps,g=l?.generated,r=l?.render,p=l?.generated_samples?.find(p=>p.id===id);
 assert(l?.generated_fill===true&&!l.generated_error&&l.source_ready&&l.gpu_ready&&!l.source_error&&!l.view_error);
 assert.equal(l.lit_source.segments,4003);assert.equal(l.lit_source.references,9283);
 assert(g?.lamps>0&&g.owners>0&&g.owners<=64&&g.bytes>0&&g.bytes<2*1024*1024&&g.work<=20000000);
 assert(l.placement.generated_ready>0&&l.placement.cpu_bytes<=8*1024*1024);
 assert(p?.pictured&&p.owner_count>0&&Number.isFinite(p.z)&&p.point.every(Number.isFinite)&&[0,3,7].includes(p.kind));
 assert(r?.on>.5&&r.models>0&&r.pools>0&&r.pools<=6000&&r.glows>0&&r.glows<=8000);
 assert.equal(l.shared_map_bytes,16777216);assert.equal(l.shadow_level,0);
 if(s.capture_draw){assert(s.capture_draw.street_lamp_models>0&&s.capture_draw.street_lamp_glows>0);assert.equal(s.capture_draw.street_lamp_map_passes,2);}
 if(view==='eye'){const feet=s.game.walker_support.gz+s.game.walker.z;assert(!s.game.driving&&s.camera.eye[1]-feet>.8&&s.camera.eye[1]-feet<2.4);}
 if(view==='overhead')assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 return{sample:p,generated:g,placement:l.placement,render:r,camera:s.camera,draw:s.capture_draw??null};
}
function approach(tile,p){
 let best=null;
 for(const e of tile.walk){if(e.tunnel||e.bridge||(e.level??0)!==0)continue;for(let i=1;i<e.pts.length;i++){
  const a=e.pts[i-1],b=e.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy,t=Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/(den||1))),goal=[a[0]+t*dx,a[1]+t*dy],distance=Math.hypot(goal[0]-p[0],goal[1]-p[1]);
  if(!best||distance<best.distance)best={goal,distance,edge:e.id};
 }}assert(best&&best.distance<18,'actual generated lamp must have a genuine nearby walking edge');return best;
}
export async function observeGenerated({call,step,shot,mark,walk}){
 const source=auditGenerated();let s=await call({op:'status'});assert(!s.game.driving&&s.progress.clock>=79200&&s.progress.clock<79320);
 assert.equal(Buffer.from(s.street_lamps?.lit_source?.sha256??[]).toString('hex'),source.files['public/data/ujezd_now/lit.bin.gz'].sha256,'actual prepared lit file identity');
 const sample=s.street_lamps?.generated_samples?.find(p=>p.pictured&&p.distance<150&&p.deck===null);assert(sample,'nearby actual generated lamp absent');
 const route=approach(source.tile,sample.point);await walk(route.goal,'generated-night-real-foot-approach');
 const receipts=[];
 for(const [label,view]of [['generated-night-third','third'],['generated-night-eye','eye'],['generated-night-top','overhead']]){
  await call({op:'view',view});await step({},24);s=await call({op:'status'});
  const p=s.street_lamps.generated_samples.find(p=>p.id===sample.id);assert(p?.pictured,'same owned generated lamp disappeared');
  if(view!=='overhead'){const w=s.game.walker,target=p.z+({0:7.62,3:5.5,7:6.3}[p.kind]);await call({op:'orbit',yaw:wrap(Math.atan2(p.point[1]-w.y,p.point[0]-w.x)-w.h),pitch:Math.atan2(target-s.camera.eye[1],Math.hypot(p.point[0]-s.camera.eye[0],-p.point[1]-s.camera.eye[2]))});await step({},24);}
  s=await shot(label,view);receipts.push(generatedPicture(s,sample.id,view));
 }
 mark('actual-generated-night-pictures',s);return{completed:true,source,route,receipts,scope:source.scope};
}
export function selfTestGenerated(){
 const audit=auditGenerated();assert(approach(audit.tile,[2.7,-184.]).goal.every(Number.isFinite));
 const s={street_lamps:{generated_fill:true,source_ready:true,gpu_ready:true,lit_source:{segments:4003,references:9283},generated:{lamps:1,owners:1,bytes:1442488,work:123},placement:{generated_ready:1,cpu_bytes:7071000},generated_samples:[{id:262144,pictured:true,owner_count:1,z:100,point:[0,0],kind:3}],render:{on:1,models:1,pools:1,glows:1},shared_map_bytes:16777216,shadow_level:0}};
 generatedPicture(s,262144,'third');assert.throws(()=>generatedPicture(s,262145,'third'));
 const missing=structuredClone(s);missing.street_lamps.generated_samples[0].pictured=false;assert.throws(()=>generatedPicture(missing,262144,'third'));
 const retired=structuredClone(s);retired.street_lamps.generated_samples[0].owner_count=0;assert.throws(()=>generatedPicture(retired,262144,'third'));
 const overflow=structuredClone(s);overflow.street_lamps.render.pools=6001;assert.throws(()=>generatedPicture(overflow,262144,'third'));
 return{...audit,tile:undefined};
}

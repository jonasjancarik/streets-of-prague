// Short ordinary hung-lamp framing extension; existing lifecycle evidence reused.
import assert from'node:assert/strict';
import{readFileSync,statSync}from'node:fs';
import{join,resolve}from'node:path';
import{gunzipSync}from'node:zlib';
import{createHash}from'node:crypto';
const root=resolve(import.meta.dirname,'..'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function auditCables(){
 const paths=['src/lamps.ts','public/data/ujezd_now/lamps.bin.gz','public/data/ujezd_now/tiles/2_1.json'];
 const files=paths.map(p=>{const f=join(root,p);assert(statSync(f).size<2*1024*1024);return readFileSync(f);});
 const raw=gunzipSync(files[1],{maxOutputLength:2*1024*1024}),n=raw.readUInt32LE(0),id=1272,point=[raw.readFloatLE(4+id*8),raw.readFloatLE(8+id*8)];assert.equal(n,1302);assert.equal(raw[4+n*8+id],7);
 return{scope:'Source real wall-anchored hung-lamp cables, authored5segments/span,0.3m sag and mapped/generated owner retention; short ordinary Foot approach and Eye/TPV/top pictures. Existing save/GPU lifecycle reused; no banners/post physics/close shadows/performance claim',id,point,goal:[32.257570457331234,-221.05792147999966],files:Object.fromEntries(paths.map((p,i)=>[p,{bytes:files[i].length,sha256:createHash('sha256').update(files[i]).digest('hex')}]))};
}
export function cablePicture(s,id,view){
 const l=s.street_lamps,c=l?.cables,r=l?.render,p=l?.cable_samples?.find(p=>p?.id===id);
 assert(l?.source_ready&&l.gpu_ready&&!l.source_error&&!l.view_error);
 assert(c?.contributions>0&&c.rows>0&&c.owners>0&&c.owners<=64&&c.ready>0&&c.clipped===0&&c.work<=20000000);
 assert(c.bytes>0&&c.bytes<512*1024&&l.placement.cpu_bytes<=8*1024*1024);assert.equal(l.shared_map_bytes,16777216);
 assert(p&&p.owners>0&&p.point.every(Number.isFinite)&&Number.isFinite(p.ground)&&p.anchors.flat().every(Number.isFinite));
 assert.equal(p.partner,null);assert.equal(p.vertices[1]-p.vertices[0],20);assert(p.vertices[0]>=0&&p.vertices[1]<=r.cable_vertices);
 assert.equal(r.cable_vertices,c.segments*2);assert(r.cable_vertices>0&&r.cable_vertices<=16000);
 if(s.capture_draw){assert.equal(s.capture_draw.street_lamp_cable_segments,c.segments);assert(s.capture_draw.street_lamp_draws>0);}
 if(view==='eye'){const feet=s.game.walker_support.gz+s.game.walker.z;assert(!s.game.driving&&s.camera.eye[1]-feet>.8&&s.camera.eye[1]-feet<2.4);}
 if(view==='overhead')assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 return{sample:p,cables:c,render:r,camera:s.camera,draw:s.capture_draw??null};
}
export async function observeCables({call,step,shot,mark,walk}){
 const source=auditCables();let s=await call({op:'status'});assert(!s.game.driving&&s.street_lamps?.render?.on>.5);
 await walk(source.goal,'real-hung-cable-foot-approach');const receipts=[];
 for(const [label,view]of [['hung-cable-night-third','third'],['hung-cable-night-eye','eye'],['hung-cable-night-top','overhead']]){
  await call({op:'view',view});await step({},24);s=await call({op:'status'});
  const p=s.street_lamps?.cable_samples?.find(p=>p?.id===source.id);assert(p,'same actual supported cable sample absent');
  assert(Math.hypot(p.point[0]-source.point[0],p.point[1]-source.point[1])<1e-9,'wrong original survey owner');
  if(view!=='overhead'){const w=s.game.walker,target=p.ground+6.4;await call({op:'orbit',yaw:wrap(Math.atan2(p.point[1]-w.y,p.point[0]-w.x)-w.h),pitch:Math.atan2(target-s.camera.eye[1],Math.hypot(p.point[0]-s.camera.eye[0],-p.point[1]-s.camera.eye[2]))});await step({},24);}
  s=await shot(label,view);receipts.push(cablePicture(s,source.id,view));
 }
 mark('actual-wall-anchored-cable-pictures',s);return{completed:true,source,receipts,scope:source.scope};
}
export function selfTestCables(){
 const audit=auditCables(),s={street_lamps:{source_ready:true,gpu_ready:true,cables:{contributions:1,rows:1,owners:1,ready:1,clipped:0,work:10,bytes:394800,segments:10},render:{cable_vertices:20},placement:{cpu_bytes:7659000},shared_map_bytes:16777216,cable_samples:[{id:1272,owners:1,point:audit.point,ground:10,anchors:[[1,2],[3,4]],partner:null,vertices:[0,20]}]}};
 cablePicture(s,1272,'third');assert.throws(()=>cablePicture(s,1273,'third'));
 const retired=structuredClone(s);retired.street_lamps.cable_samples[0].owners=0;assert.throws(()=>cablePicture(retired,1272,'third'));
 const stale=structuredClone(s);stale.street_lamps.render.cable_vertices=0;assert.throws(()=>cablePicture(stale,1272,'third'));return audit;
}

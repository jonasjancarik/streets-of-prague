// Additive ordinary 56_64 walk in the existing landmark observer.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const sha=b=>createHash('sha256').update(b).digest('hex');
export function auditMemorial(root){
 const data=join(root,'public/data/praha_now'),read=p=>readFileSync(join(data,p));
 const raw=read('tiles/56_64.json'),manifest=read('landmarks.json'),tile=JSON.parse(raw),marks=JSON.parse(manifest),hus=marks.find(m=>m.name==='hus');
 const bankBytes=readFileSync(new URL('../rust/assets/memorial-lawn-v1.json',import.meta.url)),bank=JSON.parse(bankBytes);
 const record=bank.records.find(r=>r.tile==='56_64'&&r.raw_sha256===sha(raw)&&r.landmarks_sha256===sha(manifest));
 assert(record&&hus&&hus.home==='56_64','actual current embedded memorial inputs');
 const approach=tile.walk.find(e=>e.id==='4076417935>9297251788>0'),stone=tile.walk.find(e=>e.id==='4076417935>12043901312>0');
 assert(approach&&stone&&[approach,stone].every(e=>!e.bridge&&!e.tunnel&&!(e.level??0)));
 assert.deepEqual(approach.pts[0],stone.pts[0]);
 // The edge continues onto the Source-solid monument pedestal. Finish at
 // its real lawn point, already traversed with grass footsteps in the receipt.
 const cold=approach.pts.at(-1),lawn=[-3185.54,3132.43],goal=lawn;assert(stone.pts.some(p=>p.every((v,k)=>v===lawn[k])));
 const hole=hus.polygons[0][0].reduce((a,p)=>a.map((v,k)=>v+p[k]/hus.polygons[0][0].length),[0,0]);
 const model_file='public/jan-hus.glb',modelBytes=readFileSync(join(root,model_file));
 const model=JSON.parse(modelBytes.subarray(20,20+modelBytes.readUInt32LE(12))),triangles=model.meshes.reduce((sum,m)=>sum+m.primitives.reduce((n,p)=>n+model.accessors[p.indices].count/3,0),0);
 assert.equal(triangles,23762,'actual authenticated Hus model triangles');
 return{area:'praha',tile:[56,64],name:'hus',cold,goal,lawn,hole,target:[-3182,23,-3122],model_file,expected:{parents:0,house_rows:[],triangles},ready_names:['hus'],frontages:[],source_walk_edges:[approach.id,stone.id],inputs:{[model_file]:{bytes:modelBytes.length,sha256:sha(modelBytes)},raw_sha256:sha(raw),landmarks_sha256:sha(manifest),bank_sha256:sha(bankBytes)},scope:'Actual memorial lawn subtraction and stone hole; normal WalkingWay, Eye footfall, TPV/Eye/overhead and existing same-owner recovery. Other Stage4 gaps remain required.'};
}
export async function observeMemorial({call,step,mark,recordWalkRoute,guard,onObstruction,source}){
 const samples=[];
 for(const [name,point,footing]of [['lawn',source.lawn,'grass'],['stone-hole',source.hole,'hard']]){
  const surface=await call({op:'surface',x:point[0],y:point[1],level:0});
  assert(surface.ready&&surface.sound?.ready&&!surface.sound.footing_error,'actual memorial sound/support readiness');
  assert.equal(surface.sound.footing,footing);samples.push({name,point,surface});
 }
 await call({op:'view',view:'eye'});let grass=false;
 const walkingStep=async(...args)=>{const s=await step(...args);grass||=s.audio?.feet?.recent?.some(r=>r.footing==='grass'&&!r.world_error);return s;};
 const path=await walkSourceRoute({call,step:walkingStep,mark,recordWalkRoute},{goal:source.goal,goalLevel:0,label:'actual-Hus-lawn-stone-walk',onObstruction,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-source.goal[0],s.game.walker.y-source.goal[1])<.2,guard});
 assert(grass,'ordinary Eye walk must produce an actual grass footfall');
 const state=await call({op:'status'});mark('actual-Hus-lawn-footfall',{...state,memorial_lawn:{samples,grass_footfall:grass}});
 return path;
}

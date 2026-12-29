import assert from 'node:assert/strict';
import {adaptiveProfile,furnitureProfile,contactProfile,hasFurniture,scenePropCounts,isAdaptive,adaptiveMemory,cache49Profile,shapeCredit,checkLocalR2} from './rust-rapier-r2-local.mjs';
// Immutable historical partitions and the measured full scheduled-rail R2
// partition stay explicit. No arbitrary or uncharged Scene is accepted.
export function sceneBudget(p){
  const cache49=cache49Profile(p.memory_profile),supplementary=shapeCredit(p);
  const base=p.reservation_bytes-supplementary;
  const current=hasFurniture(p.memory_profile),contacts=p.memory_profile===contactProfile;
  const host=contacts?22:current?20:19;
  assert((current?[192+host]:[64,96,128,144,211]).map(n=>n*1024*1024).includes(base),'unknown physics Scene reservation');
  assert([p.scene.owned_bytes,p.scene.shape_reservation_bytes].every(n=>Number.isSafeInteger(n)&&n>=0),'invalid physics reservation accounting');
  // Absent metadata belongs to the immutable historical 1 MiB partition.
  const records=p.owner_record_reservation_bytes??1024*1024;
  const native=base===(192+host)*1024*1024;
  if(native){assert(cache49||p.memory_profile==='native_full_city_192_19_cache2048','unknown Native Scene profile');assert.equal(p.scene.memory_profile,cache49?'native_full_city_cache49':'native_full_city');if(cache49||p.scene.chunk_limit!==undefined)assert.equal(p.scene.chunk_limit,cache49?49:9);assert(p.scene.chunks<=(cache49?49:9),'Native Source item ceiling');assert.equal(p.shape_reservation_limit_bytes,192*1024*1024+supplementary);assert.equal(p.scene.shape_limit_bytes,192*1024*1024+supplementary);if(p.io?.cpu_admission?.limit_bytes!==undefined)assert.equal(p.io.cpu_admission.limit_bytes,isAdaptive(p.memory_profile)?adaptiveMemory(p.io.cpu_admission).cpu:2048*1024*1024);}
  const full=current||[128,144,211].map(n=>n*1024*1024).includes(base);
  assert(full?p.r2_requested&&records===host*1024*1024:records===1024*1024 || (p.reservation_bytes===96*1024*1024 && records===2*1024*1024),'unknown physics owner partition');
  if(current)assert(Number.isSafeInteger(p.aggregate_owner_record_reservation_bytes)&&p.aggregate_owner_record_reservation_bytes>=0&&p.aggregate_owner_record_reservation_bytes<=records,'aggregate native records exceed host partition');
  assert(p.scene.owned_bytes<=(current?(contacts?21:19)*1024*1024:records),'physics owner records exceed charged partition');
  if(p.r2?.local_envelope)checkLocalR2({physics:p});
  const shapes=p.reservation_bytes-records;
  assert(p.shape_reservation_limit_bytes===undefined || p.shape_reservation_limit_bytes===shapes,'physics shape partition mismatch');
  assert(p.scene.shape_reservation_bytes<=shapes,'actual shapes exceed charged Scene share');
  return shapes;
}

// Extend this existing budget validator's explicit unit cases. These are policy
// inputs, not fabricated gameplay/fit evidence; real eight-page closure uses the
// unchanged ordinary R2 route with its actual profile tag and Scene receipts.
export function selfTest(){
  for(const [shape,reservation,cpu]of [[109,128,800],[125,144,1280],[192,211,2048]]){
    const p={compiled:true,requested:true,r2_requested:true,reservation_bytes:reservation*1024*1024,owner_record_reservation_bytes:19*1024*1024,
      shape_reservation_limit_bytes:shape*1024*1024,aggregate_owner_record_reservation_bytes:19*1024*1024,
      scene:{owned_bytes:19*1024*1024,shape_reservation_bytes:shape*1024*1024,chunks:8,props:20,static_collider_limit:128},
      io:{cpu_admission:{limit_bytes:cpu*1024*1024},cache_cpu_bytes_including_temporary:cpu*1024*1024}};
    if(shape===192){p.memory_profile='native_full_city_192_19_cache2048';p.scene.memory_profile='native_full_city';p.scene.shape_limit_bytes=192*1024*1024;}
    assert.equal(sceneBudget(p),shape*1024*1024);checkLocalR2({physics:p});
    const wrong=structuredClone(p);wrong.shape_reservation_limit_bytes++;assert.throws(()=>sceneBudget(wrong));assert.throws(()=>checkLocalR2({physics:wrong}));
    const over=structuredClone(p);over.scene.shape_reservation_bytes++;assert.throws(()=>sceneBudget(over));
    const cpuWrong=structuredClone(p);cpuWrong.io.cpu_admission.limit_bytes++;assert.throws(()=>checkLocalR2({physics:cpuWrong}));
    if(shape===192){for(const key of ['memory_profile','reservation_bytes','owner_record_reservation_bytes']){const bad=structuredClone(p);bad[key]=key==='memory_profile'?'unknown':bad[key]+1;assert.throws(()=>sceneBudget(bad));}
      const oldOver=structuredClone(p);oldOver.scene.chunks=10;assert.throws(()=>sceneBudget(oldOver));assert.throws(()=>checkLocalR2({physics:oldOver}));
      const next=structuredClone(p);next.memory_profile='native_full_city_192_19_cache2048_tiles49';next.scene.memory_profile='native_full_city_cache49';next.scene.chunk_limit=49;next.scene.chunks=10;
      assert.equal(sceneBudget(next),192*1024*1024);checkLocalR2({physics:next});
      const live=structuredClone(next),M=1024**2;
      live.memory_profile=adaptiveProfile;
      live.io.cpu_admission={limit_bytes:3072*M,source_gpu_profile:'native_full_city_adaptive_v1',source_gpu_profile_bytes:2048*M,
        memory_plan:{shared:true,ram:{total:16384*M,available:7168*M},local:{budget:8192*M,usage:3072*M,dedicated:0},cpu:3072*M,gpu:2048*M}};
      assert.equal(sceneBudget(live),192*M);checkLocalR2({physics:live});
      const furniture=structuredClone(live);
      furniture.memory_profile=furnitureProfile;
      furniture.owner_record_reservation_bytes=20*M;
      furniture.aggregate_owner_record_reservation_bytes=20*M;
      furniture.reservation_bytes=212*M;
      furniture.scene.static_collider_limit=457;
      furniture.scene.static_colliders=457;
      for(const mutate of [s=>s.static_colliders++,s=>s.static_collider_limit++,s=>delete s.static_colliders]){
        const bad=structuredClone(furniture);mutate(bad.scene);
        assert.throws(()=>checkLocalR2({physics:bad}));
      }
      assert.equal(sceneBudget(furniture),192*M);checkLocalR2({physics:furniture});
      const contacts=structuredClone(furniture);
      Object.assign(contacts,{memory_profile:contactProfile,reservation_bytes:214*M,
        owner_record_reservation_bytes:22*M,aggregate_owner_record_reservation_bytes:22*M});
      Object.assign(contacts.scene,{owned_bytes:21*M,prop_limit:160,furniture_pool:160,props:160});
      for(const [key,n] of Object.entries({boards:64,benches:64,wire_poles:0,lamp_posts:0,traffic_sign_posts:0}))
        contacts[key]={active:Array(n).fill({})};
      contacts.poses=Array(32).fill({});
      contacts.boards.capacity=64;
      contacts.boards.same_prop_pool=160;
      assert.equal(sceneBudget(contacts),192*M);checkLocalR2({physics:contacts});
      const signs=structuredClone(contacts);
      signs.boards.active=[];signs.benches.active=[];
      signs.traffic_sign_posts={active:Array(128).fill({}),same_prop_pool:128};
      checkLocalR2({physics:signs});
      for(const mutate of [s=>delete s.traffic_sign_posts.same_prop_pool,
        s=>s.traffic_sign_posts.same_prop_pool=64,
        s=>{s.traffic_sign_posts.active.push({});s.poses.pop()},
        s=>{s.benches.active.push({});s.scene.props++}]){
        const bad=structuredClone(signs);mutate(bad);
        assert.throws(()=>checkLocalR2({physics:bad}));
      }
      const dense=structuredClone(contacts),more=602453728-192*M;
      dense.supplementary_shape_credit_bytes=more;
      dense.reservation_bytes+=more;dense.shape_reservation_limit_bytes+=more;
      dense.scene.shape_limit_bytes+=more;dense.scene.shape_reservation_bytes+=more;
      dense.io.cpu_admission.charged_now=[dense.io.cache_cpu_bytes_including_temporary,0];
      assert.equal(sceneBudget(dense),602453728);checkLocalR2({physics:dense});
      for(const mutate of [s=>s.scene.shape_reservation_bytes--,s=>delete s.io.cpu_admission.charged_now,
        s=>s.io.cpu_admission.charged_now[0]=s.reservation_bytes-1,s=>s.io.cache_cpu_bytes_including_temporary=s.reservation_bytes-1,
        s=>s.io.cpu_admission.charged_now[0]=s.io.cpu_admission.limit_bytes+1]){
        const bad=structuredClone(dense);mutate(bad);
        assert.throws(()=>sceneBudget(bad));assert.throws(()=>checkLocalR2({physics:bad}));
      }
      for(const mutate of [s=>s.scene.owned_bytes++,s=>s.memory_profile=furnitureProfile,s=>s.aggregate_owner_record_reservation_bytes++]){
        const bad=structuredClone(contacts);mutate(bad);
        assert.throws(()=>sceneBudget(bad));assert.throws(()=>checkLocalR2({physics:bad}));
      }
      contacts.boards.active.push({});contacts.benches.active.pop();
      assert.throws(()=>scenePropCounts(contacts));
      for(const change of [b=>b.memory_profile=adaptiveProfile,b=>b.owner_record_reservation_bytes-=M,
        b=>b.reservation_bytes-=M,b=>b.aggregate_owner_record_reservation_bytes++]){
        const bad=structuredClone(furniture);change(bad);
        assert.throws(()=>sceneBudget(bad));assert.throws(()=>checkLocalR2({physics:bad}));
      }
      const engineOver=structuredClone(furniture);engineOver.scene.owned_bytes++;
      assert.throws(()=>sceneBudget(engineOver));
      for(const mutate of [a=>a.limit_bytes++,a=>a.memory_plan.cpu++,a=>a.source_gpu_profile_bytes++,
        a=>a.memory_plan.shared=false,a=>a.memory_plan.local.usage+=2048*M,a=>a.memory_plan.ram.available--]){
        const bad=structuredClone(live);mutate(bad.io.cpu_admission);
        assert.throws(()=>sceneBudget(bad));assert.throws(()=>checkLocalR2({physics:bad}));
      }
      const funded=structuredClone(next),extra=8521592;funded.supplementary_shape_credit_bytes=extra;funded.reservation_bytes+=extra;funded.shape_reservation_limit_bytes+=extra;funded.scene.shape_limit_bytes+=extra;funded.scene.shape_reservation_bytes+=extra;
      assert.equal(sceneBudget(funded),192*1024*1024+extra);checkLocalR2({physics:funded});
      for(const mutate of [s=>s.reservation_bytes--,s=>s.scene.shape_limit_bytes--,s=>s.supplementary_shape_credit_bytes=368*1024*1024+1,s=>s.memory_profile='native_full_city_192_19_cache2048']){const bad=structuredClone(funded);mutate(bad);assert.throws(()=>sceneBudget(bad));assert.throws(()=>checkLocalR2({physics:bad}));}

      for(const mutate of [s=>s.scene.chunks=50,s=>s.scene.chunk_limit=50,s=>s.scene.shape_reservation_bytes++,s=>s.io.cpu_admission.limit_bytes++]){const bad=structuredClone(next);mutate(bad);assert.throws(()=>sceneBudget(bad));}
    }
  }
}

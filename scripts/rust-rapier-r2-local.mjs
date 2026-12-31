import assert from 'node:assert/strict';
export const adaptiveProfile='native_full_city_192_19_adaptive_v1_tiles49';
export const furnitureProfile='native_full_city_192_20_adaptive_v1_tiles49';
export const contactProfile='native_full_city_192_22_adaptive_v1_tiles49';
export const hasFurniture=p=>p===furnitureProfile||p===contactProfile;
export const isAdaptive=p=>p===adaptiveProfile||hasFurniture(p);
export const cache49Profile=p=>isAdaptive(p)||p==='native_full_city_192_19_cache2048_tiles49';

// Older recordings used one construction worker as a second ceiling.
// A larger scene needs the actual charge in both current cache readings.
export function shapeCredit(p){
  const extra=p.supplementary_shape_credit_bytes??0,M=1024**2;
  assert(Number.isSafeInteger(extra)&&extra>=0&&(!extra||cache49Profile(p.memory_profile)),'invalid actual supplementary Scene funding');
  if(extra>368*M){
    assert.equal(p.memory_profile,contactProfile);
    assert.equal(p.scene?.shape_reservation_bytes,192*M+extra);
    assert.equal(p.reservation_bytes,214*M+extra);
    const a=p.io?.cpu_admission;
    for(const n of [a?.charged_now?.[0],p.io?.cache_cpu_bytes_including_temporary])
      assert(Number.isSafeInteger(n)&&p.reservation_bytes<=n&&n<=a.limit_bytes,'Scene must fit its inclusive CPU charge');
  }
  return extra;
}

// Recompute from the adapter snapshot. Never trust a larger declared ceiling
// or infer a dedicated pool from shared system memory.
function elasticMemory({ram, local, shared, charged, max_mib, policy}) {
  const M = 1024 ** 2, integer = n => Number.isSafeInteger(n) && n >= 0;
  assert.equal(policy?.version, 3);
  assert.equal(typeof shared, 'boolean');
  assert(max_mib === null || max_mib === 2048);
  assert(Array.isArray(charged) && charged.length === 2 && charged.every(integer));
  const {caps_mib, mac_normal_pressure, windows_commit_bytes: commit} = policy;
  assert.equal(typeof mac_normal_pressure, 'boolean');
  const requested = policy.gpu_request_bytes;
  if (requested !== undefined) {
    assert(local === null && ram !== null && integer(requested) && requested > 0);
    assert(integer(charged[1] + requested));
  }
  assert(commit === null || (integer(commit) && ram !== null && !mac_normal_pressure));
  assert(Array.isArray(caps_mib) && caps_mib.length === 2 &&
    caps_mib.every(n => n === null || (integer(n) && n > 0 && n < 2 ** (max_mib === null ? 44 : 12))));
  const [cpuCap, gpuCap] = caps_mib.map(n => Math.min(n ?? Infinity, max_mib ?? Infinity) * M);
  let cpu = Math.min(cpuCap, 2048 * M), gpu = Math.min(gpuCap, 1280 * M);
  if (local !== null) {
    const {budget, usage, dedicated} = local;
    assert(integer(budget) && budget > 0 && integer(usage) && integer(dedicated) && (shared || dedicated > 0));
    const room = budget - Math.max(0, usage - charged[1]);
    const usable = Math.max(0, Math.min(room, shared ? Infinity : dedicated) - 256 * M);
    gpu = Math.min(usable, shared && ram === null ? gpu : gpuCap);
  } else assert(shared);
  if (ram !== null) {
    const {total, available} = ram;
    assert(integer(total) && total > 0 && integer(available) && available <= total);
    const free = shared && commit !== null ? Math.min(available, commit) : available;
    const reserve = Math.min(Math.max(2048 * M, Math.floor(total / 8)), 3072 * M);
    const gpuUsed = shared ? Math.min(charged[1], local?.usage ?? 0) : 0;
    const own = Math.min(total - available, charged[0] + gpuUsed);
    let pool = Math.max(0, free + own - reserve);
    if (!shared) {
      cpu = Math.min(cpuCap, pool, commit === null ? Infinity : Math.max(0, commit + own - 1024 * M));
    } else {
      if (mac_normal_pressure && !local?.dedicated) pool = Math.max(pool, Math.floor(total / 4));
      // Share unused room. Under actual pressure charge both sides in
      // proportion to their existing claims, respecting adapter/host bounds.
      let graphics = charged[1];
      if (local === null) {
        // Only the outstanding mandatory bill can increase the fallback.
        // Debit the same pool without adding the request to observed usage.
        const needed = Math.ceil((graphics + (requested ?? 0)) / M) * M;
        gpu = Math.min(gpuCap, Math.max(1280 * M, needed));
        graphics = Math.max(graphics, Math.min(needed, pool - charged[0]));
      }
      const c = Math.min(charged[0], cpuCap), g = Math.min(graphics, gpu);
      const share = pool >= c + g ? c + Math.floor((pool - c - g) * 3 / 5)
        : Number(BigInt(pool) * BigInt(c) / (BigInt(c) + BigInt(g)));
      cpu = Math.min(cpuCap, Math.max(pool - gpu, share));
      gpu = Math.min(gpu, pool - cpu);
    }
  }
  return [cpu, gpu].map(n => Math.floor(n / M) * M);
}

// The active sample is the authority for live owners. A smaller pending
// sample can legitimately have no headroom, including a zero target.
function checkPressure(state, active) {
  if (!state?.demand) return; // Warm-up or a compact route receipt.
  const {pending, targets, demand, pressure, pressure_by_resource: flags, resize_wait: wait} = state;
  for (const resource of ['cpu', 'gpu']) {
    assert.equal(typeof flags[resource], 'boolean');
    assert.equal(typeof wait[resource], 'boolean');
    assert(!wait[resource] || flags[resource]);
  }
  assert.equal(pressure, flags.cpu || flags.gpu);
  assert.equal(pending !== null, wait.cpu || wait.gpu);
  if (pending !== null) {
    assert.deepEqual([pending.cpu, pending.gpu], elasticMemory(pending), 'invalid pending plan');
    assert.equal(pending.max_mib, active.max_mib);
    if (!active.shared && !pending.shared) {
      for (const resource of ['cpu', 'gpu']) {
        if (!wait[resource]) assert.equal(active[resource], pending[resource]);
      }
    }
  }
  const cap = demand.limit_gib;
  assert([0, 2, 3, 4, 6].includes(cap));
  assert(!cap || demand.choice === 'custom');
  const limit = cap ? cap * 1024 ** 3 : Infinity;
  const plans = pending ? [active, pending] : [active];
  assert.deepEqual(targets, [
    Math.min(limit, ...plans.map(p => p.cpu)),
    Math.min(limit, ...plans.map(p => p.local === null ? Math.min(p.gpu, 1280 * 1024 ** 2) : p.gpu)),
  ], 'invalid city targets');
}

export function adaptiveMemory(a){
  assert.equal(a?.source_gpu_profile,'native_full_city_adaptive_v1');
  const {ram,local,shared,cpu,gpu,charged=[0,0],max_mib=4096,policy}=a.memory_plan;
  const M=1024**2,integer=n=>Number.isSafeInteger(n)&&n>=0;
  assert.equal(typeof shared,'boolean');
  if (policy?.version === 3) {
    const [expectedCpu, expectedGpu] = elasticMemory(a.memory_plan);
    assert(cpu > 0 && gpu > 0);
    assert.equal(cpu, expectedCpu, 'city CPU ceiling differs from the hardware and override sample');
    assert.equal(gpu, expectedGpu, 'city GPU ceiling differs from the hardware and override sample');
    assert.equal(a.limit_bytes, cpu);
    assert.equal(a.source_gpu_profile_bytes, gpu);
    checkPressure(a.memory_policy, a.memory_plan);
    return {cpu, gpu};
  }
  assert([2048,4096,8192].includes(max_mib));
  assert(Array.isArray(charged)&&charged.length===2&&charged.every(n=>integer(n)&&n<=8192*M));
  // Historical receipts have no platform inputs. Preserve their original
  // calculation instead of accepting any value below a guessed ceiling.
  const legacy=policy===undefined;
  if(!legacy){
    assert.equal(policy?.version,2,'unknown city memory policy');
    assert([2048,8192].includes(max_mib));
    assert(Array.isArray(a.memory_plan.charged),'missing charges at the hardware sample');
    assert.equal(typeof policy.mac_normal_pressure,'boolean');
    assert(policy.windows_commit_bytes===null ||
      (integer(policy.windows_commit_bytes)&&ram!==null&&!policy.mac_normal_pressure));
    assert(Array.isArray(policy.caps_mib)&&policy.caps_mib.length===2&&
      policy.caps_mib.every(n=>integer(n)&&n>0&&n<=max_mib));
  }
  const commit=policy?.windows_commit_bytes??null;
  let c=2048*M,g=1280*M;
  if(ram!==null){
    const {total,available}=ram;
    assert(integer(total)&&total>0&&integer(available)&&available<=total);
    const free=shared&&commit!==null?Math.min(available,commit):available;
    const own=Math.min(total-free,charged[0]+(shared?charged[1]:0));
    const reserve=Math.min(Math.max(2048*M,Math.floor(total/8)),shared||legacy?Infinity:3072*M);
    let pool=Math.min(Math.floor(total/3),Math.max(0,free+own-reserve));
    if(shared&&policy?.mac_normal_pressure&&(local===null||local.dedicated===0))
      pool=Math.max(pool,Math.min(Math.floor(total/4),8192*M));
    c=shared?Math.floor(pool*3/5):Math.min(pool,Math.floor(total/4));
    if(!shared&&commit!==null)c=Math.min(c,Math.max(0,commit+own-1024*M));
    g=shared?pool-c:max_mib*M;
  }
  if(local!==null){
    const {budget,usage,dedicated}=local;
    assert(integer(budget)&&budget>0&&integer(usage)&&integer(dedicated)&&(shared||dedicated>0));
    g=Math.min(g,Math.min(budget-Math.max(0,usage-charged[1]),shared?Infinity:dedicated)-Math.max(Math.floor(budget/4),256*M));
  }else{
    assert(shared);
    c=Math.min(c,2048*M);
    g=Math.min(g,1280*M);
  }
  const cap=(v,i)=>Math.min(policy?.caps_mib[i]??max_mib,Math.floor(v/M))*M;
  assert(cpu>0&&gpu>0);
  assert.equal(cpu,cap(c,0),'city CPU ceiling differs from the hardware and override sample');
  assert.equal(gpu,cap(g,1),'city GPU ceiling differs from the hardware and override sample');
  assert.equal(a.limit_bytes,cpu);
  assert.equal(a.source_gpu_profile_bytes,gpu);
  return {cpu,gpu};
}

// CPU-only origin and destination support can outlive an image. The older
// adaptive profiles held zero or one extra 16-tile region instead of two.
export function checkCityResidency(c,a){
  const adaptive=a.source_gpu_profile==='native_full_city_adaptive_v1';
  const cpu=a.cpu_world_limit??49;
  const within=(n,max)=>Number.isSafeInteger(n)&&n>=0&&n<=max;
  if(adaptive&&[2,3].includes(a.memory_plan?.policy?.version)){
    assert.equal(a.cpu_world_limit,81);
    assert.equal(a.render_world_limit,49);
    // This reading includes the fixed renderer allowance. Queue callbacks
    // may run between samples, so check both readings against the limits.
    assert(within(a.charged_now?.[0],a.limit_bytes)&&within(a.charged_now?.[1],a.source_gpu_profile_bytes),
      'city usage including fixed allowances exceeds the active limits');
  }else{
    assert(cpu===49||(adaptive&&[65,81].includes(cpu)));
    if(a.render_world_limit!==undefined)assert.equal(a.render_world_limit,49);
  }
  assert(within(c.wanted,cpu)&&within(c.pending_jobs,2),'city tile or worker limit exceeded');
  assert(within(c.coarse_ready,Math.min(c.wanted,49)),'city image limit exceeded');
  assert(within(c.cpu_bytes,a.limit_bytes)&&within(c.gpu_bytes,a.gpu_limit_bytes)&&
    within(c.external_gpu_bytes,a.source_gpu_profile_bytes-c.gpu_bytes),'city cache byte limit exceeded');
}
// Legacy Cache49 receipts fund 128. In the 160-slot contact profile a wider
// sign roster may borrow unused slots. Only an explicit receipt opts in.
export function scenePropCounts(p,{partial=false}={}){
  const cache49=cache49Profile(p.memory_profile)&&p.scene?.memory_profile==='native_full_city_cache49',limit=cache49&&p.scene.prop_limit===160?160:cache49?128:32;
  if(p.scene?.prop_limit!==undefined)assert.equal(p.scene.prop_limit,limit,'unexpected physical Scene prop capacity');
  assert(Number.isSafeInteger(p.scene?.props)&&p.scene.props>=0&&p.scene.props<=limit,'declared Scene prop profile exceeded');
  const count=(name,cap,pool=cap)=>{const a=p[name]?.active;if(p[name]!==undefined){assert(Array.isArray(a)&&a.length<=cap,'admitted '+name+' family exceeded');if(p[name].same_prop_pool!==undefined)assert.equal(p[name].same_prop_pool,pool,'prop pool changed');if(p[name].capacity!==undefined)assert.equal(p[name].capacity,cap,'prop family quota changed');}return p[name]===undefined?null:a.length;};
  // New Cache49 scenes can use every otherwise free paid prop slot for
  // rigid furniture. Historical receipts keep their original joint bound.
  const elastic=p.scene.furniture_pool!==undefined;
  if(elastic)assert.equal(p.scene.furniture_pool,limit,'unfunded furniture capacity');
  const expanded=p.memory_profile===contactProfile;
  if(expanded)assert(elastic&&limit===160,'expanded boards require paid native prop bank');
  const signCap=expanded&&p.traffic_sign_posts?.same_prop_pool===128?128:limit===160?64:32;
  const poles=count('wire_poles',32),lamps=count('lamp_posts',32),signs=count('traffic_sign_posts',signCap),boards=count('boards',expanded?64:16,expanded?limit:32),benches=count('benches',elastic?limit:32);
  // Compact transport omits rosters; absence is unknown, never an empty family.
  const posts=[poles,lamps,signs].every(n=>n!==null)?poles+lamps+signs:null,base=posts===null?null:p.scene.props-posts;
  if(base!==null)assert(base>=0&&base<=(elastic?limit:32),'joint physical prop bank exceeded');
  if(elastic&&base!==null&&benches!==null){
    const fixed=benches+(expanded?(boards??0):0);
    assert(base>=fixed&&base-fixed<=32+(expanded&&boards===null?64:0),'bin/board bank exceeded');
  }
  if(p.poses!==undefined)assert(Array.isArray(p.poses)&&p.poses.length<=32,'actual bin subset exceeded');
  const complete=posts!==null&&boards!==null&&benches!==null&&Array.isArray(p.poses);
  if(!partial&&p.r2?.active&&(p.poses!==undefined||[poles,lamps,signs,boards,benches].some(n=>n!==null)))assert(complete,'full Scene prop ownership rosters absent');
  if(complete)assert.equal(p.scene.props,p.poses.length+boards+benches+posts,'complete Scene prop ownership count differs');
  return{limit,total:p.scene.props,base,posts,poles,lamps,signs,boards,benches};
}
// Test API acceptance only. This is the explicitly bounded local milestone.
export function checkLocalR2(s,{ready=false}={}){
  const p=s.physics;assert(p?.compiled&&p.requested&&p.r2_requested,'actual R2 backend required');
  assert(!p.error&&!p.scene?.fault&&!p.io?.upgrade?.error,'actual R2 fault');
  const contacts=p.memory_profile===contactProfile;
  const records=contacts?22:p.memory_profile===furnitureProfile?20:19;
  const full=p.owner_record_reservation_bytes===records*1024*1024,recordLimit=(full?records:2)*1024*1024;
  const engineLimit=(full?(contacts?21:19):2)*1024*1024;
  const cache49=cache49Profile(p.memory_profile);
  const native=cache49||p.memory_profile==='native_full_city_192_19_cache2048';
  const supplementary=shapeCredit(p);
  if(native){assert(full,'Native full-city records partition');if(p.scene){assert.equal(p.scene.memory_profile,cache49?'native_full_city_cache49':'native_full_city');if(cache49||p.scene.chunk_limit!==undefined)assert.equal(p.scene.chunk_limit,cache49?49:9);assert.equal(p.scene.shape_limit_bytes,192*1024*1024+supplementary);assert.equal(p.scene.static_collider_limit,hasFurniture(p.memory_profile)?457:128);
    if(hasFurniture(p.memory_profile)){
      assert(Number.isSafeInteger(p.scene.owned_bytes)&&p.scene.owned_bytes>=0&&p.scene.owned_bytes<=engineLimit,'engine record ceiling');
      const live=p.scene.static_colliders;
      assert(Number.isSafeInteger(live)&&live>=0&&live<=p.scene.static_collider_limit,'live static Scene colliders');
      assert.equal(p.scene.static_collider_limit+3476+160+3,4096,'prepaid Rapier collider arena');
    }
    assert(p.scene.chunks<=(cache49?49:9),'Native profile changed Scene counts');}}
  if(s.brief_owned_drive)assert.equal(s.validation_scope,'praha_parked_owned_drive_v1','unknown partial owner transport');
  if(p.scene)scenePropCounts(p,{partial:s.brief_owned_drive===true});
  const sixTile=full&&p.shape_reservation_limit_bytes===125*1024*1024;
  if(p.io?.cpu_admission?.limit_bytes!==undefined){const limit=isAdaptive(p.memory_profile)?adaptiveMemory(p.io.cpu_admission).cpu:(native?2048:full?(sixTile?1280:800):768)*1024*1024;assert.equal(p.io.cpu_admission.limit_bytes,limit,'declared mode-sized CPU cache');assert(p.io.cache_cpu_bytes_including_temporary<=limit,'inclusive R2 CPU admission bound');}
  if(p.aggregate_owner_record_reservation_bytes!==null)assert(p.aggregate_owner_record_reservation_bytes<=recordLimit,'actual aggregate declared record reservation');
  if(full){assert.equal(p.shape_reservation_limit_bytes,(native?192:sixTile?125:109)*1024*1024+supplementary,'measured R2 Scene shape partition');if(p.reservation_bytes)assert.equal(p.reservation_bytes,(native?192+records:sixTile?144:128)*1024*1024+supplementary,'actual prepaid R2 Scene credit');}
  if(ready)assert(p.ready&&p.r2_ready&&!p.r2_consumer_wait&&!p.r2_unsupported_trunk,'actual R2 capture readiness');
  if(p.r2?.active){const r=p.r2,e=r.local_envelope,sparse=e?.sparse_contacts===true;assert.equal(e?.scope,sparse?'city_car_union_sparse_contacts_full_scheduled_rail_reserved_services':full?'local_road_police_inspector_full_scheduled_rail_reserved_services':'local_road_police_inspector');
    // Four genuine kinematic rail pieces have separate slots/footprints;
    // The measured Fire profile adds32 lifetime-only driver places. Host tables retain only actual
    // car/car receipts; people and rail keep their separate consumers.
    const railParts=4+(full?1326:0),airParts=e.player_air_query_slots??0;if(airParts)assert.equal(airParts,1024);
    assert.deepEqual([e.road_peers,e.chase_peers,e.people,e.actors,e.car_bodies,e.pair_records,e.host_record_bytes,e.footprint_inputs],sparse?[1024,16,97,1122,1026,1653,128,2489+airParts+(cache49?(p.scene?.prop_limit===160?160:128)-32:0)]:full?(e.fire_driver_places===32?[32,16,97,154,58,1653,128,1521]:e.tram_circulation_places===8?[32,16,65,122,58,1653,128,1489]:[32,16,57,114,58,1653,128,1481]):[32,16,17,66,50,1225,128,32+5+66+railParts]);
    if(full&&e.tram_circulation_places!==undefined){assert.equal(e.ordinary_civilian_places,8);assert.equal(e.tram_circulation_places,8);assert.equal(e.civilian_people,e.fire_driver_places===32?48:16);if(e.fire_driver_places!==undefined)assert.equal(e.fire_driver_places,32);}
    if(full){assert.deepEqual(e.reserved_medical,[4,16]);assert.deepEqual(e.reserved_fire,[4,24]);assert.equal(e.scheduled_tram_parts,1326);}
    if(sparse){assert.equal(e.solver_records,32768);const a=r.sparse_contact_admission;if(a){assert(a.solver<=32768&&a.host<=1653||!p.r2_ready,"sparse contact overflow was not held before solve");}}else assert.equal(e.pair_records,e.car_bodies*(e.car_bodies-1)/2);
    assert.equal(e.global_city_union,'required_open');assert.equal(r.proxy_slots,e.actors+railParts+airParts);assert(r.known_record_capacity_bytes<engineLimit);assert.equal(r.primitive_shape_capacity_bytes,(e.actors+railParts+airParts+2)*128);assert(p.scene.owned_bytes<engineLimit);
    if(s.police?.body_presence)assert.equal(r.original_present,s.police.body_presence.original,'Source retirement and real chassis disagree');}
  return s;
}
export function localR2Evidence(s){const p=s.physics;return p?.r2_requested?{epoch:p.epoch,ready:p.ready,r2_ready:p.r2_ready,steps:p.scene?.steps,anchor:p.actor_anchor,original_present:p.r2?.original_present,held_source_prefix:p.held_source_prefix,external_people:p.r2_external_people,local_envelope:p.r2?.local_envelope,memory_profile:p.memory_profile,cache_cpu_limit_bytes:p.io?.cpu_admission?.limit_bytes,shape_limit_bytes:p.shape_reservation_limit_bytes,scene_reservation_bytes:p.reservation_bytes,known_record_capacity_bytes:p.r2?.known_record_capacity_bytes,aggregate_owner_record_reservation_bytes:p.aggregate_owner_record_reservation_bytes,scene_owned_bytes:p.scene?.owned_bytes,shape_bytes:p.scene?.shape_reservation_bytes,consumer_wait:p.r2_consumer_wait}:null;}

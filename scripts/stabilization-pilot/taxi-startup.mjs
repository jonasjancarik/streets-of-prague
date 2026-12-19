// Offline only. Compare the R1190 and R1192 owner snapshots in capture order. No replay authorization.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,win32} from 'node:path';
import {createHash} from 'node:crypto';
import {isDeepStrictEqual as same} from 'node:util';

const phases=['start','chosen','setup','bench-ready','boundary','common-ready','trial/0-initial'];
const count=x=>Number.isSafeInteger(x)&&x>=0;
const key=tile=>tile.join(',');
function index(rows) {
  assert(Array.isArray(rows)&&rows.length>0,'missing tile rows');
  const byTile=new Map(), byGeneration=new Map();
  for(const row of rows) {
    const {tile,generation}=row??{};
    assert(Array.isArray(tile)&&tile.length===2&&tile.every(Number.isSafeInteger)&&
      count(generation)&&generation>0,'malformed tile generation');
    assert(!byTile.has(key(tile)),'duplicate tile');
    assert(!byGeneration.has(generation),'duplicate generation');
    byTile.set(key(tile),generation);
    byGeneration.set(generation,tile);
  }
  return {byTile,byGeneration};
}

export function tileChanges(control,replay) {
  const a=index(control), b=index(replay);
  const missing=control.filter(r=>!b.byTile.has(key(r.tile)));
  const extra=replay.filter(r=>!a.byTile.has(key(r.tile)));
  const changes=[];
  for(const generation of new Set([...a.byGeneration.keys(),...b.byGeneration.keys()])) {
    const left=a.byGeneration.get(generation)??null,right=b.byGeneration.get(generation)??null;
    if(!same(left,right)) changes.push({generation,control:left,replay:right});
  }
  const rowOrderChanged=!same([...a.byTile.keys()],[...b.byTile.keys()]);
  const kind=missing.length||extra.length?'coverage-change':
    changes.some(c=>!c.control||!c.replay)?'generation-set-change':
    changes.length?'generation-permutation':rowOrderChanged?'row-permutation':'identical';
  return {kind,missing,extra,changes,rowOrderChanged};
}

function observe(s,phase) {
  const capture=phase==='start'||phase==='setup',gate=!capture&&phase!=='chosen';
  const n=s.navigation,p=s.physics,m=s.streaming,u=p.io.upgrade,t=s.trams.time;
  const body=s.detailed_avatar.body;
  assert(typeof body==='string'&&body.length&&t.world_steps===0&&t.real_frames===0,'invalid startup frame');
  const counts={wanted:m.wanted,collision:m.collision_ready,coarse:m.coarse_ready,fine:m.fine_ready,
    requiredMissing:m.required_missing,pendingJobs:m.pending_jobs,failed:m.failed};
  const reservations=Object.fromEntries(['conversion_pin','cook_construction_reservation',
    'prior_scene_reservation','source_pin'].map(k=>[k,p['pending_'+k+'_bytes']]));
  assert([...Object.values(counts),...Object.values(reservations)].every(count),'missing streaming evidence');
  assert(typeof p.preparing==='boolean'&&typeof u.preparing==='boolean'&&
    (u.pending===null||u.pending?.old&&u.pending?.next)&&
    (u.wait===null||typeof u.wait==='string'),'missing upgrade evidence');
  const work={preparing:p.preparing,upgradePreparing:u.preparing,wait:u.wait,reservations,
    replacement:u.pending===null?null:{old:u.pending.old,next:u.pending.next,uploaded:u.pending.uploaded}};
  if(u.pending) {
    index([u.pending.old]);index([u.pending.next]);
    assert(count(u.pending.uploaded),'missing upload evidence');
  }
  if(!capture||n!=null) {
    assert(Array.isArray(n?.tiles)&&n.ready_tiles===n.tiles.length&&count(n.pending_tiles)&&
      count(n.revision)&&count(n.failed_tiles),'missing navigation evidence');
    Object.assign(work,{navigationPending:n.pending_tiles,navigationFailed:n.failed_tiles,revision:n.revision});
  }
  if(gate) {
    const r=s.replay_startup;
    assert(count(r?.published)&&count(r.target)&&r.target>0&&typeof r.workers_busy==='boolean'&&
      typeof r.ready==='boolean','missing publication evidence');
    work.publication=r;
  }
  const pending=!!(counts.pendingJobs||counts.requiredMissing||work.navigationPending||
    work.preparing||work.upgradePreparing||work.wait||work.replacement||
    Object.values(reservations).some(Boolean)||(gate&&(!work.publication.ready||work.publication.workers_busy||
      work.publication.published!==work.publication.target)));
  return {body,counts,work,pending,worldSteps:t.world_steps,realFrames:t.real_frames};
}

const sha=data=>createHash('sha256').update(data).digest('hex');
const preference='kv-636861726163746572.json';
const character='female-adult-08';
const synchronized=['boundary','common-ready','trial/0-initial'];

// Only the isolated R1192 fixed Ultra profile starts with a recorded preference
// instead of choosing a body. Never use the receipt's own paths to open files.
function preferenceEvidence(dir,read) {
  const load=n=>read(join(dir,n+'.json'));
  const m=load('trial/manifest'),record=load('initial-preference');
  assert(m.pilot==='taxi'&&m.level==='L2'&&m.isolatedProfile===true&&
    m.profile==='isolated only character preference female-adult-08 R1191A recorded picker, no saves'&&
    m.environment.endsWith(', graphics=ultra'),'not a verified character-only Ultra profile');
  assert.deepEqual(load('measurement').initialFiles,[preference],'unexpected initial profile files');
  const file=join(dir,'profile',preference);
  assert(win32.normalize(record.prior).endsWith(win32.join('r1191a-playable-batch',
    'platcharcontrol-1797633186595','profile',preference))&&
    win32.normalize(record.dest).endsWith(win32.sep+win32.join(win32.basename(dir),'profile',preference)),
    'inconsistent preference provenance');
  const body=readFileSync(file);
  assert(body.toString('utf8')===character&&record.sha===sha(body),'invalid preference bytes or digest');
  return record.sha;
}

function verifyCharacter(s) {
  const c=s.start_screen.character;
  assert(c.applies===true&&c.settled===true&&c.error===null&&c.preparing===null&&c.installing===null&&
    [s.detailed_avatar.body,c.chosen,c.dressed,c.prepared_body,c.wanted].every(v=>v===character)&&
    s.settings.graphics.stored.choice==='ultra','contradictory character or fixed mode');
}

export function accounting(s) {
  const p=s.physics,io=p.io,a=io.cpu_admission,stream=s.streaming;
  const bytes={cache:io.cache_cpu_bytes_including_temporary,chargedCPU:a.charged_now[0],
    chargedGPU:a.charged_now[1],headroom:a.headroom_bytes,limit:a.limit_bytes,
    retained_cooks:p.retained_cooks,retained_cook_bytes:p.retained_cook_bytes,
    reservation:p.reservation_bytes,shape:p.scene.shape_reservation_bytes,metadata:a.metadata_reserved_bytes,
    captured:io.captured_worker_reservation_bytes,direct:io.direct_cook_worker_reservation_bytes,
    idle:io.idle_cook_reservation_bytes,optional:io.optional_source_worker_reservation_bytes};
  assert(Object.values(bytes).every(count)&&[stream.cpu_bytes,stream.gpu_bytes,stream.external_gpu_bytes,
    stream.stale_results].every(count)&&bytes.cache===stream.cpu_bytes&&bytes.chargedCPU===stream.cpu_bytes&&
    bytes.limit-bytes.headroom===bytes.chargedCPU,'missing or contradictory streaming accounting');
  return bytes;
}

function changes(a,b) {
  return Object.fromEntries([...new Set([...Object.keys(a),...Object.keys(b)])]
    .filter(k=>!same(a[k],b[k])).map(k=>[k,{control:a[k],replay:b[k]}]));
}

export function diagnoseStartup(control,replay,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const observations=[],gaps=[];
  const profiles=[control,replay].map((dir,i)=>{
    try {
      const chosen=read(join(dir,'chosen.json'));
      assert(chosen,'empty picker evidence');
      return {chosen};
    }
    catch(error) {
      try {
        if(error.code!=='ENOENT') throw error;
        return {preference:preferenceEvidence(dir,read)};
      } catch(reason) {
        gaps.push({phase:'chosen',side:i?'replay':'control',reason:reason.message});
        return {};
      }
    }
  });
  const preferenceOnly=profiles.every(v=>v.preference);
  if(Boolean(profiles[0].preference)!==Boolean(profiles[1].preference))
    gaps.push({phase:'chosen',reason:'different character selection protocols'});
  for(const phase of phases) {
    if(phase==='chosen'&&!profiles.every(v=>v.chosen)) {
      continue;
    }
    const pair=[control,replay].map((dir,i)=>{
      try {
        const s=phase==='chosen'?profiles[i].chosen:read(join(dir,phase+'.json'));
        if(profiles[i].preference) verifyCharacter(s);
        const view=observe(s,phase);
        if(phase==='trial/0-initial'&&(view.pending||view.counts.failed||view.work.navigationFailed))
          gaps.push({phase,side:i?'replay':'control',reason:'unsettled initial snapshot'});
        if(s.navigation!=null) index(s.navigation.tiles);
        if(preferenceOnly&&synchronized.includes(phase)) {
          view.streaming=s.streaming;
          view.accounting=accounting(s);
          view.streamingDigest=sha(JSON.stringify(s.streaming));
          if(phase==='trial/0-initial') {
            const mark=read(join(dir,'trial','result.json')).marks[0];
            assert(mark.name==='initial'&&mark.groups.streaming===view.streamingDigest,'initial streaming digest mismatch');
          }
        }
        return {view,rows:s.navigation?.tiles};
      } catch(error) {
        gaps.push({phase,side:i?'replay':'control',reason:error.message});
        return null;
      }
    });
    const [a,b]=pair;
    if(!a||!b) continue;
    if(Boolean(a.rows)!==Boolean(b.rows)) gaps.push({phase,reason:'one-sided navigation'});
    const tiles=a.rows&&b.rows?tileChanges(a.rows,b.rows):null;
    observations.push({phase,control:a.view,replay:b.view,tiles,
      ...(a.view.streaming?{streamingChanges:changes(a.view.streaming,b.view.streaming),
        accountingChanges:changes(a.view.accounting,b.view.accounting)}:{}),
      differs:!same(a.view,b.view)||(tiles!==null&&tiles.kind!=='identical')});
  }
  return {diagnosticOnly:true,scheduling:'unobserved between snapshots, no assignment or worker order',
    preferenceOnly,firstSynchronizedDifference:observations.find(o=>synchronized.includes(o.phase)&&o.differs)?.phase??null,
    gaps,firstObservedDifference:observations.find(o=>o.differs)?.phase??null,
    firstTileDifference:observations.find(o=>o.tiles&&o.tiles.kind!=='identical')?.phase??null,
    noTileMap:observations.filter(o=>!o.tiles).map(o=>o.phase),observations};
}

if(import.meta.main) {
  assert.equal(process.argv.length,4,'usage: node taxi-startup.mjs control-directory replay-directory');
  const report=diagnoseStartup(...process.argv.slice(2));
  console.log(JSON.stringify(report,null,2));
  if(report.gaps.length||report.firstObservedDifference) process.exitCode=1;
}

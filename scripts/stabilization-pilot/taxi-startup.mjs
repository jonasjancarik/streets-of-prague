// Offline only. Compare the R1190 owner snapshots in capture order. No replay authorization.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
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

export function diagnoseStartup(control,replay,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const observations=[],gaps=[];
  for(const phase of phases) {
    const pair=[control,replay].map((dir,i)=>{
      try {
        const s=read(join(dir,phase+'.json'));
        const view=observe(s,phase);
        if(phase==='trial/0-initial'&&(view.pending||view.counts.failed||view.work.navigationFailed))
          gaps.push({phase,side:i?'replay':'control',reason:'unsettled initial snapshot'});
        if(s.navigation!=null) index(s.navigation.tiles);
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
      differs:!same(a.view,b.view)||(tiles!==null&&tiles.kind!=='identical')});
  }
  return {diagnosticOnly:true,scheduling:'unobserved between snapshots, no assignment or worker order',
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

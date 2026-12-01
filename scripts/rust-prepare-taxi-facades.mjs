// Bounded offline Source preparation from a completed real Taxi receipt.
// Launches only the existing CPU exporter, never a game/browser/GPU.
import assert from 'node:assert/strict';
import {readFileSync,statSync,existsSync,mkdirSync,writeFileSync,copyFileSync,constants} from 'node:fs';
import {resolve,join,sep} from 'node:path';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {pathToFileURL} from 'node:url';
import {authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
const root=resolve(import.meta.dirname,'..'),sha=b=>createHash('sha256').update(b).digest('hex');
const read=(path,max)=>{const s=statSync(path);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${path}`);return readFileSync(path);};
const finite=p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite);
export function selectSites(receipt,index){
  assert(receipt.passed&&receipt.vehicle==='taxi'&&receipt.taxi_offer_checkpoint?.full_fare_completed,'actual completed Taxi receipt required');
  assert.equal(receipt.data_area,index.area);assert.equal(index.area,'praha','first bounded route scope is actual Praha');
  const e=receipt.taxi_offer_checkpoint,start=receipt.initial_local,pickup=e.boundaries.pickup.point,dropoff=e.boundaries.dropoff.point;
  assert([start,pickup,dropoff].every(finite));
  const tile=p=>p.map((v,k)=>Math.floor((v+index.origin[k])/index.tile)),key=t=>t.join('_'),has=t=>index.tiles.some(v=>v[0]===t[0]&&v[1]===t[1]);
  const startTile=tile(start),end=tile(dropoff),west=end[0]*index.tile-index.origin[0],south=end[1]*index.tile-index.origin[1];
  const adjacent=[{tile:[end[0]-1,end[1]],distance:dropoff[0]-west},{tile:[end[0]+1,end[1]],distance:west+index.tile-dropoff[0]},
    {tile:[end[0],end[1]-1],distance:dropoff[1]-south},{tile:[end[0],end[1]+1],distance:south+index.tile-dropoff[1]}]
    .filter(a=>has(a.tile)&&a.distance<84).sort((a,b)=>a.distance-b.distance);
  const candidates=[{tile:tile(pickup),point:pickup,role:'actual-pickup-body',place:e.plan.from.name},{tile:end,point:dropoff,role:'actual-dropoff-body',place:e.plan.to.name}];
  const additions=[];
  for(const s of candidates){assert(has(s.tile),'actual route site outside map');if(key(s.tile)===key(startTile)||additions.some(v=>key(v.tile)===key(s.tile)))continue;additions.push(s);}
  assert(additions.length>0&&additions.length<=2);
  const neighbors=adjacent.filter(a=>key(a.tile)!==key(startTile)&&!additions.some(v=>key(v.tile)===key(a.tile)))
    .map(a=>({tile:a.tile,point:dropoff,role:'bounded-dropoff-neighbor-probe',boundary_distance:a.distance}));
  return {start:{tile:startTile,point:start,role:'preserved-qualified-start'},additions,neighbors};
}
export async function main(){
  const args=process.argv.slice(2),option=k=>args.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);
  assert(args.every(a=>a==='--plan-only'||/^--(?:receipt|data|base-cache|out)=/.test(a)),'use explicit --receipt/--data/--base-cache/--out=PATH');
  assert(option('receipt')&&option('base-cache'),'actual --receipt=DIR and qualified --base-cache=DIR required');
  const receiptDir=resolve(root,option('receipt')),data=resolve(root,option('data')??'public/data/praha_now'),base=resolve(root,option('base-cache'));
  const indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw),raw=read(join(receiptDir,'result.json'),16*1024*1024),receipt=JSON.parse(raw);
  assert.equal(receipt.index_sha256,sha(indexRaw),'actual receipt/map index changed');
  const sites=selectSites(receipt,index),initial=authenticateInitialFacadeCache({directory:base,data,indexRaw,point:sites.start.point});
  const directions=[];
  for(const d of receipt.taxi_directions??[]){
    if(!d.stored)continue;
    assert(/^taxi-directions-\d+\.json$/.test(d.file)&&directions.length<8,'bounded recorded directions files');
    const bytes=read(join(receiptDir,d.file),2*1024*1024);assert.equal(sha(bytes),d.sha256);
    const way=JSON.parse(bytes);assert(way.reached&&way.points?.every(finite),'actual source route geometry required');
    directions.push({file:d.file,sha256:d.sha256,bytes:bytes.length,from:way.from,goal:way.goal,points:way.points.length});
  }
  assert(directions.length>0,'actual stored source directions absent');
  const scope={version:1,profile:'actual-completed-Praha-Taxi-facade-sites',data_area:index.area,data_built:index.built,index_sha256:sha(indexRaw),
    receipt:{directory:receiptDir,result_sha256:sha(raw),binary_sha256:receipt.binary_sha256,source_plan:receipt.taxi_offer_checkpoint.plan},
    directions,sites,node:process.versions,tool_hashes:Object.fromEntries(['scripts/rust-prepare-taxi-facades.mjs','scripts/rust-prepare-facade-route.mjs','scripts/rust-facade-source-tin.mjs'].map(p=>[p,sha(read(join(root,p),1024*1024))])),
    limits:{added_tiles:3,total_tiles:4,neighbor_probes:4,per_tile_payload_bytes:15.875*1024*1024,per_tile_encoded_bytes:16*1024*1024,per_tile_groups:24,reach:84},
    note:'Stored full directions cover pickup; actual delivery/dropoff witnesses select endpoint sites. No reconstructed delivery polyline.'};
  if(args.includes('--plan-only')){console.log(JSON.stringify(scope,null,2));return;}
  assert(option('out'),'fresh --out=DIR required');const out=resolve(root,option('out')),allowed=resolve(root,'.codex-attachments')+sep;
  assert(out.startsWith(allowed)&&!existsSync(out),'output must be a fresh local .codex-attachments directory; preserve previous caches');
  mkdirSync(join(out,'tiles'),{recursive:true});
  const manifest={...scope,complete:false,files:[],attempts:[]};
  try{
    const startFile=initial.file;copyFileSync(join(base,startFile),join(out,startFile),constants.COPYFILE_EXCL);
    assert.equal(sha(read(join(out,startFile),64*1024*1024)),initial.sha256,'qualified initial cache changed during copy');
    manifest.files.push({...initial,preserved:true});
    let neighborAccepted=false;
    for(const site of [...sites.additions,...sites.neighbors]){
      if(site.role==='bounded-dropoff-neighbor-probe'&&neighborAccepted)break;
      const attempt=join(out,'attempts',site.tile.join('_'));
      const args=[join(root,'scripts/rust-prepare-facade-route.mjs'),'--data',data,'--out',attempt,'--tile',site.tile.join('_'),
        '--point='+site.point.join(','),'--reach','84','--budget-mib','15.875','--groups','24'];
      const child=spawnSync(process.execPath,args,{cwd:root,windowsHide:true,encoding:'utf8',timeout:120000,maxBuffer:1024*1024});
      assert(!child.error&&child.status===0,`actual Source exporter failed: ${child.error??child.stderr}`);
      const summary=JSON.parse(child.stdout.trim().split('\n').at(-1));assert.equal(summary.tile,site.tile.join('_'));
      const file=`tiles/${site.tile.join('_')}.facades.bin`,produced=read(join(attempt,file),64*1024*1024);
      const probe={selection:site,file:`attempts/${site.tile.join('_')}/${file}`,bytes:produced.length,sha256:sha(produced),groups:summary.groups};
      manifest.attempts.push(probe);
      if(summary.groups===0){assert.equal(site.role,'bounded-dropoff-neighbor-probe','actual required stop has no complete source wall groups');probe.accepted=false;probe.reason='zero complete source groups under this reach/budget/group policy; coarse retained';continue;}
      // Identity lookup only: the center selects this explicit cache tile. The
      // exporter receives only the actual recorded car point, including for the
      // adjoining facade tile across the street. No geometry uses this center.
      const meta=JSON.parse(read(join(data,`tiles/${site.tile.join('_')}.json`),4*1024*1024));
      const inside=[(meta.box[0]+meta.box[2])/2,(meta.box[1]+meta.box[3])/2];
      const actual=authenticateInitialFacadeCache({directory:attempt,data,indexRaw,point:inside});
      assert.equal(actual.tile,site.tile.join('_'));assert(actual.bytes<=16*1024*1024,'encoded tile exceeds bounded integration budget');
      copyFileSync(join(attempt,file),join(out,file),constants.COPYFILE_EXCL);probe.accepted=true;
      manifest.files.push({...actual,directory:out,source_attempt:probe.file,selection:site,preserved:false});
      if(site.role==='bounded-dropoff-neighbor-probe')neighborAccepted=true;
      console.log(JSON.stringify({tile:actual.tile,bytes:actual.bytes,groups:actual.groups,sha256:actual.sha256}));
    }
    assert(manifest.files.length<=4);manifest.complete=true;manifest.total_cache_bytes=manifest.files.reduce((n,f)=>n+f.bytes,0);
    writeFileSync(join(out,'route-manifest.json'),JSON.stringify(manifest,null,2),{flag:'wx'});
  }catch(e){manifest.error=String(e);writeFileSync(join(out,'route-manifest.failed.json'),JSON.stringify(manifest,null,2),{flag:'wx'});throw e;}
  console.log(JSON.stringify({complete:true,directory:out,files:manifest.files.map(f=>f.tile),bytes:manifest.total_cache_bytes}));
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main();

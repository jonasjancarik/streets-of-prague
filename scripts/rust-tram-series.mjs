// Compare independent line 9 workings, including the ones that failed.
// Usage: node scripts/rust-tram-series.mjs FIRST_RUN LAST_RUN
import {existsSync, readFileSync, readdirSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';

const root=fileURLToPath(new URL('../docs/evidence/tram-duty/',import.meta.url));

// Read the same files that supply the inputs to this Node process
// before it queues for the game. A later checkout must not relabel a run.
export function pilotDigest(){
  const hash=createHash('sha256');
  for(const name of ['tram-duty','tram-pilot-drive','tram-lookout','tram-line9',
    'tram-clearance','tram-passenger-check','tram-play','tram-run','fixed-steps','ui-pointer-check']){
    const source=readFileSync(new URL('./rust-'+name+'.mjs',import.meta.url));
    hash.update(name+'\0'+source.length+'\0').update(source);
  }
  return hash.digest('hex');
}

export function summary(id,result,events=[]){
  const stops=events.filter(e=>e.kind==='service');
  const end=events.at(-1),last=stops.at(-1);
  const {traffic_holds:h,binary_sha256:binary,pilot_sha256:pilot,lines_sha256:lines,bank}=result;
  const direction=result.direction??({to_repy:'back',to_spojovaci:'out'})[result.departure?.direction];
  const night=result.wetNight??(result.daylight==null?undefined:!result.daylight);
  const minute=result.departure?.minute??(night==null?undefined:night?1350:result.afternoon?990:485);
  // The desk still shows the previous departure when the doors close
  // at the terminus. Only the actual trip records terminal arrival.
  const terminal=direction==='back'?75:direction==='out'?37:null;
  const arrival_s=result.calls?.at(-1)?.arrival_s ??
    (result.incomplete && terminal!=null && last?.halt===terminal ? last.arrival_s : undefined);
  const served=result.served??last?.duty?.served;
  const missed=result.missed??last?.duty?.missed;
  const incidents=result.incidents??(events.length?events.filter(e=>e.kind==='notice').length:undefined);
  const overspeed_s=result.overspeed_s??end?.overspeed??last?.duty?.overspeed_s;
  // Some passengers board while others are still leaving. The vehicle
  // records the maximum during the exchange. Older and interrupted
  // runs may only have counts at the ends of stops.
  const peak=Math.max(result.meters?.peak??0,...(result.calls??stops).map(c=>c.aboard??c.load?.aboard??0));
  // A faultless player can still have needed dispatch. Only explicit
  // zeroes qualify a run. Historic logs retain their measured timings.
  const {reports,tows,waiting_s:excused_s}=result.assistance??{};
  const ok=!result.incomplete && result.phase==='complete' && result.line===9 &&
    !result.dispatch_drill && reports===0 && tows===0 && excused_s===0 &&
    result.auto_unchanged===true && served===38 && missed===0 && incidents===0 && overspeed_s===0 &&
    result.calls?.length===38 && result.calls.every((c,i)=>c.halt===i+(direction==='back'?38:0) && c.served && !c.missed) &&
    Number.isInteger(arrival_s) && arrival_s===result.last_delta_s &&
    Number.isFinite(h?.total_s) && Number.isFinite(h.longest_s) && h.total_s>=h.longest_s && h.longest_s>=0;
  return {id,binary,pilot,lines,bank,direction,minute,night,served,missed,incidents,overspeed_s,peak,
    arrival_s,held_s:h?.total_s,longest_s:h?.longest_s,before:h?.before,reports,tows,excused_s,ok};
}

export function passed(rows){
  const first=rows[0];
  return rows.length>=6 && new Set(rows.map(r=>r.id)).size===rows.length &&
    !!first.binary && !!first.pilot && !!first.bank && !!first.lines &&
    rows.every(r=>r.ok && typeof r.night==='boolean' && r.binary===first.binary && r.pilot===first.pilot &&
      r.bank===first.bank && r.lines===first.lines &&
      ['out','back'].includes(r.direction)) &&
    ['out','back'].every(d=>{
      const runs=rows.filter(r=>r.direction===d);
      return runs.length>=3 && runs.some(r=>r.night) && runs.some(r=>!r.night);
    });
}

function read(id){
  const path=join(root,id);
  const json=name=>JSON.parse(readFileSync(join(path,name),'utf8'));
  if(existsSync(join(path,'duty.json')))return summary(id,json('duty.json'));
  const pilot=join(path,'pilot.jsonl');
  const events=existsSync(pilot)?readFileSync(pilot,'utf8').trim().split('\n').filter(Boolean).flatMap(line=>{
    try{return [JSON.parse(line)];}catch{return [];}
  }):[];
  return summary(id,existsSync(join(path,'incomplete.json'))?json('incomplete.json'):{incomplete:true},events);
}

if(import.meta.main){
  const [first,last]=process.argv.slice(2);
  const names=readdirSync(root).filter(n=>/^\d+-\d+$/.test(n)).sort();
  if(!names.includes(first)||!names.includes(last)||first>last)
    throw Error('Expected the first and last run IDs from docs/evidence/tram-duty');
  // Do not silently drop a failed start or an unfinished working.
  const rows=names.slice(names.indexOf(first),names.indexOf(last)+1).map(read);
  console.table(rows.map(({binary,pilot,lines,bank,...r})=>({
    ...r,build:binary?.slice(0,12),driver:pilot?.slice(0,12),
  })));
  if(!passed(rows))process.exitCode=1;
}

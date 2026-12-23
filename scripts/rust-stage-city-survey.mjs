// Recompute the native survey for a complete existing map without modifying
// the delivered tree. Keep the original lattice, TIN, structures and road-fit
// together. This does not acquire or substitute newer geographical sources.
import { readFileSync, writeFileSync, mkdirSync, readdirSync, statfsSync, copyFileSync, constants, statSync, existsSync } from 'node:fs';
import { join, relative, resolve, isAbsolute } from 'node:path';
import { createHash } from 'node:crypto';
import { Zones, technicalParking } from '../src/parking.ts';

const digest = data => createHash('sha256').update(data).digest('hex');
const inside = (a,b) => !isAbsolute(relative(a,b)) && !relative(a,b).startsWith('..');
function guard(dir) {
  const {bavail,bsize} = statfsSync(dir);
  if (bavail*bsize < 26*2**30) throw Error('Survey stopped before the 25 GiB reserve');
}
// part [n, of]: only that share of the tiles, for several processes side by side. The
// run without it then checks every tile, makes any that are left and publishes the map.
export async function stage(dir, target, survey, part) {
  const root=resolve(dir), out=resolve(target);
  if (inside(root,out)||inside(out,root)) throw Error('Select a separate map directory');
  const indexBytes=readFileSync(join(root,'index.json')), index=JSON.parse(indexBytes);
  if(!Array.isArray(index.tiles) || !index.tiles.length) throw Error('Expected an indexed city');
  const keys=new Set(index.tiles.map(([i,j])=>i+'_'+j));
  if(keys.size!==index.tiles.length) throw Error('Repeated map tile');
  const marker=out+'.native-survey-input';
  const identity=JSON.stringify({root,index:digest(indexBytes)});
  if(!existsSync(out)){
    if(existsSync(marker))throw Error('Survey receipt already exists');
    mkdirSync(out,{recursive:true});
    writeFileSync(marker,identity,{flag:'wx'});
  }else if(readFileSync(marker,'utf8')!==identity || existsSync(join(out,'index.json'))){
    throw Error('Use an unpublished output for the same source');
  }
  guard(out);
  const passages=[];
  let count=0, fitted=0, lanes=0, lots=0;
  let order=[...keys].sort();
  if(part)order=order.slice(Math.floor(order.length*(part[0]-1)/part[1]),Math.floor(order.length*part[0]/part[1]));
  for(const key of order){
    if(!/^-?\d+_-?\d+$/.test(key)) throw Error('Invalid map key');
    if(count%64===0)guard(out);
    const name=join('tiles',key+'.json'), path=join(out,name);
    const raw=readFileSync(join(root,name)), t=JSON.parse(raw);
    if(t.i+'_'+t.j!==key)throw Error('Mismatched tile '+key);
    if(t.passages?.length)passages.push(key);
    const drive=t.drive??[];
    if(!existsSync(path)){
      const input=structuredClone(drive);
      for(const e of input){delete e.sourceLane;delete e.sourceSplit;delete e.sourceLanes;}
      const {rows,...derived}=await survey(t.i,t.j,input).catch(e=>{throw Error('Survey '+key,{cause:e})});
      if(rows.length!==drive.length)throw Error('Lane count '+key);
      for(const [i,e] of drive.entries()){
        const row=rows[i];
        e.sourceLane=row.sourceLane;
        e.sourceSplit=row.split&&!('split' in e)?row.split:undefined;
        e.sourceLanes=row.lanes&&!e.lanes?row.lanes:undefined;
      }
      Object.assign(t,derived);
      delete t.technicalLots;
      if(t.sections?.some(s=>'bays' in s)){
        const zone={sections:t.sections,lots:t.lots,areas:{parking:t.areas?.parking??[]}};
        t.technicalLots=technicalParking(zone,new Zones(zone)).lots;
      }
      t.nativeSurveyInput=digest(raw);
      mkdirSync(join(out,'tiles'),{recursive:true});
      const data=Buffer.from(JSON.stringify(t));
      if(data.length>64*2**20)throw Error('Survey tile byte limit '+key);
      writeFileSync(path,data,{flag:'wx'});
    }
    const result=JSON.parse(readFileSync(path));
    if(result.nativeSurveyInput!==digest(raw)||!result.nativePaint)throw Error('Survey input changed '+key);
    fitted+=Number(!!result.nativeTerrain);
    lots+=result.technicalLots?.length??0;
    lanes+=result.drive?.filter(e=>e.sourceLane).length??0;
    if(++count%500===0)console.log({count,fitted,lanes,lots});
  }
  if(part){console.log({part,count,fitted,lanes,lots});return;}
  // Preserve all companions byte for byte except passage banks, whose
  // dependencies include raw JSON. Rebuild those from the finished map.
  let copied=0;
  function copy(sub){
    for(const entry of readdirSync(join(root,sub),{withFileTypes:true})){
      const name=join(sub,entry.name), path=join(out,name);
      if(entry.isSymbolicLink())throw Error('Unexpected survey link '+name);
      if(entry.isDirectory()){mkdirSync(path,{recursive:true});copy(name);continue;}
      if(!entry.isFile()||name==='index.json'||name.endsWith('.passages.json.gz')||name.endsWith('.passages.bin.gz'))continue;
      if(sub==='tiles' && keys.has(entry.name.slice(0,-5))&&entry.name.endsWith('.json'))continue;
      const source=join(root,name);
      if(++copied%128===0)guard(out);
      if(statSync(source).size>512*2**20)throw Error('Check companion size '+name);
      if(existsSync(path)){
        if(!readFileSync(path).equals(readFileSync(source)))throw Error('Companion changed '+name);
      }else copyFileSync(source,path,constants.COPYFILE_EXCL);
    }
  }
  copy('');
  guard(out);
  if(!indexBytes.equals(readFileSync(join(root,'index.json'))))throw Error('Map changed during assembly');
  writeFileSync(join(out,'index.json'),indexBytes,{flag:'wx'});
  console.log({count,fitted,lanes,lots,copied,passageTiles:passages.length});
  if(passages.length)console.log('Prepare passage banks with rust-prepare-passages.mjs --all using the staged directory for both --data and --out.');
}

// Source tiles.ts nearSurvey, shared by new map assembly and the pinned
// catalogue of older tiles. Neighbours inform clearances only.
import {clipLine} from '../src/map/geo.ts';
import {createHash} from 'node:crypto';
import {readFileSync,readdirSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
export function nearbyTrams(own,tiles){
  if(!own.trams.length)return [];
  const [a,b,c,d]=own.box,halo=[a-10,b-10,c+10,d+10];
  return tiles.flatMap(t=>t===own?[]:t.trams.flatMap(line=>clipLine(line,halo)));
}
if(process.argv[1] && pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  const root=resolve(import.meta.dirname,'..'),rows=new Map();
  for(const name of ['praha_now','ujezd_now']){
    const dir=join(root,'public/data',name,'tiles'),map=new Map();
    for(const f of readdirSync(dir).filter(s=>/^-?\d+_-?\d+\.json$/.test(s))){
      const bytes=readFileSync(join(dir,f));
      if(!bytes.includes('"tram"'))continue;
      const {rails,i,j,box}=JSON.parse(bytes);
      const trams=rails.filter(r=>r.kind==='tram').map(r=>r.pts);
      if(trams.length)map.set(i+'_'+j,{i,j,box,trams,key:createHash('sha256').update(bytes).digest('hex')});
    }
    for(const t of map.values()){
      const tiles=[];
      for(let di=-1;di<=1;di++)for(let dj=-1;dj<=1;dj++){
        const n=map.get((t.i+di)+'_'+(t.j+dj));
        if(n)tiles.push(n);
      }
      const paths=nearbyTrams(t,tiles);
      if(paths.length)rows.set(t.key,Buffer.from(JSON.stringify(paths)));
    }
  }
  const header=Buffer.alloc(4+rows.size*40),data=[header];
  header.writeUInt32LE(rows.size);
  let p=4,off=header.length;
  for(const key of [...rows.keys()].sort()){
    const b=rows.get(key);
    header.write(key,p,32,'hex');header.writeUInt32LE(off,p+32);header.writeUInt32LE(b.length,p+36);
    p+=40;off+=b.length;data.push(b);
  }
  const bank=Buffer.concat(data);
  writeFileSync(join(root,'rust/assets/tram-neighbours-e0af0444.bin'),bank);
  console.log(rows.size,bank.length,createHash('sha256').update(bank).digest('hex'));
}

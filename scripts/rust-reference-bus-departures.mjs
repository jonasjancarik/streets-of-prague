// Focused CPU source cases; no browser, network, movement or world-data writes.
// First generate the real bus assets from the pinned cached feed into the lane
// evidence directory; see docs/rust-native-departures.md.
import './offline-city.mjs';
import {readFileSync, writeFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {DriveGraph, Polyline} from '../src/network.ts';
import {parseBusLines, scheduledBuses, busTimetableShard, project} from '../src/buses.ts';
const root=resolve(import.meta.dirname,'..');
const data=resolve(process.argv[2]??join(root,'.codex-attachments/nearby-stop-data/centrum_now'));
const hash=b=>createHash('sha256').update(b).digest('hex');
const raw=readFileSync(join(data,'buses.json'));
const actual=JSON.parse(raw),selected=actual.lines.filter(l=>l.ref==='194');
const platforms=['U361Z4P','U361Z6P'];
const indices=[...new Set(platforms.map(busTimetableShard))];
const shards=indices.map(index=>{
  const raw=readFileSync(join(data,`bus-timetable-${index}.json`));
  const all=JSON.parse(raw);
  return {index,hash:hash(raw),raw:JSON.stringify(Object.fromEntries(platforms.filter(p=>busTimetableShard(p)===index).map(p=>[p,all[p]])))};
});
const routes={lines:selected,timetables:indices};
const cases=[];
for(const platform of platforms)for(const now of [0,43200,4*86400+86300,5*86400+120,6*86400+86399]){
  const departures=JSON.parse(shards.find(s=>s.index===busTimetableShard(platform)).raw);
  cases.push({platform,now,rows:scheduledBuses(departures,platform,now)});
}
const probe='P';const probeCalls={P:{'10':{weekday:[[90000,'Late','late']]},'2':{weekday:[[3600,'Earlier','early']]},X:{saturday:[[1,'Saturday','sat']]}}};
const focused=[0,86400+120,5*86400,6*86400+86399].map(now=>({raw:JSON.stringify(probeCalls),index:busTimetableShard(probe),platform:probe,now,rows:scheduledBuses(probeCalls,probe,now)}));
const source=readFileSync(join(root,'src/busstops.ts'),'utf8');
const ast=ts.createSourceFile('busstops.ts',source,ts.ScriptTarget.Latest,true);
const place=ast.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='BusStops').members.find(m=>m.name?.getText(ast)==='place').getText(ast);
const SourceStop=new Function('project',ts.transpileModule(`class SourceStop {${place}}\nreturn SourceStop`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)(project);
const tileBytes=readFileSync(join(root,'public/data/centrum_now/tiles/4_8.json'));
const drive=JSON.parse(tileBytes).drive,graph=new DriveGraph();graph.add(drive);
const target=parseBusLines(routes).flatMap(l=>l.stops.filter(s=>platforms.includes(s[2])).map(s=>({...l.path.at(s[0]),name:s[1],platform:s[2]})));
const placements=[];
for(const s of target)for(const mode of ['unloaded','road','pavement']){
  const current={x:s.x,y:s.y,ang:s.ang};
  const owner=new SourceStop();owner.slack=0;
  owner.o={edgesNear:()=>graph.edges,loaded:()=>mode!=='unloaded',onRoad:()=>mode==='road',solid:()=>false};
  const placed=owner.place(current);
  placements.push({stop:s,mode,placed,position:[current.x,current.y]});
}
const fixture={source:'Actual scheduledBuses/busTimetableShard; actual BusStops.place against actual centrum4_8 DriveGraph with explicitly injected ground cases. No live ETA/ground equivalence claim.',
  hashes:{'src/buses.ts':hash(readFileSync(join(root,'src/buses.ts'))),'src/busstops.ts':hash(source),'centrum/4_8.json':hash(tileBytes),buses:hash(raw)},
  routes,shards,cases,focused,drive,placements,target};
writeFileSync(join(root,'rust/tests/fixtures/bus-departures.json'),JSON.stringify(fixture));
console.log(`Exported ${cases.length+focused.length} focused schedules and ${placements.length} source placement cases; actual target ${JSON.stringify(target)}`);

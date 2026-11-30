// Real streamed graph lifetimes and separate navigation readiness, no JS movement.
import './offline-city.mjs';
import {network as N} from './offline-city.mjs';
import {project} from '../src/assist.ts';
import {spawn} from 'node:child_process';
import {createServer} from 'node:http';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import ts from 'typescript';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage6/navigation-smoke');mkdirSync(out,{recursive:true});
const index=JSON.parse(readFileSync(join(root,'public/data/ujezd_now/index.json'))),available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));
const tilesSource=readFileSync(join(root,'src/tiles.ts'),'utf8'),ast=ts.createSourceFile('tiles.ts',tilesSource,ts.ScriptTarget.Latest,true);
const method=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld')?.members.find(n=>n.name?.getText(ast)==='around');assert(method);
const Around=new Function(ts.transpileModule(`class Around {${method.getText(ast)}};return Around;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
const around=new Around();Object.assign(around,{T:index.tile,ox:index.origin[0],oy:index.origin[1],has:(i,j)=>available.has(`${i}_${j}`)});
const slot=await checkIn('game','Rust streamed navigation readiness and source graphs');await slot.take();
let fault=true,log='',exited=false;const states=[],requests=[],sourceFailure=process.argv.includes('--source-failure');
const server=createServer((req,res)=>{
 const path=new URL(req.url,'http://localhost').pathname;
 if(path==='/landmarks.json'){res.writeHead(sourceFailure?503:404).end();return;}
 if(!/^\/(index\.json|tiles\/\d+_\d+\.(json|height\.bin\.gz|levels\.bin\.gz|ipr\.bin\.gz))$/.test(path)){res.writeHead(404).end();return;}
 try{let bytes=readFileSync(join(root,'public/data/ujezd_now',path.slice(1)));if(fault&&path==='/tiles/2_1.json'){const t=JSON.parse(bytes);delete t.drive[0].u;bytes=Buffer.from(JSON.stringify(t));}requests.push(path);res.end(bytes);}catch{res.writeHead(404).end();}
});await new Promise(r=>server.listen(0,'127.0.0.1',r));
const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
const child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',`http://127.0.0.1:${server.address().port}`,'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),timeout=setTimeout(()=>child.kill(),120000),command=v=>send(v,port);
async function until(predicate){const deadline=Date.now()+45000;while(Date.now()<deadline){if(exited)throw Error(log);let s;try{s=await command({op:'status'});}catch{}if(s?.streaming){assert(s.streaming.wanted<=49);assert(s.navigation.budget.bytes<=128*1024*1024);if(predicate(s)){states.push(s);return s;}}await sleep(50);}throw Error('navigation convergence timeout');}
const settled=s=>s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.navigation.pending_tiles;
function sourceCounts(s){
 const drive=new N.DriveGraph(),walk=new N.WalkGraph();
 for(const {tile:[i,j]} of s.navigation.tiles){const t=JSON.parse(readFileSync(join(root,`public/data/ujezd_now/tiles/${i}_${j}.json`)));drive.add(t.drive??[]);walk.add(t.walk??[]);}
 assert.equal(s.navigation.drive_edges,drive.edges.length,'actual source DriveGraph edge count');assert.equal(s.navigation.walk_edges,walk.edges.length,'actual source WalkGraph edge count');
}
async function sourceNear(s,x,y,radius){
 const drive=new N.DriveGraph(),walk=new N.WalkGraph(),by=new Map();
 for(const {tile:[i,j]} of s.navigation.tiles){const t=JSON.parse(readFileSync(join(root,`public/data/ujezd_now/tiles/${i}_${j}.json`)));by.set(`${i}_${j}`,{drive:drive.add(t.drive??[]),walk:walk.add(t.walk??[])});}
 const keys=around.around(x,y,radius),actual=await command({op:'navigation',x,y,radius});
 const missing=keys.find(k=>!by.has(k));
 if(missing){assert(!actual.ready);assert.deepEqual(actual.missing_tile,missing.split('_').map(Number));return;}
 assert(actual.ready);assert.deepEqual(actual.tiles,keys.map(k=>k.split('_').map(Number)));
 for(const kind of ['drive','walk'])assert.deepEqual(actual[kind],keys.flatMap(k=>by.get(k)[kind].map(e=>e.id)),`source ordered ${kind}`);
}
async function sourceFooting(s){
 assert.equal(s.tile_sound.context_known,!sourceFailure);
 assert.equal(s.tile_sound.ready_tiles,sourceFailure?0:s.streaming.coarse_ready);
 if(sourceFailure){const p=await command({op:'surface',x:s.game.walker.x,y:s.game.walker.y,level:0});assert(!p.sound.ready);assert.match(p.sound.error,/landmark selection/);return;}
 const f=JSON.parse(readFileSync(join(root,'rust/tests/fixtures/sound-surface.json')));let checked=0;
 for(const c of f.captures.filter(c=>c.name.startsWith('ujezd_now/')))for(const q of c.queries.filter((_,i)=>i%5===0)){
  const p=await command({op:'surface',x:q.x,y:q.y,level:0});if(!p.ready)continue;
  assert(p.sound.ready,JSON.stringify(p.sound));assert.equal(p.sound.footing,q.foot);assert.equal(p.sound.passage,q.passage);checked++;
 }
 assert(checked>10,'real source footing probes were not exercised');
}
try{
 let s=await until(settled);assert.equal(s.navigation.failed_tiles,1);assert.equal(s.navigation.ready_tiles,s.streaming.coarse_ready-1);assert.match(s.navigation.errors[0].error,/start node/);assert(!s.blocked);sourceCounts(s);
 await sourceFooting(s);
 await sourceNear(s,s.game.walker.x,s.game.walker.y,20);
 for(let i=0;i<30;i++)s=await command({op:'step',dt:1/60,input:{throttle:1}});assert(s.game.distance_walked>.5,'navigation-only fault incorrectly blocked human walking');
 const initial=s.navigation;fault=false;
 await command({op:'travel',x:500,y:480,h:Math.PI/2});s=await until(s=>settled(s)&&s.navigation.failed_tiles===0);sourceCounts(s);
 assert(!s.navigation.tiles.some(t=>t.tile[0]===2&&t.tile[1]===1),'old navigation generation was not retired');
 await command({op:'travel',x:2.7,y:-184,h:Math.PI/2});s=await until(s=>settled(s)&&s.navigation.failed_tiles===0);sourceCounts(s);
 assert.equal(s.navigation.ready_tiles,s.streaming.coarse_ready);assert(s.navigation.tiles.some(t=>t.tile[0]===2&&t.tile[1]===1));assert(requests.filter(p=>p==='/tiles/2_1.json').length>=2,'corrected generation was not fetched again');
 for(const [x,y,r] of [[2.7,-184,20],[0,0,100],[-100,-200,20],[500,480,50]])await sourceNear(s,x,y,r);
 s=await command({op:'place',x:2.7,y:-184,h:Math.PI/2,driving:true,level:0});
 for(let i=0;i<15;i++)s=await command({op:'step',dt:1/60});
 assert(s.audio.material.surface,'complete graph material must reach the host even in muted checks');
 const candidates=around.around(s.game.car.x,s.game.car.y,20),graph=new N.DriveGraph(),by=new Map();
 for(const {tile:[i,j]} of s.navigation.tiles){const t=JSON.parse(readFileSync(join(root,`public/data/ujezd_now/tiles/${i}_${j}.json`)));by.set(`${i}_${j}`,graph.add(t.drive??[]));}
 let best=null,d=Infinity;for(const e of candidates.flatMap(k=>by.get(k)??[])){const n=project(e.path,s.game.car.x,s.game.car.y).d-e.width/2-Math.abs(e.laneOffset);if(n<d){best=e;d=n;}}
 const tag=best&&d<1?best.surface:null;const surface=best&&d<1?['sett','cobblestone','unhewn_cobblestone'].includes(tag)?'setts':tag==='paving_stones'?'pavers':'asphalt':'pavement';
 assert.equal(s.audio.material.surface,surface);
 states.push(s);
 for(let i=0;i<10;i++)s=await command({op:'step',dt:1/60});const again=await command({op:'status'});assert.equal(s.navigation.drive_edges,again.navigation.drive_edges);assert.equal(s.navigation.walk_edges,again.navigation.walk_edges);
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,sourceFailure?'source-failure.json':'result.json'),JSON.stringify({sourceFailure,initial,states,requests},null,2));console.log('Passed: source graph counts/candidates, independent footing/passage readiness, material latch, navigation fault/continued walking, retirement/reload and bounded accounting');
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,sourceFailure?'native-source-failure.log':'native.log'),log);await new Promise(r=>server.close(r));slot.out();}

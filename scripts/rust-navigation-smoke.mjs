// Real streamed graph lifetimes and separate navigation readiness, no JS movement.
import './offline-city.mjs';
import {network as N} from './offline-city.mjs';
import {spawn} from 'node:child_process';
import {createServer} from 'node:http';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage6/navigation-smoke');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust streamed navigation readiness and source graphs');await slot.take();
let fault=true,log='',exited=false;const states=[],requests=[];
const server=createServer((req,res)=>{
 const path=new URL(req.url,'http://localhost').pathname;
 if(!/^\/(index\.json|tiles\/\d+_\d+\.(json|height\.bin\.gz|levels\.bin\.gz|ipr\.bin\.gz))$/.test(path)){res.writeHead(404).end();return;}
 try{let bytes=readFileSync(join(root,'public/data/ujezd_now',path.slice(1)));if(fault&&path==='/tiles/2_1.json'){const t=JSON.parse(bytes);delete t.drive[0].u;bytes=Buffer.from(JSON.stringify(t));}requests.push(path);res.end(bytes);}catch{res.writeHead(404).end();}
});await new Promise(r=>server.listen(0,'127.0.0.1',r));
const port=5800,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',`http://127.0.0.1:${server.address().port}`,'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),timeout=setTimeout(()=>child.kill(),120000),command=v=>send(v,port);
async function until(predicate){const deadline=Date.now()+45000;while(Date.now()<deadline){if(exited)throw Error(log);let s;try{s=await command({op:'status'});}catch{}if(s?.streaming){assert(s.streaming.wanted<=49);assert(s.navigation.budget.bytes<=128*1024*1024);if(predicate(s)){states.push(s);return s;}}await sleep(50);}throw Error('navigation convergence timeout');}
const settled=s=>s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.navigation.pending_tiles;
function sourceCounts(s){
 const drive=new N.DriveGraph(),walk=new N.WalkGraph();
 for(const {tile:[i,j]} of s.navigation.tiles){const t=JSON.parse(readFileSync(join(root,`public/data/ujezd_now/tiles/${i}_${j}.json`)));drive.add(t.drive??[]);walk.add(t.walk??[]);}
 assert.equal(s.navigation.drive_edges,drive.edges.length,'actual source DriveGraph edge count');assert.equal(s.navigation.walk_edges,walk.edges.length,'actual source WalkGraph edge count');
}
try{
 let s=await until(settled);assert.equal(s.navigation.failed_tiles,1);assert.equal(s.navigation.ready_tiles,s.streaming.coarse_ready-1);assert.match(s.navigation.errors[0].error,/start node/);assert(!s.blocked);sourceCounts(s);
 for(let i=0;i<30;i++)s=await command({op:'step',dt:1/60,input:{throttle:1}});assert(s.game.distance_walked>.5,'navigation-only fault incorrectly blocked human walking');
 const initial=s.navigation;fault=false;
 await command({op:'travel',x:500,y:480,h:Math.PI/2});s=await until(s=>settled(s)&&s.navigation.failed_tiles===0);sourceCounts(s);
 assert(!s.navigation.tiles.some(t=>t.tile[0]===2&&t.tile[1]===1),'old navigation generation was not retired');
 await command({op:'travel',x:2.7,y:-184,h:Math.PI/2});s=await until(s=>settled(s)&&s.navigation.failed_tiles===0);sourceCounts(s);
 assert.equal(s.navigation.ready_tiles,s.streaming.coarse_ready);assert(s.navigation.tiles.some(t=>t.tile[0]===2&&t.tile[1]===1));assert(requests.filter(p=>p==='/tiles/2_1.json').length>=2,'corrected generation was not fetched again');
 for(let i=0;i<10;i++)s=await command({op:'step',dt:1/60});const again=await command({op:'status'});assert.equal(s.navigation.drive_edges,again.navigation.drive_edges);assert.equal(s.navigation.walk_edges,again.navigation.walk_edges);
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({initial,states,requests},null,2));console.log('Passed: source graph counts, independent navigation fault/continued walking, generation retirement, corrected reload and bounded shared graph accounting');
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);await new Promise(r=>server.close(r));slot.out();}

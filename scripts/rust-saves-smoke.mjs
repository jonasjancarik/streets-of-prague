// Real native worker writes + actual source save.ts acceptance. Not timing evidence.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync,readdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import ts from 'typescript';
import proj4 from 'proj4';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage9/saves-smoke',`${Date.now()}-${process.pid}`),profile=join(out,'profile');mkdirSync(out,{recursive:true});
const source=readFileSync(join(root,'src/save.ts'),'utf8'),ast=ts.createSourceFile('save.ts',source,ts.ScriptTarget.Latest,true);
const vars=['VERSION','num','object','textOrNull','optionalNumber','between','WEATHER_KINDS'],fns=['carData','ticketData','saveData','upgrade'];
const statements=ast.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>vars.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):ts.isFunctionDeclaration(s)&&fns.includes(s.name?.text)?[s.getText(ast)]:[]).join('\n');
const js=ts.transpileModule(statements+'\nexport {upgrade};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {upgrade}=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
const index=JSON.parse(readFileSync(join(root,'public/data/ujezd_now/index.json'),'utf8')),[w,south,e,north]=index.bbox_wgs84;
const projection=`+proj=tmerc +lat_0=${(south+north)/2} +lon_0=${(w+e)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
function geography(data,actor){const [lon,lat]=proj4(projection,'EPSG:4326',[actor.x,actor.y]);assert(Math.abs(data.lon-lon)<1e-11&&Math.abs(data.lat-lat)<1e-11,'actual source Proj4js inverse');}
const slot=await checkIn('game','Rust source-compatible native saves');await slot.take();
const port=5800,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=1,-181.12','--test-port',String(port),'--scripted','--mute','--save-dir',profile],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;},timeout=setTimeout(()=>child.kill(),120000),checks=[];
const read=slot=>{const path=join(profile,`kv-${Buffer.from('save:'+slot).toString('hex')}.json`),raw=readFileSync(path,'utf8'),data=upgrade(JSON.parse(raw));assert(data,'actual save.ts rejected native file');checks.push({slot,data});return data;};
async function saved(name){await command({op:'save',slot:name});for(let i=0;i<100;i++){const s=await command({op:'status'});if(!s.save.busy){assert.equal(s.save.last_slot,name,JSON.stringify(s.save));return s;}await sleep(10);}throw Error('native save completion timeout');}
try{
 let s;const deadline=Date.now()+60000;
 while(Date.now()<deadline){if(exited)throw Error(log);try{s=await send({op:'status'},port);}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(100);}
 assert(s?.ground_ready&&s.save.enabled,'native save profile not ready');
 s=await saved('hand:1');let data=read('hand:1');assert.equal(data.car,null);assert.equal(data.money,10000);assert.equal(data.health,100);assert.equal(data.clock,s.progress.clock);assert.equal(data.season,s.progress.season);
 geography(data,s.game.walker);
 assert.deepEqual(data.weather,{kind:'clear',fixed:true});assert.deepEqual(data.jobs,{done:{},failed:0,earned:0});assert.deepEqual(data.rep,{});
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});await command({op:'interact'});
 for(let i=0;i<240;i++){s=await command({op:'step',dt:1/60});if(s.game.driving&&!s.game.boarding.play)break;}
 assert(s.game.driving&&!s.game.boarding.play,'ordinary timed entry');
 s=await saved('hand:2');data=read('hand:2');assert.equal(data.car.type,'hatch');assert.equal(data.car.paint,'#a03f3f');assert.equal(data.car.variant,null);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.heading,((90-s.game.car.h*180/Math.PI)%360+360)%360);
 geography(data,s.game.car);
 const before=s.save.completed;for(let i=0;i<110;i++)s=await command({op:'step',dt:.05});
 for(let i=0;i<100&&s.save.busy;i++){await sleep(10);s=await command({op:'status'});}assert(s.save.completed>before,'5-second autosave did not complete');read('auto');
 await command({op:'interact'});for(let i=0;i<240;i++){s=await command({op:'step',dt:1/60});if(!s.game.driving&&!s.game.boarding.play)break;}assert(!s.game.driving&&!s.game.boarding.play);
 await command({op:'pause',value:true});s=await saved('hand:3');data=read('hand:3');assert.equal(data.car,null,'completed exit must clear saved car');
 await command({op:'capture',path:join(out,'saved-hud.png')});
 await command({op:'shutdown'});assert.equal(await done,0,log);data=read('auto');assert.equal(data.car,null,'final autosave must finish before process exit');assert.equal(data.clock,s.progress.clock);
 assert(!readdirSync(profile).some(n=>n.includes('.tmp')),'staging file leaked');assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({checks,last:s},null,2));console.log('Passed: actual source accepts on-foot/driving/exited saves, asset-qualified paint, source geography, timed entry, 5-second autosave, paused manual save and final flush');
}finally{clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}writeFileSync(join(out,'native.log'),log);slot.out();}

// Focused CPU scheduler oracle. Original Missions/JOBS/Wallet and actual Taxi
// constructor execute; the explicitly test-only Crowd/dialog harness is not a
// production passenger implementation. Step returns are recorded, not mirrored.
import {writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {loadModels,carModule as C} from './offline-city.mjs';
await loadModels();
const {Missions}=await import('../src/missions.ts');
const {JOBS}=await import('../src/jobs.ts');
const {Wallet}=await import('../src/money.ts');
const c=new C.Car('taxi',()=>.5,0,0,0);c.setVariant('Schade|Avanta|1.5 T');
let mine=c,draws=0,resolveDialog;
const calls=[],returns=[],earn=[];
const crowd={people:[],spawnAt(x,y){const p={x,y,state:'walk',t:0,vx:0,vy:0};this.people.push(p);return p},retire(p){this.people.splice(this.people.indexOf(p),1)}};
const wallet=new Wallet(new URLSearchParams());
const dialog={active:false,lines:[],play(){this.active=true;return new Promise(r=>{resolveDialog=()=>{this.active=false;r()}})},next(){this.active=false}};
const world={me:()=>mine??{x:c.x,y:c.y,h:0},car:()=>mine,tram:()=>null,busy:()=>false,
 places:()=>[{name:'A',x:200,y:0},{name:'B',x:800,y:0},{name:'C',x:0,y:250}],rng:()=>{draws++;return 0},
 wallet,dialog,crowd:()=>crowd,loaded:()=>true,standAt:(x,y)=>[x,y],free:()=>true,banner:(...a)=>calls.push(a)};
const original=JOBS.find(d=>d.id==='taxi');
const def={...original,plan(...args){const p=original.plan(...args);if(!p)return p;p.steps=p.steps.map((s,i)=>({...s,tick(...a){const result=s.tick(...a);returns.push({step:i,outcome:result===true?'done':result===false?'pending':'failed',cargo:a[0].cargo===c?2:null});return result}}));return p}};
const m=new Missions(world,[def]);wallet.onEarn=(what,amount)=>earn.push({what,amount,balance:wallet.balance,done:m.progress.done.taxi??0,earned:m.progress.earned});
const trace=[];
function record(action){trace.push({action,state:m.state,step:m.run?.i??null,steps:m.run?.steps.length??0,left:m.run?.left??null,offer_left:m.offered?.left??null,away:m.run?.away??0,pay:m.run?.pay??m.offered?.plan.pay??0,cargo:m.run?.cargo===c?2:null,sure:m.sure,note_left:m.note?.t??0,done:m.progress.done.taxi??0,failed:m.progress.failed,earned:m.progress.earned,balance:wallet.balance,draws})}
function update(dt,label){m.update(dt);record({update:dt,label})}
function key(k){m.key(k);record({key:k})}
update(2.5,'exact auto boundary');update(.001,'auto offer');key('KeyK');key('KeyJ');
resolveDialog();await Promise.resolve();update(.1,'dialog completed');
c.x=200;update(1,'pickup begins');update(1,'pickup completes');
c.x=800;update(1,'dropoff/reward');update(4,'repeat offer');key('KeyJ');key('KeyJ');key('KeyJ');
key('KeyJ');key('KeyJ'); // ask/accept another job, then exact away grace
mine=null;update(20,'exact away boundary');update(.001,'away failure');
assert.equal(m.progress.done.taxi,1);assert.equal(m.progress.failed,1);assert.equal(earn.length,1);
const result={source:'actual Missions + JOBS.taxi + Wallet; original passenger step returns recorded',hashes:Object.fromEntries(['src/missions.ts','src/jobs.ts','src/money.ts'].map(p=>[p,createHash('sha256').update(readFileSync(new URL('../'+p,import.meta.url))).digest('hex')])),trace,returns,earn,calls};
const json=JSON.stringify(result,null,2)+'\n';
if(process.argv[2])writeFileSync(process.argv[2],json);else process.stdout.write(json);

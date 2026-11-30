// Actual main wasted/comeRound/hurt and simulate prefix, with owned recording
// hooks. One marker records source's plain inHeli=null assignment; accessors
// record other actor/property assignments without replacing their source logic.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import proj4 from 'proj4';
const root=new URL('../',import.meta.url),files=['main','clock','guns'];
const sources=Object.fromEntries(files.map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,ts.createSourceFile(n+'.ts',s,ts.ScriptTarget.Latest,true)]));
const vars=(file,names)=>ast[file].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast[file]))).map(d=>'const '+d.getText(ast[file])+';'):[]).join('\n');
const klass=(file,name)=>ast[file].statements.find(s=>ts.isClassDeclaration(s)&&s.name.text===name).getText(ast[file]);
const selected={};function find(n){if(ts.isVariableDeclaration(n)&&['seeded','HOSPITALS','HOSPITAL_NAMES','wasted','comeRound','hurt','simulate'].includes(n.name.getText(ast.main)))selected[n.name.getText(ast.main)]=n;ts.forEachChild(n,find);}find(ast.main);
const wasted=selected.wasted.initializer.getText(ast.main);
if(wasted.split('inHeli = null;').length!==2)throw Error('source helicopter clear moved');
const prefix=selected.simulate.initializer.body.statements.slice(0,6).map(s=>s.getText(ast.main)).join('\n');
if(!prefix.includes('stepArrest(dt)')||!prefix.includes('comeRound()'))throw Error('simulate prefix moved');
const near=selected.comeRound.initializer.body.statements.find(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(ast.main)==='near')).getText(ast.main);
const body=`${vars('clock',['DAYS','WEEK'])}function pragueNow(){return {day:0,sec:0};}${klass('clock','Clock')}
${vars('guns',['MAX_HEALTH','HEAL_AFTER','HEAL_RATE'])}${klass('guns','Health')}
const ${selected.HOSPITALS.getText(ast.main)};const ${selected.HOSPITAL_NAMES.getText(ast.main)};
function select(index,position){const[w0,s0,e0,n0]=index.bbox_wgs84,lat0=(s0+n0)/2,lon0=(w0+e0)/2,px=()=>position[0],py=()=>position[1];const tm=\`+proj=tmerc +lat_0=\${lat0} +lon_0=\${lon0} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m\`;${near}return near??null;}
function run(input){
 const ctx=input.context,log=[],health=new Health(),clock=new Clock(new URLSearchParams());clock.t=input.clock;
 let frozen=0,wastedT=0,used=0,jolt=0,moved=Promise.resolve(),inCar=ctx.car,inHeli=ctx.helicopter?{x:ctx.helicopter.east,y:ctx.helicopter.north,level:ctx.helicopter.level,gz:ctx.helicopter.height,z:ctx.helicopter.height}:null;
 let position=[...input.position],down=0,boat=ctx.boat,visible=false,wastedCount=0,owed=0;
 const record=(action,args={})=>{log.push({action,...args,frozen,wasted_t:wastedT});if(input.throw_on===action)throw Error(action);};
 const seeded=()=>{if(used>=input.draws.length)throw Error('random exhausted');return input.draws[used++];};
 const missions={onWasted(){record('mission_wasted',{active:ctx.mission});if(input.consume_mission)seeded();}};
 const funicular={me:ctx.funicular,leave(){record('leave_funicular');this.me=false;}},ferries={me:ctx.ferry,leave(){record('leave_ferry');this.me=false;}},pid={leave(){record('leave_pid');}},busRide={on:ctx.bus};const leaveBus=()=>{record('leave_bus');busRide.on=false;};
 const boats={get me(){return boat},set me(v){boat=v;record('clear_boat',{active:ctx.boat});}};
 const walker={x:position[0],y:position[1],set _ty(v){this.ty=v;record('helicopter_to_walker',{transfer:ctx.helicopter});},mesh:{get visible(){return visible},set visible(v){visible=v;record('show_walker');}},sync(){record('sync_walker');},knock(east,north){record('knock',{east,north});},get down(){return down},set down(v){down=v;record('down',{value:v});},anim:{play(){record('play_idle');}}};
 const enterOrExit=()=>{record('exit_car');inCar=null;if(input.consume_exit)seeded();};
 const inspector={reset(){record('reset_inspector',{active:ctx.inspector});},get owed(){return owed},set owed(v){owed=v;record('clear_inspector_owed');}};
 const police={forgive(){record('police_forgive',{live:ctx.police});}};
 const stats={get wasted(){return wastedCount},set wasted(v){wastedCount=v;record('increment_wasted');}},telemetry={did(){record('telemetry_killed');}},t=s=>s,showBanner=()=>record('show_wasted_banner');
 const [w0,s0,e0,n0]=input.frame.bbox_wgs84,lat0=(s0+n0)/2,lon0=(w0+e0)/2,px=()=>position[0],py=()=>position[1];
 const teleportTo=(east,north)=>{record('teleport',{target:[east,north],outcome:input.teleport});const promise=input.teleport==='failed'?Promise.reject(Error('teleport failed')):input.teleport==='pending'?new Promise(()=>{}):Promise.resolve();promise.catch(()=>{});return promise;};
 const wasted=${wasted.replace('inHeli = null;','inHeli = null;record("clear_helicopter");')};
 const comeRound=${selected.comeRound.initializer.getText(ast.main)};
 const testkit={unhurt:input.unhurt};const hurt=${selected.hurt.initializer.getText(ast.main)};
 const stepArrest=()=>{record('arrest_step',{active:ctx.arrest});};const simulate=dt=>{const ctl={move:1,turn:1,aim:[1,0],run:true,brake:false};${prefix}return ctl.brake;};
 const steps=[];for(const op of input.ops){let freeze=null,error=null;try{if(op.op==='hurt')hurt(op.value);else if(op.op==='step')freeze=simulate(op.value);else throw Error('unknown op');}catch(e){error=e.message;}steps.push({op,error,freeze,health:{value:health.value,quiet:health.quiet,flash:health.flash},clock:clock.t,frozen,wasted_t:wastedT,used,actions:log.splice(0)});}return steps;
}
return {select,run,HOSPITALS,HOSPITAL_NAMES};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const ref=new Function('proj4',js)(proj4);
const real=area=>{const{bbox_wgs84,area:a}=JSON.parse(readFileSync(new URL(`public/data/${area}_now/index.json`,root),'utf8'));return {area:a,bbox_wgs84};};
const prague=real('praha'),empty=real('ujezd'),edge={area:'edge',bbox_wgs84:[14.42275,50.07,14.423,50.08]},single={area:'single',bbox_wgs84:[14.422,50.074,14.423,50.075]};
const inactive={mission:false,funicular:false,ferry:false,bus:false,boat:false,helicopter:null,car:false,inspector:false,police:false,arrest:false};
const cases=[];
function add(name,change={}){const input={frame:prague,position:[0,0],clock:604799,context:{...inactive},draws:[.25,.75,.5],unhurt:false,consume_mission:false,consume_exit:false,teleport:'completed',throw_on:null,ops:[{op:'hurt',value:100},{op:'hurt',value:5},{op:'step',value:3},{op:'step',value:.2},{op:'step',value:.01},{op:'step',value:.1}],...change};cases.push({name,input,steps:ref.run(input)});}
add('walking-death-and-remaining-freeze');add('overshoot-is-not-clamped',{ops:[{op:'hurt',value:101},{op:'step',value:3.5},{op:'step',value:.1}]});
add('no-hospital-recovers-in-place',{frame:empty});add('strict-hospital-edge-exclusion',{frame:edge});add('single-hospital',{frame:single});
add('unhurt-guard',{unhurt:true});add('nonlethal-and-healing',{ops:[{op:'hurt',value:20},{op:'step',value:7},{op:'step',value:.1}]});
add('all-transport-order-and-shared-rng',{context:{mission:true,funicular:true,ferry:true,bus:true,boat:true,helicopter:{east:1,north:2,level:3,height:20},car:true,inspector:true,police:true,arrest:true},consume_mission:true,consume_exit:true,draws:[.1,.2,.3,.4,.5]});
add('teleport-pending',{teleport:'pending'});add('teleport-failed-does-not-rewind',{teleport:'failed'});
add('mission-callback-failure',{throw_on:'mission_wasted'});add('banner-callback-failure-after-timers',{throw_on:'show_wasted_banner'});
const sessionRandom=new Function(`return ${selected.seeded.initializer.getText(ast.main)}`)(),sessionDraws=Array.from({length:1024},()=>sessionRandom());
for(const [name,frame,points] of [['native-host-empty',empty,100],['native-host-hospital',prague,100],['native-host-nonlethal',empty,20]]){
 add(name,{frame,draws:sessionDraws.slice(0,3),teleport:'pending',ops:[{op:'hurt',value:points},{op:'hurt',value:5},...Array.from({length:80},()=>({op:'step',value:.05}))]});
}
const selection=[];for(const frame of [prague,empty,edge,single])for(const x of [-10000,-5000,0,5000,10000])for(const y of [-10000,0,10000])selection.push({frame,position:[x,y],target:ref.select(frame,[x,y])});
const hashes=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,createHash('sha256').update(s).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/recovery.json',root),JSON.stringify({source:'actual main wasted/comeRound/hurt and first six simulate statements; source Health/Clock; recording actor/accessor effects and marker after inHeli=null; actual proj4 hospital expression; injected random/teleport outcomes',hashes,sessionDraws,hospitals:ref.HOSPITALS,names:ref.HOSPITAL_NAMES,cases,selection})+'\n');
console.log(`Exported ${cases.length} lifecycle traces / ${cases.reduce((n,c)=>n+c.steps.length,0)} steps and ${selection.length} hospital selections`);

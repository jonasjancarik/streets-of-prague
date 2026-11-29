// Actual main capture and selected resume scalar blocks, with source classes and
// proj4. The adapter overlays only owned live fields; this is no full game restore.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import proj4 from 'proj4';
const root=new URL('../',import.meta.url),names=['main','dev','network','clock','money','guns'];
const sources=Object.fromEntries(names.map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,ts.createSourceFile(n+'.ts',s,ts.ScriptTarget.Latest,true)]));
const vars=(file,names)=>ast[file].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast[file]))).map(d=>'const '+d.getText(ast[file])+';'):[]).join('\n');
const klass=(file,name)=>ast[file].statements.find(s=>ts.isClassDeclaration(s)&&s.name.text===name).getText(ast[file]);
let capture,resume;
function find(node){if(ts.isVariableDeclaration(node)){if(node.name.getText(ast.main)==='capture')capture=node.initializer.getText(ast.main);if(node.name.getText(ast.main)==='resume')resume=node.initializer;}ts.forEachChild(node,find);}find(ast.main);
if(!capture||!resume)throw Error('main capture/resume moved');
const statements=resume.body.statements.filter(s=>{
 if(ts.isExpressionStatement(s)&&ts.isBinaryExpression(s.expression)&&s.expression.operatorToken.kind===ts.SyntaxKind.EqualsToken)return ['clock.t','world.night','wallet.balance','wallet.held','health.value','police.heat'].includes(s.expression.left.getText(ast.main));
 if(ts.isVariableStatement(s))return s.declarationList.declarations.some(d=>['[x, y]','h'].includes(d.name.getText(ast.main)));
 return ts.isIfStatement(s)&&s.expression.getText(ast.main)==='!world.hasAt(x, y)';
}).map(s=>s.getText(ast.main));
if(statements.length!==9)throw Error(`resume scalar block changed (${statements.length})`);
// Extract the actual dev projection frame/conversion statements.
let geoStatements;
function findGeo(n){if(ts.isFunctionDeclaration(n)&&n.name?.text==='setupDev'){geoStatements=n.body.statements.filter(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>['[w, s, e, n]','local','toLocal','toLonLat'].includes(d.name.getText(ast.dev)))).map(s=>s.getText(ast.dev));}ts.forEachChild(n,findGeo);}findGeo(ast.dev);
if(geoStatements?.length!==4)throw Error('dev geographic block changed');
const body=`${vars('clock',['DAYS','WEEK'])}\nfunction pragueNow(){return {day:0,sec:0};}\n${klass('clock','Clock')}
${vars('money',['START_MONEY','TICKETS','TICKET'])}\n${klass('money','Wallet')}
${vars('guns',['MAX_HEALTH','HEAL_AFTER','HEAL_RATE'])}\n${klass('guns','Health')}
${vars('network',['clamp'])}
function geography(index){${geoStatements.join('\n')}return {toLocal,toLonLat};}
function captureReference(input,index,base){
 const dev=geography(index),inCar=input.car,walker=input.walker,AREA=index.area,Date={now:()=>input.at};
 const wallet=new Wallet(new URLSearchParams());wallet.balance=input.money;wallet.held=input.ticket;
 const health=new Health();health.value=input.health;const clock=new Clock(new URLSearchParams());clock.t=input.clock;
 const street=base.street,police={heat:base.heat},season={day:base.season},weather=base.weather,missions={progress:base.jobs},repute={saved:base.rep};
 const capture=${capture};return capture();
}
function restoreReference(s,index,available){
 const dev=geography(index),clock=new Clock(new URLSearchParams()),world={hasAt:()=>available},wallet=new Wallet(new URLSearchParams()),health=new Health(),police={};
 ${statements.join('\n')}
 return {target:[x,y],car_heading:h,clock_t:clock.t,night:world.night,money:wallet.balance,held:wallet.held,health:health.value,heat:police.heat};
}
export {captureReference,restoreReference};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
globalThis.__saveProj4=proj4;
const ref=await import(`data:text/javascript;base64,${Buffer.from('const proj4=globalThis.__saveProj4;\n'+js).toString('base64')}`);
const index=JSON.parse(readFileSync(new URL('public/data/ujezd_now/index.json',root),'utf8'));
const frame={area:index.area,origin:index.origin,size:index.size,bbox_wgs84:index.bbox_wgs84};
const base={v:2,area:'ujezd',at:1700000000000,lat:50.08,lon:14.41,heading:270,street:'Újezd',car:null,money:105.9,ticket:{from:10,minutes:90,extension:'\ud800'},health:120,heat:51,clock:36000,season:123,weather:{kind:'rain',fixed:true,extension:{kept:'\udfff'}},jobs:{done:{future:{nested:'\ud800'}},failed:2,earned:200},rep:{resident:3,opaque:'\udfff'},extension:{'\ud800':['\udfff',{kept:17}]}};
const car={type:'hatch',paint:'#123456',box:'courier',variant:'sport',damage:2,radio:105.2,broken:3,blows:[{x:1,z:2,dx:.1,dz:.3,depth:.7,r:2,extension:'\ud800'}],ram:true,extension:{unknown:'\udfff'}};
const captures=[];
function addCapture(name,baseMutate,inputMutate,car_mode='foot',ticket_mode='unchanged'){
 const baseline=structuredClone(base);baseMutate(baseline);
 const input={at:1800000000123,walker:{x:-200,y:150,h:1.2},car:null,money:500.5,ticket:structuredClone(baseline.ticket),health:73.25,clock:604799.125};inputMutate(input,baseline);
 const actual=ref.captureReference(input,frame,baseline);
 const fields=Object.fromEntries(['at','lat','lon','heading','clock','money','health'].map(k=>[k,actual[k]]));
 const who=input.car&&!input.car.burnt?input.car:input.walker;
 const portable={at:input.at,pose:{east:who.x,north:who.y,heading:who.h},money:input.money,ticket:input.ticket?{from:input.ticket.from,minutes:input.ticket.minutes}:null,health:input.health,clock:input.clock};
 if(car_mode==='occupied'){portable.damage=input.car.damage;portable.descriptor={type_key:input.car.type,paint:input.car.paint,model:input.car.modelName};}
 captures.push({name,frame,baseline_raw:JSON.stringify(baseline),input_raw:JSON.stringify(input),input:portable,car_mode,ticket_mode,expected:fields,expected_car_damage:actual.car?.damage??null,expected_ticket_raw:JSON.stringify(actual.ticket)});
}
addCapture('walking-retains-opaque-ticket-and-progress',()=>{},()=>{});
addCapture('occupied-updates-only-damage',s=>s.car=structuredClone(car),(i,s)=>{i.car={...structuredClone(s.car),x:300,y:-170,h:-7.25,modelName:s.car.variant,damage:9,burnt:false};},'occupied');
addCapture('explicit-exit',s=>s.car=structuredClone(car),()=>{},'exited');
addCapture('burnt-car-captures-walker',s=>s.car=structuredClone(car),(i,s)=>i.car={...structuredClone(s.car),x:300,y:-170,h:8,modelName:s.car.variant,burnt:true},'exited');
addCapture('new-purchase-replaces-ticket-metadata',()=>{},i=>i.ticket={from:123,minutes:30},'foot','purchased');
addCapture('expiry-explicitly-clears-ticket',()=>{},i=>i.ticket=null,'foot','expired');
addCapture('unchanged-null-ticket',s=>s.ticket=null,()=>{});
const restores=[];
for(const [name,change,otherFrame]of [['normal',()=>{}],['supported-car-candidate',s=>s.car=structuredClone(car)],['unsupported-car-candidate',s=>s.car={...car,type:'future-unsupported',variant:'future-model'}],['opaque-descriptor',s=>s.car={...car,paint:'\ud800'}],['far-countryside',s=>{s.lon=14.8;s.lat=50.3;}],['negative-resume-values',s=>{s.money=-1.9;s.health=-20;s.heat=-2;s.clock=0;s.ticket=null;}],['tiny-map-js-clamp',()=>{},{...frame,size:[30,20]}]]){
 const s=structuredClone(base);change(s);const map=otherFrame??frame;
 restores.push({name,frame:map,raw:JSON.stringify(s),expected:ref.restoreReference(s,map,true),fallback:ref.restoreReference(s,map,false).target});
}
// Raw lone-surrogate values are stringified twice so fixture JSON itself stays
// readable by Rust; expected snapshots include only portable numeric fields.
for(const c of restores){c.expected.held=c.expected.held?{from:c.expected.held.from,minutes:c.expected.held.minutes}:null;}
writeFileSync(new URL('rust/tests/fixtures/live-save.json',root),JSON.stringify({source:'actual main capture function and selected resume scalar blocks; actual dev CRS conversion statements; source Clock/Wallet/Health classes',hashes:Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,createHash('sha256').update(s).digest('hex')])),captures,restores})+'\n');
console.log(`Exported ${captures.length} actual source captures and ${restores.length} restore scalar plans`);

// Fresh source captures use the full actual result, including optional undefined
// omission. All subsystem values here are explicit fixture inputs, never product
// new-game defaults. Source schema acceptance is checked by actual save.ts.
const saveSource=readFileSync(new URL('src/save.ts',root),'utf8');
const saveAst=ts.createSourceFile('save.ts',saveSource,ts.ScriptTarget.Latest,true);
const saveBody=saveAst.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(saveAst)).join('\n');
const saveJS=ts.transpileModule(saveBody,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const upgrade=new Function(saveJS+'\nreturn upgrade;')();
const fresh=[];
function freshCase(name,context,input,map,ticket_mode){
 const actual=ref.captureReference(input,map,context),raw=JSON.stringify(actual),qualified=input.car&&!input.car.burnt;
 const who=qualified?input.car:input.walker;
 fresh.push({name,frame:map,at:input.at,pose:{east:who.x,north:who.y,heading:who.h},clock:input.clock,money:input.money,health:input.health,
 heat:context.heat,season:context.season??null,street_raw:JSON.stringify(actual.street),weather_raw:JSON.stringify(actual.weather),jobs_raw:JSON.stringify(actual.jobs),rep_raw:JSON.stringify(actual.rep),car_raw:JSON.stringify(actual.car),ticket_raw:JSON.stringify(actual.ticket),
 held:input.ticket?{from:input.ticket.from,minutes:input.ticket.minutes}:null,descriptor:qualified?{type_key:input.car.type,paint:input.car.paint,model:input.car.modelName}:null,ticket_mode,expected_raw:raw,accepted:upgrade(JSON.parse(raw))!==null});
}
for(const c of captures){
 const context=JSON.parse(c.baseline_raw),input=JSON.parse(c.input_raw);
 freshCase(c.name,context,input,c.frame,c.ticket_mode==='purchased'?'purchased':input.ticket?'held':'absent');
}
const driving=captures.find(c=>c.car_mode==='occupied');
for(const [name,mutate]of [
 ['all-car-optionals',(_b,i)=>{i.car.courier='parcel';i.car.modelName=null;i.car.radio=108.1;i.car.ram=false;}],
 ['undefined-optionals-omitted',(b,i)=>{delete b.season;delete i.car.courier;delete i.car.radio;delete i.car.broken;delete i.car.ram;}],
 ['invalid-weather-kind',(b)=>b.weather.kind='future-weather'],
 ['invalid-jobs-done',(b)=>b.jobs.done=[]],
 ['invalid-reputation',(b)=>b.rep=[]],
 ['invalid-street',(b)=>b.street=7],
 ['invalid-car-radio',(_b,i)=>i.car.radio='loud'],
 ['invalid-blow',(_b,i)=>i.car.blows=[null]],
 ['invalid-ticket',(_b,i)=>i.ticket={from:1,minutes:0}],
 ['invalid-week-clock',(_b,i)=>i.clock=604800],
 ]){
 const context=JSON.parse(driving.baseline_raw),input=JSON.parse(driving.input_raw);mutate(context,input);
 freshCase(name,context,input,driving.frame,input.ticket?'held':'absent');
}
writeFileSync(new URL('rust/tests/fixtures/fresh-save.json',root),JSON.stringify({source:'complete actual main capture output with source undefined omission, actual dev CRS/source classes; actual save.ts upgrade acceptance; explicit fixture-owned subsystem inputs',hashes:{...Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,createHash('sha256').update(s).digest('hex')])),save:createHash('sha256').update(saveSource).digest('hex')},cases:fresh})+'\n');
console.log(`Exported ${fresh.length} full fresh captures (${fresh.filter(c=>c.accepted).length} source-admitted)`);

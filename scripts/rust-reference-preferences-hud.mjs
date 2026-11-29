// Actual source preference initialization/setters and HUD scalar observations.
// Audio constructors stop before browser listeners; no audio device or DOM used.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),names=['i18n','streetView','audio','radio','settings','main','network','money','guns'];
const sources=Object.fromEntries(names.map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,ts.createSourceFile(n+'.ts',s,ts.ScriptTarget.Latest,true)]));
const vars=(file,names)=>ast[file].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast[file]))).map(d=>s.declarationList.flags&ts.NodeFlags.Const?'const '+d.getText(ast[file])+';':'let '+d.getText(ast[file])+';'):[]).join('\n');
const funcs=(file,names)=>ast[file].statements.filter(s=>ts.isFunctionDeclaration(s)&&names.includes(s.name?.text)).map(s=>s.getText(ast[file])).join('\n');
const klass=(file,name)=>ast[file].statements.find(s=>ts.isClassDeclaration(s)&&s.name.text===name);
const sound=klass('audio','Sound'),constructor=sound.members.find(ts.isConstructorDeclaration);
const soundBody=sound.members.filter(m=>['volumes','anc','on','ctx','radio','setVolume','setAnc','toggle','level','radioOn','setRadio'].includes(m.name?.getText(ast.audio))).map(m=>m.getText(ast.audio)).join('\n');
const soundConstructor=constructor.body.statements.slice(0,5).map(s=>s.getText(ast.audio)).join('\n');
let pickTab;
function findTab(node){if(ts.isVariableDeclaration(node)&&node.name.getText(ast.settings)==='pickTab')pickTab=node.initializer.body.statements.slice(0,2).map(s=>s.getText(ast.settings)).join('\n');ts.forEachChild(node,findTab);}findTab(ast.settings);
if(!soundConstructor.includes("getItem('anc')")||!pickTab.includes("setItem('settingsTab'"))throw Error('preference blocks moved');
const street=ast.streetView.statements.filter(s=>ts.isTryStatement(s)).map(s=>s.getText(ast.streetView)).join('\n');
const body=`${vars('network',['clamp'])}
${vars('i18n',['stored','pick','lang','listeners','getLang'])}
function translateStatic(){} ${funcs('i18n',['setLang','onLang'])}
${vars('streetView',['firstPersonOptions','carHandling','isHandling','HANDLING_KEY'])}
${funcs('streetView',['setFirstPersonOptions','setCarHandling','initialView','savePlayerView'])}
${street}
${vars('audio',['BUSES','NOISY','ANC_CUT'])}
${vars('radio',['KEY','radioOn','setRadioSaved'])}
class SourceSound { ${soundBody} constructor(){${soundConstructor}} }
${vars('settings',['TABS','storedTab'])}
let tab=storedTab();function chooseTab(id){${pickTab}}
let notifications=0;onLang(()=>notifications++);
let view=initialView(new URLSearchParams(location.search));const sound=new SourceSound();
return {getLang,setLang,get notifications(){return notifications},get view(){return view},setView(v){view=v;savePlayerView(v)},firstPersonOptions,setFirstPersonOptions,carHandling,sound,get tab(){return tab},chooseTab};`;
const compile=body=>ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const create=new Function('localStorage','location','navigator',compile(body));
const tag=n=>Number.isNaN(n)?'@NaN':n===Infinity?'@Infinity':n===-Infinity?'@-Infinity':Object.is(n,-0)?'@-0':n;
const deep=v=>typeof v==='number'?tag(v):Array.isArray(v)?v.map(deep):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,v])=>[k,deep(v)])):v;
function store(entries,readFail=[],writeFail=[]){const map=new Map(entries),writes=[];return {map,writes,getItem(k){if(readFail.includes(k))throw Error('blocked');return map.get(k)??null;},setItem(k,v){const ok=!writeFail.includes(k);writes.push({key:k,value:v,ok});if(!ok)throw Error('quota');map.set(k,v);}};}
function snapshot(r){const {handling,...first_person}=r.firstPersonOptions;return deep({lang:r.getLang(),view:r.view,first_person,audio:{on:r.sound.on,volumes:r.sound.volumes,anc:r.sound.anc,radio_on:r.sound.radioOn},tab:r.tab});}
const cases=[];
function add(name,entries=[],params={},host='en-GB',read_fail=[],edits=[],write_fail=[]){const s=store(entries,read_fail,write_fail),r=create(s,{search:new URLSearchParams(params).toString()},{language:host}),steps=[];const initial=snapshot(r),source_handling={...r.carHandling};for(const edit of edits){const previous=r.notifications;switch(edit.op){case'lang':r.setLang(edit.value);break;case'view':r.setView(edit.value);break;case'first':r.setFirstPersonOptions(edit.value);break;case'toggle':r.sound.toggle();break;case'volume':r.sound.setVolume(edit.bus,edit.value);break;case'anc':r.sound.setAnc(edit.value);break;case'radio':r.sound.setRadio(edit.value);break;case'tab':r.chooseTab(edit.value);break;default:throw Error(edit.op);}steps.push(deep({edit,state:snapshot(r),notifications:r.notifications-previous,writes:s.writes.splice(0)}));}cases.push({name,entries,params,host,read_fail,write_fail,initial,source_handling,steps});}
add('defaults');for(const host of ['cs-CZ','CS','en-GB','sk',''])add('host-'+host,[],{},host);
for(const value of ['cs','CS-cz','en','', 'invalid']){add('query-'+value,[['lang','cs']],{lang:value},'cs');add('stored-'+value,[['lang',value]],{},'cs');}
for(const [params,stored]of [[{},'third'],[{},'first'],[{},'vr'],[{},'overhead'],[{},'bad'],[{fps:''},'third'],[{tps:'',fps:''},'first'],[{vr:'',tps:'',fps:''},'third']])add('view-'+JSON.stringify(params)+'-'+stored,[['playerView',stored]],params);
for(const raw of ['null','[]','42','true','"value"','{','',JSON.stringify({fov:44.5,sensitivity:201,motion:'steady',vrShortView:true,handling:'classic'}),JSON.stringify({fov:60.5,sensitivity:25.5,motion:'gentle',vrShortView:false}),'{"fov":1e999,"sensitivity":-1e999}','{"fov":60,"unknown":"\\ud800"}','{"fov":45,"\\u0066ov":70}','{"fov":"70","sensitivity":null,"motion":"bad","vrShortView":1}'])add('first-options-'+raw,[['firstPersonOptions',raw]]);
for(const raw of ['null','[]','true','0','{','{"engine":-1,"tyres":3,"city":1.25,"radio":"0"}','{"engine":1e999,"weather":-1e999}','{"engine":1.2,"future":"\\ud800"}'])add('mix-'+raw,[['mix',raw]]);
add('all-imported',[['sound','off'],['anc','on'],['radio','off'],['settingsTab','controls'],['carHandling','realistic'],['carHandling.overhead','classic'],['carHandling.first','realistic'],['carHandling.third','physical'],['firstPersonOptions','{"handling":"classic","fov":61}']]);
add('mix-negative-zero',[['mix','{"engine":-0}']]);
add('json-standard-whitespace',[['mix',' \n {"engine":1.3} \r ']]);
add('json-nbsp-is-not-whitespace',[['mix','\u00a0{"engine":0}']]);
for(const key of ['lang','playerView','firstPersonOptions','sound','mix','anc','radio','settingsTab'])add('read-failure-'+key,[['lang','cs'],['playerView','third'],['firstPersonOptions','{"fov":70}'],['sound','off'],['mix','{"engine":0}'],['anc','on'],['radio','off'],['settingsTab','more']],{},'en',[key]);
const edits=[{op:'lang',value:'en'},{op:'lang',value:'cs'},{op:'lang',value:'cs'},{op:'view',value:'first'},{op:'first',value:{fov:60.5,sensitivity:24,motion:'steady',vrShortView:true}},{op:'first',value:{fov:Infinity,sensitivity:NaN}},{op:'toggle'},{op:'toggle'},{op:'volume',bus:'engine',value:3},{op:'volume',bus:'radio',value:-1},{op:'volume',bus:'city',value:NaN},{op:'anc',value:true},{op:'radio',value:false},{op:'tab',value:'sound'}];
add('edits',[],{},'en',[],edits);add('failed-writes',[],{},'en',[],edits,['lang','playerView','firstPersonOptions','sound','mix','anc','radio','settingsTab']);

// HUD executes the actual main variable statements and health/hurt show calls.
const hudVars=[],hudShows=[];
function findHud(node){if(ts.isVariableStatement(node)){
 const names=node.declarationList.declarations.map(d=>d.name.getText(ast.main));
 const text=node.getText(ast.main);
 if(names.includes('money')&&text.includes('wallet.balance')||names.includes('left')&&text.includes('wallet.ticketLeft')||names.includes('hp')&&text.includes('health.value'))hudVars.push(text);
}if(ts.isExpressionStatement(node)&&ts.isCallExpression(node.expression)&&node.expression.expression.getText(ast.main)==='show'&&['health','hurt'].includes(node.expression.arguments[0]?.text))hudShows.push(node.getText(ast.main));ts.forEachChild(node,findHud);}findHud(ast.main);
if(hudVars.length!==3||hudShows.length!==2)throw Error('HUD scalar blocks changed');
let moneyRound;function findRound(n){if(ts.isCallExpression(n)&&n.expression.getText(ast.money)==='Math.round')moneyRound=n.getText(ast.money);ts.forEachChild(n,findRound);}findRound(ast.money.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name?.text==='kc'));if(!moneyRound)throw Error('source money rounding changed');
const hudBody=`${vars('money',['START_MONEY','TICKETS','TICKET','WEEK'])}\n${klass('money','Wallet').getText(ast.money)}
${vars('guns',['MAX_HEALTH','HEAL_AFTER','HEAL_RATE'])}\n${klass('guns','Health').getText(ast.guns)}
return function(input){const wallet=new Wallet(new URLSearchParams());Object.assign(wallet,input.wallet);wallet.held=input.ticket;const health=new Health();Object.assign(health,input.health);const clock={t:input.clock},before=wallet.held;
 const kc=n=>${moneyRound},t=(key,vars)=>({key,vars}),shown={};const show=(key,value)=>shown[key]=value;
 ${hudVars.join('\n')} ${hudShows.join('\n')}
 return {rounded_money:money,paid,got,paid_visible:!!paid,got_visible:!!got,ticket:validFor?{amount:validFor.vars.n,unit:validFor.key==='{n} min'?'minutes':'hours'}:null,ticket_expired:!!before&&!wallet.held,hp,health_visible:shown.health!=='',health_low:shown.health.includes('class="low"'),hurt_opacity:shown.hurt,held:wallet.held};
};`;
const hud=new Function(compile(hudBody))(),hudCases=[];
for(const [value,flash]of [[100,0],[99.1,.119],[30,.5],[30.01,1],[0,0],[-1,-.01],[NaN,NaN]])for(const left of [null,-1,0,.1,60.1,5399.9,5400,86400]){
 const input={wallet:{balance:1234.5,paid:4,paidT:3,got:7,gotT:0},health:{value,flash},clock:10000,ticket:left===null?null:{from:10000,minutes:left/60}};
 const expected=hud(input);hudCases.push(deep({input,expected}));
}
const hashes=Object.fromEntries(Object.entries(sources).map(([name,s])=>[name,createHash('sha256').update(s).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/preferences-hud.json',root),JSON.stringify({source:'actual i18n/streetView source init/setters; actual audio constructor preference prefix and setters without backend/listeners; actual storedTab/pickTab prefix; actual main HUD variable/show blocks',hashes,cases,hud_cases:hudCases})+'\n');
console.log(`Exported ${cases.length} preference cases, ${cases.reduce((n,c)=>n+c.steps.length,0)} edits and ${hudCases.length} HUD observations`);

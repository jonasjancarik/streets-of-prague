// CPU oracle: actual source parsers/methods and the scheduling prefix of update.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=text=>createHash('sha256').update(text).digest('hex');
const sources=Object.fromEntries(['main','clock','trams','metro'].map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,ts.createSourceFile(n+'.ts',s,ts.ScriptTarget.Latest,true)]));
const declarations=(name,selected)=>ast[name].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>selected.includes(d.name.getText(ast[name]))).map(d=>'const '+d.getText(ast[name])+';'):[]).join('\n');
const methods=(name,klass,selected)=>ast[name].statements.find(s=>ts.isClassDeclaration(s)&&s.name.text===klass).members.filter(m=>selected.includes(m.name?.getText(ast[name]))).map(m=>m.getText(ast[name])).join('\n');
const parserFunctions=ast.main.statements.filter(s=>ts.isFunctionDeclaration(s)&&['parseTramLines','parseMetroLines'].includes(s.name?.text)).map(s=>s.getText(ast.main)).join('\n');
const update=ast.trams.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='Trams').members.find(m=>m.name?.getText(ast.trams)==='update');
const prefix=update.body.statements.slice(0,5).map(s=>s.getText(ast.trams)).join('\n');
if(!prefix.includes('this.manage(seen, x, y)')||prefix.includes('this.grid'))throw Error('Trams.update scheduling prefix changed');
const clockClass=ast.clock.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='Clock').getText(ast.clock);
const body=`${declarations('main',['record','pair'])}\n${parserFunctions}\n${declarations('trams',['FALLBACK','MEAN_SPEED','WEEK','MANAGE'])}
const DAYS=['Mon','Tue','Wed','Thu','Fri','Sat','Sun']; function pragueNow(){return {day:0,sec:0};}
${clockClass}
class SourceTrams {
 constructor(clock){this.clock=clock;this.clockT=clock.t;this.manageT=0;this.calls=[];}
 ${methods('trams','Trams',['perHour','target'])}
 update(dt){const seen=()=>false,x=0,y=0;${prefix}}
 lay(){this.calls.push('lay');} manage(){this.calls.push('manage');}
}
class SourceMetro {
 constructor(clock){this.clock=clock;this.t=0;}
 ${methods('metro','Metro',['perHour','opens','moveTo'])}
}
export {parseTramLines,parseMetroLines,Clock,SourceTrams,SourceMetro};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const ref=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
const tag=n=>Number.isNaN(n)?'@NaN':n===Infinity?'@Infinity':n===-Infinity?'@-Infinity':Object.is(n,-0)?'@-0':n;
const deep=v=>typeof v==='number'?tag(v):Array.isArray(v)?v.map(deep):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,v])=>[k,deep(v)])):v;
const observe=f=>{try{const v=f();return v===undefined?'@undefined':deep(v);}catch(e){return {threw:e.name};}};
const table=()=>Object.fromEntries(['weekday','saturday','sunday'].map((day,i)=>[day,Array.from({length:24},(_,hour)=>hour<5?0:hour%3+i+.5)]));
const tram={ref:'9',colour:null,from:'Újezd',to:'Spojovací',night:false,pts:[[0,0],[100,0]],ends:[0,100],stops:[],turns:[],speed:[]};
const metro={ref:'A',colour:'#00aa00',stations:[{name:'Můstek',t:10,at:[1,2],entrances:[[3,4]]}],perHour:table()};
const cases=[];
function add(kind,name,mutate=()=>{},runnable=true){const value={lines:[structuredClone(kind==='tram'?tram:metro)],extension:{future:['retained',1]}};mutate(value.lines[0],value);const raw=JSON.stringify(value);let accepted=false;try{ref[kind==='tram'?'parseTramLines':'parseMetroLines'](JSON.parse(raw));accepted=true;}catch{}cases.push({kind,name,raw,accepted,runnable:accepted&&runnable});}
function addRaw(kind,name,raw,runnable=true){let accepted=false;try{ref[kind==='tram'?'parseTramLines':'parseMetroLines'](JSON.parse(raw));accepted=true;}catch{}cases.push({kind,name,raw,accepted,runnable:accepted&&runnable});}
for(const kind of ['tram','metro']){
 add(kind,'minimal');add(kind,'empty-lines',(_,v)=>v.lines=[]);add(kind,'missing-lines',(_,v)=>delete v.lines,false);
 add(kind,'line-null',(_,v)=>v.lines=[null],false);add(kind,'ref-number',v=>v.ref=9,false);add(kind,'colour-missing',v=>delete v.colour,false);
 add(kind,'unknown-deep-values',v=>v.future={keep:[null,{'🛤️':'Žižkov'}]});
 for(const raw of ['null','[]','false','42','"lines"'])addRaw(kind,'invalid-root-'+raw,raw,false);
 addRaw(kind,'escaped-lines-key','{"\\u006cines":[]}');
 addRaw(kind,'duplicate-lines-last-wins','{"lines":false,"lines":[]}');
}
for(const key of ['from','to','night','pts','ends','stops','turns','speed'])add('tram','missing-'+key,v=>delete v[key],false);
add('tram','empty-points-and-unvalidated-nested-arrays',v=>{v.pts=[];v.stops=[null,{},['bad']];v.turns=['bad'];v.speed=[false];});
add('tram','pair-third-element',v=>v.pts=[[0,0,1]],false);add('tram','pair-string-number',v=>v.ends=['0',1],false);
for(const perHour of [null,false,0,-0,''])add('tram','falsey-'+JSON.stringify(perHour),v=>v.perHour=perHour);
for(const perHour of [true,1,'0',[],{}, {weekday:[]}, {...table(),sunday:[1]}, {...table(),saturday:[...Array(23).fill(0),null]}])add('tram','unrunnable-'+JSON.stringify(perHour),v=>v.perHour=perHour,false);
add('tram','full-timetable',v=>v.perHour=table());add('tram','longer-timetable',v=>v.perHour=Object.fromEntries(Object.entries(table()).map(([k,a])=>[k,[...a,'ignored']])));
for(const mutation of [v=>delete v.perHour,v=>v.perHour=null,v=>v.perHour=[],v=>v.stations[0].t='10',v=>v.stations[0].d=null,v=>v.stations[0].entrances=[[1]],v=>v.path=null])add('metro','bad-shape-'+String(mutation),mutation,false);
add('metro','empty-stations-with-unrunnable-table',v=>{v.stations=[];v.perHour={};},false);
add('metro','old-optional-distance-and-track',v=>{v.stations[0].d=123;v.path=[[0,0],[1,1]];});
add('metro','incomplete-hourly-row',v=>v.perHour={...table(),weekday:[1]},false);

const profiles=[{name:'fallback-day',night:false},{name:'fallback-night',night:true},{name:'hourly',night:false,perHour:table()},
 {name:'negative-and-zero',night:false,perHour:Object.fromEntries(['weekday','saturday','sunday'].map(d=>[d,Array.from({length:24},(_,h)=>h===0?-1:h===23?2:0)]))}];
const scheduleCases=[];
for(const profile of profiles){const samples=[];for(let day=0;day<7;day++)for(let hour=0;hour<24;hour++){
 const c=new ref.Clock(new URLSearchParams());c.t=day*86400+hour*3600;
 const trams=new ref.SourceTrams(c),metro=new ref.SourceMetro(c),path_length=[0,1000,1320,19800,40000][hour%5];
 samples.push({t:c.t,path_length,per_hour:observe(()=>trams.perHour(profile)),target:observe(()=>trams.target({...profile,path:{length:path_length}})),opens:profile.perHour?observe(()=>metro.opens(profile)):null});
}scheduleCases.push({profile,samples});}
const malformedSamples=[];
for(const perHour of [null,false,0,'',true,[],{}, {weekday:[1]}, {...table(),weekday:[null,...Array(23).fill(0)]}, {...table(),weekday:[Infinity,...Array(23).fill(0)]}]){
 const c=new ref.Clock(new URLSearchParams()),t=new ref.SourceTrams(c),m=new ref.SourceMetro(c),line={...tram,perHour,path:{length:1000}};
 malformedSamples.push({per_hour_input:deep(perHour),tram_per_hour:observe(()=>t.perHour(line)),tram_target:observe(()=>t.target(line)),metro_per_hour:observe(()=>m.perHour(line)),metro_opens:observe(()=>m.opens(line))});
}

const jumpCases=[];
function jumps(name,initial,inputs){const c=new ref.Clock(new URLSearchParams());c.t=initial;const t=new ref.SourceTrams(c),steps=[];for(const input of inputs){c.t=input.now;t.update(input.dt);steps.push(deep({input,clock_t:t.clockT,manage_t:t.manageT,calls:t.calls.splice(0)}));}jumpCases.push({name,initial,steps});}
jumps('normal-and-strict-management',10,[{now:10,dt:0},{now:10.1,dt:.1},{now:12.1,dt:2},{now:12.10001,dt:.00001},{now:12.10001,dt:0}]);
jumps('jump-thresholds',0,[{now:120,dt:0},{now:240.00001,dt:0},{now:239,dt:0},{now:118,dt:0},{now:117,dt:121},{now:0,dt:0}]);
jumps('week-and-dt',604799,[{now:1,dt:2},{now:604799,dt:0},{now:0,dt:1},{now:604800,dt:0},{now:1209600,dt:0},{now:1209601,dt:1},{now:NaN,dt:0},{now:0,dt:NaN}]);
const progressCases=[];
for(const [initial,targets] of [[604790,[0,5,3,10,10,604810]], [0,[-1,-0,0,1,Infinity,2,NaN]]]){const c=new ref.Clock(new URLSearchParams());c.t=initial;const m=new ref.SourceMetro(c),steps=[];for(const target of targets){m.moveTo(target);steps.push(deep({target,t:m.t,clock:c.t}));}progressCases.push({initial,steps});}

const realDocuments=[];
for(const area of ['centrum_now','praha_now'])for(const kind of ['tram','metro']){
 const path=`public/data/${area}/${kind==='tram'?'lines':'metro'}.json`,raw=readFileSync(new URL(path,root),'utf8'),data=ref[kind==='tram'?'parseTramLines':'parseMetroLines'](JSON.parse(raw));
 const clock=new ref.Clock(new URLSearchParams()),trams=new ref.SourceTrams(clock),metro=new ref.SourceMetro(clock);
 const records=data.lines.map(line=>({ref:line.ref,points:(line.pts??line.path??[]).length,stops:(line.stops??line.stations).length,samples:[0,5*86400+5*3600,6*86400+23*3600,86400+12*3600].map(t=>{clock.t=t;return {t,per_hour:observe(()=>kind==='tram'?trams.perHour(line):metro.perHour(line)),opens:kind==='metro'?observe(()=>metro.opens(line)):null};})}));
 realDocuments.push({path,kind,hash:hash(raw),records});
}
const profileCases=[['opaque-lone-surrogate','{"lines":[],"extra":"\\ud800"}','json'],['opaque-overflow','{"lines":[],"extra":1e999}','json'],['deep-opaque-array','{"lines":[],"extra":'+'['.repeat(100)+'0'+']'.repeat(100)+'}','depth']].map(([name,raw,boundary])=>({name,raw,boundary,source:observe(()=>ref.parseTramLines(JSON.parse(raw))!==null)}));
writeFileSync(new URL('rust/tests/fixtures/timetables.json',root),JSON.stringify({source:'actual main parsers; actual perHour/target/opens/moveTo; actual first five Trams.update statements; motion replaced with call recording',hashes:Object.fromEntries(Object.entries(sources).map(([k,s])=>[k,hash(s)])),cases,schedule_cases:scheduleCases,malformed_samples:malformedSamples,jump_cases:jumpCases,progress_cases:progressCases,real_documents:realDocuments,profile_cases:profileCases})+'\n');
console.log(`Exported ${cases.length} source parser cases, ${scheduleCases.reduce((n,c)=>n+c.samples.length,0)} schedule samples, ${jumpCases.reduce((n,c)=>n+c.steps.length,0)} jump steps and ${realDocuments.length} real documents`);

// Execute actual source Clock/Wallet/PidRide bodies. Only UI imports and the
// non-deterministic Prague wall-clock provider are replaced for this CPU oracle.
import {readFileSync, writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url);
const sources=Object.fromEntries(['clock','money','main'].map(name=>[name,readFileSync(new URL(`src/${name}.ts`,root),'utf8')]));
const hashes=Object.fromEntries(Object.entries(sources).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
async function load(name) {
  const ast=ts.createSourceFile(name+'.ts',sources[name],ts.ScriptTarget.Latest,true);
  const body=ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>
    ts.isFunctionDeclaration(s)&&s.name?.text==='pragueNow' ? 'function pragueNow(){return {...globalThis.__pragueNow};}' : s.getText(ast)).join('\n');
  const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  return import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
}
const {Clock}=await load('clock'),m=await load('money');
const number=n=>Number.isNaN(n)?'@NaN':n===Infinity?'@Infinity':n===-Infinity?'@-Infinity':Object.is(n,-0)?'@-0':n;
const deep=v=>Array.isArray(v)?v.map(deep):typeof v==='number'?number(v):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,v])=>[k,deep(v)])):v;
const wallet=w=>deep({balance:w.balance,paid:w.paid,paid_t:w.paidT,got:w.got,got_t:w.gotT,held:w.held});
const clock=c=>deep({t:c.t,linked_time:c.linkedTime,day:c.day,hour:c.hour,minute:Math.floor((c.t%3600)/60),kind:c.kind,night:c.night});
const pid=p=>deep({state:p.state,left:p.left,on:p.on});

const clockCases=[];
function addClock(name,params,ops=[],now={day:2,sec:45123}) {
  globalThis.__pragueNow=now;
  const c=new Clock(new URLSearchParams(params)),steps=[{op:{op:'initial'},state:clock(c)}];
  for(const op of ops) {
    if(op.op==='advance')c.advance(op.value);
    if(op.op==='set_time')c.setTime(op.value);
    if(op.op==='assign')c.t=op.value;
    steps.push({op:deep(op),state:clock(c)});
  }
  clockCases.push({name,params,now,steps});
}
for(const params of [{},{night:''},{night:'false',time:''},{night:'',time:'bad'},...['1:30','01.30','99:99','24:00','23:99','0:00','001:00','1:3',' 1:30','1:30 ','1:30\n','1:30\r','1:30\r\n','1:30\u2028','１:30','1:٣٠'].map(time=>({time})),...['Monday','SUNday','sat','FRI','thuX','wed','tue','mo','Sát'].map(day=>({day}))])addClock(JSON.stringify(params),params);
addClock('week-and-night-boundaries',{day:'sun',time:'23:59'},[0,59.999,0.001,1,-1,-604800,1209600,-1209601].map(value=>({op:'advance',value})));
addClock('set-time-does-not-normalize',{day:'sat',time:'12:00'},[-1,0,21599.999,21600,79199.999,79200,86401,172800].map(value=>({op:'set_time',value})));
addClock('nonfinite-and-negative',{},[{op:'assign',value:-1},{op:'advance',value:0},{op:'assign',value:-0},{op:'assign',value:Infinity},{op:'advance',value:1},{op:'assign',value:NaN}]);

const moneyParams=[null,'',' ','\t\n','\u00a0','\ufeff','\u0085','\u200b','10000','7.9','-0','-0.1','-1','+4','01','.5','1.','1e2','1e-999','1e999','Infinity','-Infinity','+Infinity','NaN','inf','0xff','0Xff','0o77','0b101','-0xff','+0x1','0x','0b2','1_000','1e','1e+','1a','++1','1 2'];
for(const whitespace of ['\u1680','\u2000','\u2001','\u2002','\u2003','\u2004','\u2005','\u2006','\u2007','\u2008','\u2009','\u200a','\u2028','\u2029','\u202f','\u205f','\u3000'])moneyParams.push(whitespace+'19.9'+whitespace);
for(const n of [53,54,55,63,64,100,1023,1024,1025])for(const offset of [-1n,0n,1n,3n])for(const radix of [2,8,16])moneyParams.push(({2:'0b',8:'0o',16:'0x'})[radix]+((1n<<BigInt(n))+offset).toString(radix));
let seed=92831;for(let i=0;i<100;i++){seed=(Math.imul(seed,1664525)+1013904223)>>>0;moneyParams.push(`${seed}.${seed%10000}e${i%20-10}`);}
const constructors=moneyParams.map(raw=>({raw,number:number(Number(raw)),state:wallet(new m.Wallet(new URLSearchParams(raw===null?{}:{money:raw})))}));

const traces=[];
function trace(name,raw,ops) {
  const w=new m.Wallet(new URLSearchParams(raw===null?{}:{money:raw})),p=new m.PidRide(w),events=[],steps=[];
  let callback=null;
  const event=(kind,what,amount)=>{events.push(deep({kind,what,amount,state:wallet(w),ride:pid(p)}));if(callback){if('balance'in callback)w.balance=callback.balance;if('held'in callback)w.held=callback.held;}};
  w.onSpend=(what,amount)=>event('spend',what,amount);w.onEarn=(what,amount)=>event('earn',what,amount);
  for(const op of ops) {
    let result=null;callback=op.callback??null;
    const kind=op.kind===undefined?undefined:op.kind===null?m.TICKET:op.kind;
    switch(op.op) {
      case 'take':result=w.take(op.value,op.what??'test');break;
      case 'give':result=w.give(op.value,op.what??'test');break;
      case 'has':result=w.has(op.value);break;
      case 'update':w.update(op.value);break;
      case 'balance':w.balance=op.value;break;
      case 'held':w.held=op.value;break;
      case 'left':result=w.ticketLeft(op.value);break;
      case 'has_ticket':result=w.hasTicket(op.value);break;
      case 'buy':result=w.buyTicket(op.value,kind);break;
      case 'board':p.board(op.value);break;
      case 'pid_buy':result=p.buy(op.value,kind);break;
      case 'pid_update':p.update(op.value);break;
      case 'check':result=p.check(op.chance,op.roll);break;
      case 'leave':p.leave();break;
      default:throw Error(op.op);
    }
    steps.push(deep({op,result,state:wallet(w),ride:pid(p),events:events.splice(0)}));
  }
  traces.push({name,raw,steps});
}
const roundValues=[-Infinity,-100.5,-1.5,-.5000000000000001,-.5,-.49999999999999994,-0,0,.49999999999999994,.5,.5000000000000001,1.5,2.5,4503599627370495.5,4503599627370496,Number.MAX_VALUE,Infinity,NaN];
for(const value of roundValues)trace('round-'+String(value),null,[{op:'give',value},{op:'balance',value:100},{op:'take',value}]);
trace('spend-and-timers','10.9',[{op:'has',value:10.1},{op:'take',value:2.5},{op:'give',value:3.5},{op:'update',value:.5},{op:'update',value:-1},{op:'take',value:999},{op:'take',value:1},{op:'give',value:-1},{op:'update',value:10},{op:'update',value:NaN},{op:'give',value:1},{op:'update',value:NaN}]);
trace('fractional-and-negative-balance',null,[{op:'balance',value:1.25},{op:'take',value:2},{op:'balance',value:-10},{op:'take',value:2},{op:'has',value:-20}]);
trace('callbacks-before-ticket-store','100',[{op:'held',value:{from:7,minutes:30}},{op:'buy',value:22,callback:{balance:500,held:{from:1,minutes:1}}},{op:'give',value:3,callback:{balance:4}},{op:'take',value:1,callback:{balance:10}}]);
for(const kind of m.TICKETS)trace('ticket-'+kind.minutes,''+kind.price,[{op:'buy',value:604790,kind},{op:'left',value:604795},{op:'left',value:5},{op:'has_ticket',value:604790+kind.minutes*60-0.01},{op:'left',value:604790+kind.minutes*60},{op:'left',value:604790+604800},{op:'buy',value:0,kind}]);
trace('ticket-backwards-and-full-week','100',[{op:'buy',value:100},{op:'left',value:604900},{op:'left',value:99},{op:'left',value:100},{op:'held',value:{from:-20,minutes:90}},{op:'left',value:0},{op:'held',value:null},{op:'left',value:0}]);
trace('ticket-expiry-edge','100',[{op:'held',value:{from:10,minutes:30}},{op:'left',value:1809.999},{op:'has_ticket',value:1810},{op:'has_ticket',value:10}]);
trace('pid-state-flow','100',[{op:'pid_buy',value:0},{op:'board',value:0},{op:'pid_update',value:9.99},{op:'check',chance:.05,roll:.05},{op:'pid_update',value:.01},{op:'pid_buy',value:10},{op:'board',value:11},{op:'leave'},{op:'held',value:null},{op:'board',value:12},{op:'pid_update',value:11},{op:'check',chance:.05,roll:.049999},{op:'pid_buy',value:13},{op:'check',chance:1,roll:0},{op:'leave'},{op:'pid_update',value:100}]);
trace('pid-failed-pay-and-early-inspection','1',[{op:'board',value:0},{op:'pid_buy',value:0},{op:'pid_update',value:-2},{op:'check',chance:0,roll:0},{op:'check',chance:1,roll:0},{op:'board',value:3},{op:'pid_update',value:10},{op:'leave'}]);
trace('pid-callback-order','100',[{op:'board',value:0},{op:'pid_buy',value:1,callback:{balance:500}},{op:'held',value:null},{op:'board',value:2},{op:'check',chance:NaN,roll:NaN}]);

// Extract the actual three assignment RHS expressions from resumeSave, rather
// than repeating its normalization rules in this reference exporter.
const ast=ts.createSourceFile('main.ts',sources.main,ts.ScriptTarget.Latest,true),expressions={};
function find(node){if(ts.isVariableDeclaration(node)&&node.name.getText(ast)==='resume'&&node.initializer){function visit(n){if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.EqualsToken){const key={'wallet.balance':'money','health.value':'health','police.heat':'heat'}[n.left.getText(ast)];if(key)expressions[key]=n.right.getText(ast);}ts.forEachChild(n,visit);}visit(node.initializer);}else ts.forEachChild(node,find);}find(ast);
if(Object.keys(expressions).length!==3)throw Error('resume normalization expressions changed');
const resume=new Function('s','return ({'+Object.entries(expressions).map(([key,expr])=>`${key}:${expr}`).join(',')+'})');
const resumeCases=[[-3.5,0,-1],[3.99,1000,41],[0,100,40],[10000,1,0],[-0,-0,-0],[Number.MAX_VALUE,50.5,3.5],[Infinity,NaN,-Infinity]].map(([money,health,heat])=>deep({input:{money,health,heat},expected:resume({money,health,heat})}));
const constants=deep(Object.fromEntries(['START_MONEY','TICKETS','TICKET','GRACE','FINE','FINE_LATE','CHECK_STOP','CHECK_METRO','DECIDE'].map(k=>[k,m[k]])));
writeFileSync(new URL('rust/tests/fixtures/clock-money.json',root),JSON.stringify({source:'actual Clock/Wallet/PidRide classes; injected Prague now; actual resumeSave assignment RHS; @ tags preserve nonfinite/signed-zero numeric observations',hashes,constants,clock_cases:clockCases,constructors,traces,rounding:roundValues.map(value=>deep({value,expected:Math.round(value)})),resume_cases:resumeCases})+'\n');
console.log(`Exported ${clockCases.length} clock cases, ${constructors.length} money constructors, ${traces.reduce((n,t)=>n+t.steps.length,0)} wallet/PID steps, ${resumeCases.length} resume cases`);

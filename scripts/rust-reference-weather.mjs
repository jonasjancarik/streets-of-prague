// Actual Season and Weather classes; CPU state/shader writes observed without a game.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),seasonSource=readFileSync(new URL('src/season.ts',root),'utf8'),weatherSource=readFileSync(new URL('src/weather.ts',root),'utf8');
const ast=ts.createSourceFile('weather.ts',weatherSource,ts.ScriptTarget.Latest,true);
const names=['KINDS','CLEAR','LOOK','NAMES','STRIKES','FLICKER','CHANCES','MIST_ROLLED','CLEAR_CHANCES','CHANGE','LIVE_CHANGE','LIVE_EVERY','LIVE_LASTS','WETTING','DRYING','SETTLING','MELTING','TRAFFIC','MOST','CLEARING','COVERING','trafficAt','automaticWeather'];
const vars=ast.statements.flatMap(n=>ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):[]).join('\n');
const klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Weather');if(!klass)throw Error('source Weather moved');
const body=`${seasonSource}\nconst WET={value:0},SNOW={value:0},STREET_SNOW={value:0},RAIN={value:0},BARE={value:0},WEATHER_DETAIL={value:1},SEASON={value:{set(){}}},shareGroundSeason=()=>{},bannerSeason=()=>{},t=s=>s;${vars}\n${klass.getText(ast)}\nreturn {Season,Weather,SEASONS};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const seasons=[];for(const day of [...Array.from({length:365},(_,i)=>i+1),59.99999999999999,60.00000000000001,151.5,243.5,334.5]){
 const {Season,SEASONS}=new Function('Math','Date',js)(Math,Date),s=new Season(new URLSearchParams({date:'1'}));s.day=day;seasons.push({day,name:s.name,leaf:s.leaf,turn:s.turn,blossom:s.blossom,festive:s.festive,fresh:s.fresh,dry:s.dry,cold:s.cold,shares:SEASONS.map(k=>s.shares()[k])});
}
const cases=[];
function add(name,day,asked,uniform,ops,clock=36000){
 let wall=1234567890000,seed=true,used=0;const draws=Array.from({length:2048},(_,i)=>((i*37+11)%1000)/1000);
 const math=Object.create(Math);math.random=()=>{if(seed){seed=false;return uniform;}if(used===draws.length)throw Error('ambient random exhausted');return draws[used++];};
 const {Season,Weather}=new Function('Math','Date',js)(math,{now:()=>wall}),season=new Season(new URLSearchParams({date:String(day)})),w=new Weather(new URLSearchParams(asked?{weather:asked}:{}),clock,season);
 const snap=result=>({kind:w.kind,fixed:w.fixed,live:w.live,now:{...w.now},live_until:w.liveUntil,next:w.next,last:w.lastT,flash_age:Number.isFinite(w.flashT)?w.flashT:null,used,result:result??null});
 const input={day,asked,clock,wall,seed:Math.floor(uniform*2147483646)+1,draws},initial=snap(),steps=[];
 for(const original of ops){const op={...original};let result=null;if(op.day!==undefined)season.set(op.day);if(op.wall!==undefined)wall=op.wall;
  if(op.op==='update'){const real=op.real??op.dt;wall+=real*1000;clock=op.clock??((clock+op.dt)%604800);Object.assign(op,{real,clock,wall});w.update(op.dt,clock,real);}
  else if(op.op==='set')w.set(op.kind,!!op.instant);
  else if(op.op==='begin')w.begin(op.kind,clock,!!op.live);
  else if(op.op==='follow')result=w.follow(op.kind);
  else if(op.op==='fixed')w.fixed=op.value;
  else if(op.op==='cycle')w.cycle();
  else if(op.op==='preview')result=w.preview(clock,season);
  else throw Error('unknown weather operation');steps.push({op,state:snap(result)});
 }
 cases.push({name,input,initial,steps});
}
for(const kind of ['clear','cloudy','rain','storm','mist','snow'])add('fixed-'+kind,196,kind,.123456,Array.from({length:100},(_,i)=>({op:'update',dt:[1/30,1/60,1/120,.05,1,10][i%6],real:.05})));
const transitions=[{op:'set',kind:'snow'},...Array.from({length:40},()=>({op:'update',dt:1})),{op:'set',kind:'snow',instant:true},{op:'update',dt:.05,clock:2*86400+7*3600},{op:'update',dt:1,clock:2*86400+10*3600},{op:'set',kind:'clear'},...Array.from({length:60},()=>({op:'update',dt:20,real:.05})),...Array.from({length:6},()=>({op:'cycle'}))];
add('snow-clouds-clear-thaw-jumps',15,'clear',.25,transitions);
for(const day of [1,110,196,293,365])for(const uniform of [0,.25,.9999999999])add('automatic-'+day+'-'+uniform,day,null,uniform,[{op:'preview'},...Array.from({length:60},(_,i)=>({op:'update',dt:600,real:.05,...(i===30?{clock:2}:{}),...(i===40?{day:196}:{})}))],604700);
add('live-follow-expiry-fixed',110,'clear',.5,[{op:'begin',kind:'rain',live:true},{op:'follow',kind:'mist'},{op:'update',dt:30,real:.05},{op:'follow',kind:'storm'},...Array.from({length:12},()=>({op:'update',dt:30,real:.05})),{op:'update',dt:1,real:.05,wall:1234567890000+46*60000},{op:'set',kind:'snow',instant:true},{op:'follow',kind:'clear'},{op:'begin',kind:'snow',live:true},{op:'update',dt:10},{op:'fixed',value:false},{op:'update',dt:.05},{op:'cycle'}]);
const hashes={season:createHash('sha256').update(seasonSource).digest('hex'),weather:createHash('sha256').update(weatherSource).digest('hex')};
writeFileSync(new URL('rust/tests/fixtures/weather.json.gz',root),gzipSync(JSON.stringify({hashes,seasons,cases})));
console.log(`Source weather: ${seasons.length} season observations, ${cases.length} weather traces / ${cases.reduce((n,c)=>n+c.steps.length,0)} operations`);

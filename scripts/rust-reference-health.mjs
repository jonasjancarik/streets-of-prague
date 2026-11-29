// Execute actual Health class and main.ts damage-guard/resume expressions.
// Does not import tracers/three.js or run the game.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url);
const sources=Object.fromEntries(['guns','main'].map(name=>[name,readFileSync(new URL(`src/${name}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([name,text])=>[name,ts.createSourceFile(name+'.ts',text,ts.ScriptTarget.Latest,true)]));
const constants=ast.guns.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>['MAX_HEALTH','HEAL_AFTER','HEAL_RATE'].includes(d.name.getText(ast.guns))).map(d=>'const '+d.getText(ast.guns)+';'):[]).join('\n');
const health=ast.guns.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='Health').getText(ast.guns);
let guard,resume;
function find(node){
 if(ts.isVariableDeclaration(node)&&node.name.getText(ast.main)==='hurt'&&ts.isArrowFunction(node.initializer)){
   const statement=node.initializer.body.statements?.[0];
   if(ts.isIfStatement(statement)&&ts.isBinaryExpression(statement.expression)&&statement.expression.operatorToken.kind===ts.SyntaxKind.AmpersandAmpersandToken)guard=statement.expression.left.getText(ast.main);
 }
 if(ts.isVariableDeclaration(node)&&node.name.getText(ast.main)==='resume'&&node.initializer){
   function visit(n){if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.EqualsToken&&n.left.getText(ast.main)==='health.value')resume=n.right.getText(ast.main);ts.forEachChild(n,visit);}visit(node.initializer);
 }
 ts.forEachChild(node,find);
}find(ast.main);
if(!guard||!resume)throw Error('main health expressions changed');
const body=`${constants}\n${health}\nfunction allowed(testkit,wastedT){return ${guard};}\nfunction resumeHealth(health,s){health.value=${resume};}\nexport {Health,MAX_HEALTH,HEAL_AFTER,HEAL_RATE,allowed,resumeHealth};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const ref=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
const number=n=>Number.isNaN(n)?'@NaN':n===Infinity?'@Infinity':n===-Infinity?'@-Infinity':Object.is(n,-0)?'@-0':n;
const deep=v=>typeof v==='number'?number(v):Array.isArray(v)?v.map(deep):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,v])=>[k,deep(v)])):v;
const state=h=>deep({value:h.value,quiet:h.quiet,flash:h.flash,dead:h.dead});
const cases=[];
function add(name,ops){const h=new ref.Health(),steps=[{op:{op:'initial'},result:null,state:state(h)}];for(const op of ops){let result=null;switch(op.op){case'hurt':result=h.hurt(op.value);break;case'update':h.update(op.value);break;case'reset':h.reset();break;case'assign':Object.assign(h,op.value);break;case'resume':ref.resumeHealth(h,{health:op.value});break;default:throw Error(op.op);}steps.push(deep({op,result,state:state(h)}));}cases.push({name,steps});}
add('strict-heal-delay-and-full-crossing-frame',[{op:'hurt',value:50},{op:'update',value:6.9},{op:'update',value:.1},{op:'update',value:.01},{op:'update',value:2},{op:'update',value:100}]);
add('large-step-heals-entire-step',[{op:'hurt',value:90},{op:'update',value:8}]);
add('repeated-hit-resets-quiet',[{op:'hurt',value:10},{op:'update',value:6},{op:'hurt',value:.25},{op:'update',value:1.5},{op:'hurt',value:0},{op:'hurt',value:-4},{op:'update',value:5.5},{op:'update',value:.01}]);
add('death-is-notified-once-and-flash-decays',[{op:'hurt',value:99.5},{op:'hurt',value:.5},{op:'hurt',value:10},{op:'update',value:.25},{op:'update',value:100},{op:'reset'},{op:'update',value:1}]);
add('flash-stacks-and-clamps',[.1,.1,.1,.1,100].map(value=>({op:'hurt',value})));
add('negative-dt-retains-source-behavior',[{op:'hurt',value:40},{op:'update',value:-1},{op:'update',value:9},{op:'update',value:-.5},{op:'assign',value:{quiet:8,flash:0}},{op:'update',value:-.1}]);
for(const value of [-Infinity,-1,-0,0,.001,1,40,100,1000,Infinity,NaN])add('points-'+String(value),[{op:'hurt',value},{op:'update',value:.1},{op:'hurt',value:1}]);
for(const value of [-Infinity,-1,-0,0,.625,7,7.000000000000001,Infinity,NaN])add('dt-'+String(value),[{op:'hurt',value:50},{op:'update',value},{op:'update',value:0}]);
for(const value of [-1,-0,0,.1,1,99.5,100,101,Infinity,-Infinity,NaN])add('resume-'+String(value),[{op:'hurt',value:10},{op:'update',value:1},{op:'resume',value},{op:'update',value:.1}]);
add('resume-does-not-reset-transients',[{op:'assign',value:{value:0,quiet:13,flash:.9}},{op:'resume',value:50},{op:'update',value:1}]);
add('public-field-source-boundaries',[{op:'assign',value:{value:-1,quiet:3,flash:-1}},{op:'hurt',value:5},{op:'update',value:-1},{op:'assign',value:{value:150,quiet:8,flash:2}},{op:'update',value:0}]);
const guards=[];
for(const testkit of [null,{},{unhurt:false},{unhurt:true}])for(const wasted_t of [-Infinity,-1,-0,0,1,Infinity,NaN])guards.push(deep({testkit,wasted_t,expected:ref.allowed(testkit,wasted_t)}));
writeFileSync(new URL('rust/tests/fixtures/health.json',root),JSON.stringify({source:'actual guns.ts Health class and constants; actual main.ts hurt guard and resume health RHS',hashes:Object.fromEntries(Object.entries(sources).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')])),constants:{MAX_HEALTH:ref.MAX_HEALTH,HEAL_AFTER:ref.HEAL_AFTER,HEAL_RATE:ref.HEAL_RATE},cases,guards})+'\n');
console.log(`Exported ${cases.length} health traces / ${cases.reduce((n,c)=>n+c.steps.length,0)} observations and ${guards.length} damage guards`);

// Production-only actual kerb caller + Source CPU Canvas, no game or GPU.
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import ts from 'typescript';
import {chromium} from 'playwright';
export function sourceKerbProducer(root,observeSource){
 const ast=p=>{const path=resolve(root,p),s=readFileSync(path,'utf8');observeSource(path);return ts.createSourceFile(p,s,ts.ScriptTarget.Latest,true);};
 const named=(a,names)=>a.statements.filter(n=>names.includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>names.includes(d.name.getText(a)))).map(n=>n.getText(a)).join('\n');
 const compile=s=>ts.transpileModule(s.replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
 const kerb=ast('src/kerbDrop.ts'),tiles=ast('src/tiles.ts'),geo=ast('src/map/geo.ts'),parking=ast('src/parking.ts');
 const program=compile(kerb.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>n.getText(kerb)).join('\n'));
 const recipeProgram=compile(named(ast('src/map/railBed.ts'),['railFootprint'])+named(geo,['hash'])+named(parking,['inRing'])+named(tiles,['withPatches','patios','PLOT_DRY','PATIO']));
 let caller;function visit(n){if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)&&n.expression.name.text==='run'&&n.arguments[0]?.text==='kerbs')caller=n.arguments[1].getText(tiles);ts.forEachChild(n,visit);}visit(tiles);
 if(!caller)throw Error('actual Source kerb caller absent');
 const recipe=new Function('t','tin','LOWERED','crossingInfo','clipped',recipeProgram+`;return ${caller};`);let browser,page;
 return{
  async prepare(tile){
   const input=recipe(tile,tile.nativeTerrain,true,undefined,[]);input.lowered=tile.nativePaint?.lowered??[];if(input.low.reduce((n,p)=>n+p.reduce((n,r)=>n+r.length,0),0)>131072)throw Error('Source passage kerb input bound');
   if(!browser){browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});page=await browser.newPage();await page.goto('about:blank');await page.route('**/*',r=>r.abort());}
   const result=await page.evaluate(({program,input})=>{const api=new Function(program+';return {kerbDrop};')();const k=api.kerbDrop(input.box,input.low,input.joins,input.lowered);const pack=a=>{let s="";for(let i=0;i<a.length;i+=16384)s+=String.fromCharCode(...a.subarray(i,i+16384));return btoa(s)};return k?{...k,drop:pack(k.drop),fade:k.fade?{...k.fade,cells:pack(k.fade.cells)}:null}:null;},{program,input});
   return result?{...result,drop:Buffer.from(result.drop,'base64'),fade:result.fade?{...result.fade,cells:Buffer.from(result.fade.cells,'base64')}:null}:null;
  },
  async close(){if(browser){await browser.close();browser=page=undefined;}}
 };
}

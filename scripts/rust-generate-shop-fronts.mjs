// Print Source's seven levels offline. No browser or platform fonts required at runtime.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {createHash} from 'node:crypto';
import {deflateSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root),'utf8').replace(/\r\n/g,'\n'),hash=b=>createHash('sha256').update(b).digest(),hex=b=>hash(b).toString('hex');
const source=read('src/facadeFinishes.ts'),ast=ts.createSourceFile('facadeFinishes.ts',source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const printer=ast.statements.filter(s=>ts.isFunctionDeclaration(s)?s.name?.text==='shopLetters':ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(ast)==='SIGN_WORDS')).map(s=>s.getText(ast)).join('\n');
assert(printer.includes('function shopLetters()')&&printer.includes('export const SIGN_WORDS'));
const shops=process.argv[2];
assert(shops,'supply --banners or path to shops.json');
const entry=ts.transpileModule(read('src/shopSigns.ts').replace("import { SIGN_WORDS } from './facadeFinishes.ts';",ast.statements.find(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(ast)==='SIGN_WORDS')).getText(ast))+`
const captures=[];
const copier={copyTextureToTexture(t){
 const c=t.image,b=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
 let s=''; for(let i=0;i<b.length;i+=32768)s+=String.fromCharCode(...b.subarray(i,i+32768));
 captures.push(btoa(s));
}};
globalThis.exportSigns=(args)=>{
 captures.length=0;
 if(args){const slot=acquire(...args);if(!slot)throw Error('slot');release(slot);}
 else setSignRenderer(copier);
 return captures;
};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const three=new URL(import.meta.resolve('three')),modules=new Map([['/entry.js',entry],['/three.js',readFileSync(three,'utf8')],['/three.core.js',readFileSync(new URL('./three.core.js',three),'utf8')]]);
let browser;try{
 browser=await chromium.launch({channel:'chrome',headless:true,timeout:30000,args:['--disable-gpu','--disable-software-rasterizer','--disable-background-networking']});
 const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=new URL(r.request().url());assert.equal(u.origin,'http://source-signs.invalid');if(u.pathname==='/')return r.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset="utf-8"><script type="importmap">{"imports":{"three":"/three.js"}}</script><script type="module" src="/entry.js"></script>'});if(u.pathname==='/favicon.ico')return r.fulfill({status:204,body:''});assert(modules.has(u.pathname));return r.fulfill({contentType:'text/javascript; charset=utf-8',body:modules.get(u.pathname)});});
 await page.goto('http://source-signs.invalid/',{waitUntil:'domcontentloaded',timeout:30000});await page.waitForFunction(()=>typeof globalThis.exportSigns==='function',undefined,{timeout:30000});
 await page.evaluate(()=>document.fonts.ready.then(()=>true));
 async function print(args){
  const levels=await page.evaluate(a=>globalThis.exportSigns(a),args);
  assert.equal(levels.length,args?7:35);
  const bytes=Buffer.concat(levels.map((v,i)=>{const b=Buffer.from(v,'base64');assert.equal(b.length,262144>>(2*(i%7)));return b;}));
  return bytes;
 }
 const banners=await print(null);
 if(shops==='--banners'){
  writeFileSync(new URL('rust/assets/shop-banners-v1.bin',root),banners);
  console.log(hex(banners),banners.length);
 }else{
  const {trades,names=[],shops:rows}=JSON.parse(readFileSync(shops,'utf8'));
  const table=JSON.parse(read('rust/assets/close-facade-data-v1.json')).trades;
  const dir=join(dirname(shops),'native-frontage-art');mkdirSync(dir,{recursive:true});
  const seen=new Set();
  for(const [i,row] of rows.entries()){
   const name=names[row[5]]?.replace(/\s+/g,' ').trim();
   if(!name||!trades[row[4]])continue;
   const args=[name,table[trades[row[4]]]?.[1]??-1,row[6]??-1];
   const key=args.join('|');if(seen.has(key))continue;seen.add(key);
   const pixels=await print(args);
   writeFileSync(join(dir,(i+1)+'.bin'),Buffer.concat([hash(pixels),deflateSync(pixels)]));
  }
  console.log('Printed',seen.size,'named shop signs');
 }
}finally{if(browser)await browser.close();}

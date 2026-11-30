// One actual source-carriageway comparison for the CPU stop-placement probe.
// No browser, Canvas, GPU, game instance, network request or playback.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const directory=resolve(process.argv[2]??'.codex-attachments/nearby-stop-probe-1');
const report=JSON.parse(readFileSync(join(directory,'report.json')));
const root=resolve(import.meta.dirname,'..');
const source=readFileSync(join(root,'src/carriageway.ts'),'utf8');
const ast=ts.createSourceFile('carriageway.ts',source,ts.ScriptTarget.Latest,true);
const paint=ast.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name?.text==='paint');
assert(paint,'source carriageway paint moved');
const actual=new Function(ts.transpileModule(`const RES=2;\n${paint.getText(ast)}\nreturn paint;`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)();
const metadata=readFileSync(join(report.world,'tiles/4_8.json'));
const tile=JSON.parse(metadata);
assert(tile.roads&&tile.areas,'actual required source fields absent');
const landmarks=JSON.parse(readFileSync(join(report.world,'landmarks.json')));
assert(!landmarks.some(l=>l.name==='hus'&&l.tiles.includes('4_8')),'effective Hus source selection must be provided first');
const polys=['road','sett','dirt'].flatMap(k=>tile.roads[k]??[]).concat(tile.areas.parking??[],tile.roads.trambed??[]);
const expected=actual(tile.box,polys),native=readFileSync(join(directory,'carriageway.bin'));
assert.equal(expected.w*expected.h,native.length);
assert.deepEqual(native,Buffer.from(expected.cells),'actual source carriageway raster mismatch');
const hash=b=>createHash('sha256').update(b).digest('hex');
assert.equal(hash(native),Buffer.from(report.carriageway_sha256).toString('hex'));
const evidence={source:'actual carriageway.ts paint and actual main road+sett+dirt+parking+trambed groups; NativeKnown world support remains separately scoped',
  hashes:{source:hash(source),tile:hash(metadata),mask:hash(native)},width:expected.w,height:expected.h,cells:native.length,marked:expected.cells.reduce((n,v)=>n+v,0),equal:true};
writeFileSync(join(directory,'source-carriageway.json'),JSON.stringify(evidence,null,2));
console.log(JSON.stringify(evidence,null,2));

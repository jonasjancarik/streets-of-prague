// One actual source-data diagnostic. CPU Canvas only; no game, GPU, network or cache output.
import assert from 'node:assert/strict';
import ts from 'typescript';
import { chromium } from 'playwright';
import { readFileSync as read, writeFileSync as write, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
const root = fileURLToPath(new URL('../', import.meta.url)), hash = b => createHash('sha256').update(b).digest('hex'), src = p => read(resolve(root, p), 'utf8'), ast = p => ts.createSourceFile(p, src(p), ts.ScriptTarget.Latest, true), compile = (nodes, a) => ts.transpileModule(nodes.map(n => n.getText(a)).join('\n').replaceAll('export ', ''), { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None } }).outputText, named = (a, names) => a.statements.filter(n => names.includes(n.name?.text) || ts.isVariableStatement(n) && n.declarationList.declarations.some(d => names.includes(d.name.getText(a))));
const tileBytes = read(resolve(root, 'public/data/ujezd_now/tiles/2_1.json')), t = JSON.parse(tileBytes), tiles = ast('src/tiles.ts'), kerbAst = ast('src/kerbDrop.ts'), geo = ast('src/map/geo.ts'), parking = ast('src/parking.ts');
assert(tileBytes.length <= 16 * 1024 * 1024 && t.roads && t.areas);
const recipeProgram = compile(named(geo, ['hash']), geo) + compile(named(parking, ['inRing']), parking) + compile(named(tiles, ['withPatches', 'patios', 'PLOT_DRY', 'PATIO']), tiles);
let caller;
function visit(n) { if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && n.expression.name.text === 'run' && n.arguments[0]?.text === 'kerbs')
    caller = n.arguments[1].getText(tiles); ts.forEachChild(n, visit); }
visit(tiles);
assert(caller);
const recipe = new Function('t', recipeProgram + ';return ' + caller + ';')(t), kernelProgram = compile(kerbAst.statements.filter(n => !ts.isImportDeclaration(n)), kerbAst);
assert(recipe.box.length === 4 && recipe.box.every(Number.isFinite));
const rasterCells=Math.ceil((recipe.box[2]-recipe.box[0])*4)*Math.ceil((recipe.box[3]-recipe.box[1])*4);
assert(rasterCells>0&&rasterCells<=1024*1024);
assert(recipe.low.length+recipe.joins.length<=4096);
assert([...recipe.low,...recipe.joins].flat(2).length<=262144);
let browser, observed;
try {
    browser = await chromium.launch({ channel: 'chrome', headless: true, timeout: 30000, args: ['--disable-gpu', '--disable-software-rasterizer', '--disable-background-networking'] });
    assert.equal(browser.version(), '158.0.8127.89');
    const page = await browser.newPage();
    await page.goto('about:blank');
    await page.route('**/*', r => r.abort());
    observed = await page.evaluate(({ program, input }) => { const k = new Function(program + ';return kerbDrop;')()(input.box, input.low, input.joins); if (!k)
        throw Error('actual declared kerb producer unavailable'); const b64 = a => { let s = ''; for (let i = 0; i < a.length; i += 32768)
        s += String.fromCharCode(...a.subarray(i, i + 32768)); return btoa(s); }; return { ...k, drop: b64(k.drop), fade: k.fade ? { ...k.fade, cells: b64(k.fade.cells) } : null }; }, { program: kernelProgram, input: recipe });
    observed.browser = browser.version();
}
finally {
    if (browser)
        await browser.close();
}
assert(observed.drop.length<=2*1024*1024&&(!observed.fade||observed.fade.cells.length<=2*1024*1024));
globalThis.auditKerb = { ...observed, drop: new Uint8Array(Buffer.from(observed.drop, 'base64')), fade: observed.fade ? { ...observed.fade, cells: new Uint8Array(Buffer.from(observed.fade.cells, 'base64')) } : null };
assert.equal(globalThis.auditKerb.drop.length,rasterCells);
const sf = ast('src/streetFacades.ts'), owner = sf.statements.find(n => ts.isClassDeclaration(n) && n.name?.text === 'StreetFacades'), method = owner.members.find(n => n.name?.getText(sf) === 'refoot');
assert(method?.body);
const refootCode = ts.transpileModule('function refoot(w:any)' + method.body.getText(sf), { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None } }).outputText;
globalThis.auditRefoot = new Function(refootCode + ';return refoot;')();
const raw = src('scripts/rust-prepare-facade-route.mjs');
let program = raw.replace(/from (['"])([^'"]+)\1/g, (_, q, s) => 'from ' + JSON.stringify(s.startsWith('.') ? pathToFileURL(resolve(root, 'scripts', s)).href : import.meta.resolve(s)));
program = program.replace("const root=fileURLToPath(new URL('../',import.meta.url)),args=process.argv.slice(2);", 'const root=' + JSON.stringify(root) + ',args=' + JSON.stringify(['--data', resolve(root, 'public/data/ujezd_now'), '--out', resolve(root, '.codex-attachments/facade-foot-shade/NO-CACHE-WRITE'), '--tile', '2_1', '--point', '2.7,-184', '--reach', '84', '--groups', '128', '--budget-mib', '48']) + ';');
program = program.replaceAll('fileURLToPath(import.meta.url)', JSON.stringify(resolve(root, 'scripts/rust-prepare-facade-route.mjs')));
program = program.replaceAll('import.meta.resolve(name)', '({delaunator:' + JSON.stringify(import.meta.resolve('delaunator')) + ',"@kninnug/constrainautor":' + JSON.stringify(import.meta.resolve('@kninnug/constrainautor')) + '})[name]');
const seam = ' // Connected components share original triangles:';
assert(program.includes(seam));
const audit = `
 const runtimeGround=Object.assign({},ground,{kerbs:globalThis.auditKerb});
 const gAt=new Function(...Object.keys(deps),code+';return groundAt;')(...Object.values(deps))(runtimeGround);
 const query=[],pointGround=(x,y)=>{if(x<meta.box[0]||y<meta.box[1]||x>=meta.box[2]||y>=meta.box[3])throw Error('actual neighboring world-ground input required: '+x+','+y);const h=gAt(x,y);if(!Number.isFinite(h))throw Error('actual Source full ground unavailable');query.push({x,y,h});return h;};
 const nearest=geometry=>{let best=null;for(let i=0;i<geometry.footShade.length;i+=12){const t=Array.from(geometry.footShade.slice(i,i+12)),p=[0,0,0];for(let v=0;v<3;v++)for(let a=0;a<3;a++)p[a]+=t[v*4+a]/3;const distance=Math.hypot(p[0]-2.7,p[2]-184);if(!best||distance<best.distance)best={distance,position:p,triangle:t};}return best;};
 let chosen=null;for(const g of groups){if(!g.near)continue;const before=walls.buildStreetWall(built,skyValues,g.tris);if(!before)continue;const old=nearest(before);if(!old||Math.abs(old.distance-5.206928298211566)>.0001)continue;const geometry=new THREE.BufferGeometry();geometry.setAttribute('position',new THREE.BufferAttribute(built.position,3));geometry.setAttribute('facade',new THREE.BufferAttribute(built.facade,4));const snapshots=Array.from(g.tris,t=>[t,built.facade[t*12+1]]);globalThis.auditRefoot.call({groundAt:pointGround},{src:{base:{geometry}},tris:g.tris});const after=walls.buildStreetWall(built,skyValues,g.tris);const fresh=nearest(after);chosen={before:old,after:fresh,triangles:g.tris.length,changed:snapshots.map(([t,y])=>({triangle:t,shift:built.facade[t*12+1]-y})).filter(s=>s.shift!==0),source_ground_at_center:pointGround(old.position[0],-old.position[2]),current_source_ground:old.triangle.filter((_,i)=>i%4!==3).reduce((a,_,i,arr)=>i%3?a:(a.push(pointGround(arr[i],-arr[i+2])),a),[]),new_source_ground:fresh.triangle.filter((_,i)=>i%4!==3).reduce((a,_,i,arr)=>i%3?a:(a.push(pointGround(arr[i],-arr[i+2])),a),[]),query};break;}
 if(!chosen)throw Error('exact previous source strip not found');globalThis.auditResult={chosen,actual_ground_profile:{tin:!!ground.tin,magistrala:meta.magistrala??null,kerbs:true,bridge_underpass:runtimeGround.underpass??null},source_hashes:sources,input_hashes:inputs};throw globalThis.auditDone;
`;
program = program.slice(0, program.indexOf(seam)) + audit + '}\n';
globalThis.auditDone = Symbol('finished-source-audit');
try {
    await import('data:text/javascript;base64,' + Buffer.from(program).toString('base64'));
}
catch (e) {
    if (e !== globalThis.auditDone)
        throw new Error('Actual source ground audit: ' + e.message);
}
const surfaceAst = ast('src/surface.ts'), depth = named(surfaceAst, ['GROUND_DEPTH_DROP']);
assert.equal(depth.length, 1);
const depthDrop = Number(depth[0].declarationList.declarations.find(d => d.name.getText(surfaceAst) === 'GROUND_DEPTH_DROP').initializer.getText(surfaceAst));
assert.equal(depthDrop, .3);
const surfaces = src('src/surface.ts');
assert(surfaces.includes('depth.position.y = -GROUND_DEPTH_DROP;') && surfaces.includes('depthWrite: false'));
const result = { version: 1, source_depth_policy: { depth_drop: depthDrop, source_sha256: hash(surfaces), shade_above_depth_at_source_face_center: globalThis.auditResult.chosen.after.position[1] - (globalThis.auditResult.chosen.source_ground_at_center - depthDrop) }, ...globalThis.auditResult, browser: observed.browser, kerb_sha256: hash(globalThis.auditKerb.drop), tile_sha256: hash(tileBytes), refoot_sha256: hash(method.getText(sf)), source_recipe_sha256: hash(caller), source_ground_sha256: hash(src('src/terrain.ts')), scope: 'Actual Source runtime refoot and complete current tile sampler at the reported Ujezd2_1 strip. NO cache writes; ordinary ground-depth/render contract differs.' };
assert.deepEqual(result.chosen.before,result.chosen.after,'reported wall refoot changed; reevaluate dependency');
assert.deepEqual(result.chosen.changed,[]);
assert.equal(result.actual_ground_profile.tin,false);
assert.equal(result.actual_ground_profile.magistrala,null);
assert.equal(result.actual_ground_profile.bridge_underpass,null);
const nativeBytes=read(resolve(root,'.codex-attachments/facade-foot-shade/ground-probe.json'));
assert(nativeBytes.length<=256*1024);
const native=JSON.parse(nativeBytes),identity=Buffer.alloc(161);identity[0]=1;
for(const [i,path]of ['tiles/2_1.json','tiles/2_1.height.bin.gz','tiles/2_1.ipr.bin.gz'].entries()){
 const h=result.input_hashes[path];assert(/^[a-f0-9]{64}$/.test(h));Buffer.from(h,'hex').copy(identity,1+i*32);
}
const digest=[...createHash('sha256').update(identity).digest()];
assert.equal(native.length,2);
for(const [i,profile]of native.entries()){
 assert.equal(profile.r1_capture_requested,i===1);assert.equal(profile.physics_error,null);assert.deepEqual(profile.source_digest,digest);
 for(let k=0;k<3;k++){
  assert.deepEqual(profile.samples[k].point,result.chosen.before.triangle.slice(k*4,k*4+3));
  assert.equal(profile.samples[k].support,result.chosen.current_source_ground[k],'actual Source/native support differs');
 }
}
result.native_report_sha256=hash(nativeBytes);result.source_digest=digest;result.source_native_vertex_support_exact=true;
mkdirSync(resolve(root,'.codex-attachments/facade-foot-shade'),{recursive:true});
write(resolve(root, '.codex-attachments/facade-foot-shade/source-ground-depth-audit.json'), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ before: result.chosen.before, after: result.chosen.after, changed: result.chosen.changed, current_source_ground: result.chosen.current_source_ground, new_source_ground: result.chosen.new_source_ground, browser: result.browser }));

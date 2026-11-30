// CPU-only blank Canvas qualification. Never launches the game or a GPU context.
// Requires the separately compiled scalar adapter; that adapter is source-derived
// arithmetic, not instrumentation of Blink internals. Chrome pixels are separate.
import {readFileSync, writeFileSync} from 'node:fs';
import {gzipSync, gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {chromium} from 'playwright';
import ts from 'typescript';

const root = new URL('../', import.meta.url);
const boundaryOnly = process.argv.includes('--boundary-fixture');
const hash = b => createHash('sha256').update(b).digest('hex');
const scalarExe = process.argv[process.argv.indexOf('--scalar-exe') + 1];
if (!process.argv.includes('--scalar-exe') || !scalarExe) throw Error('--scalar-exe required');
const sourceFiles = ['src/map/geo.ts', 'src/map/furniture.ts'];
const sources = Object.fromEntries(sourceFiles.map(p => [p, readFileSync(new URL(p, root), 'utf8')]));
const furniture = ts.createSourceFile(sourceFiles[1], sources[sourceFiles[1]], ts.ScriptTarget.Latest, true);
const found = [];
function visit(n) {
  if (ts.isVariableDeclaration(n) && n.name.getText(furniture) === 'circle' && n.initializer && n.getText(furniture).includes('ctx.arc')) found.push(n);
  ts.forEachChild(n, visit);
}
visit(furniture);
if (found.length !== 1) throw Error('source circle extraction changed');
const circle = `const ${found[0].getText(furniture)};`;
const parent = found[0].parent.parent.parent;
const treeLoop = parent.statements.find(n => ts.isForStatement(n) && n.getText(furniture).includes('trees.matrices.subarray'));
const reservedLoop = parent.statements.find(n => ts.isForStatement(n) && n.getText(furniture).includes('d.reserved.length'));
if (!treeLoop || !reservedLoop) throw Error('source circle loops changed');
const geoAst = ts.createSourceFile(sourceFiles[0], sources[sourceFiles[0]], ts.ScriptTarget.Latest, true);
const geo = geoAst.statements.find(n => ts.isClassDeclaration(n) && n.name.text === 'Geo').getText(geoAst).replace('export ', '');
const program = ts.transpileModule(`${geo}\n${circle}\nif (trees) {${treeLoop.getText(furniture)}}\n${reservedLoop.getText(furniture)}`, {compilerOptions:{target:ts.ScriptTarget.ES2022, module:ts.ModuleKind.None}}).outputText;
// Synthetic commands use that SAME source circle closure, with Geo chosen so
// source x/y have intuitive device positions. Record actual emitted f64 args.
const base = {size:[64,64], origin:[0,0]};
const cases = [];
function add(name, commands, red=120, extra={}) {cases.push({name, geo:base, scale:1, red, commands:commands.map(([u,v,r])=>[u,64-v,r]), ...extra});}
const radii = [-1, -Number.MIN_VALUE, -0, 0, Number.MIN_VALUE, 0.125, 0.5, 0.9999999701976775, 0.9999999701976776, 1, 1.0000000596046448, 1.6, 2, 4, 7.3, 16, 42.2];
for (const red of [40,80,120,255]) for (const r of radii) add(`radius:${r}:red:${red}`, [[32.25,31.75,r]], red);
for (const r of [1,1.6,4,7.3,42.2]) for (const [u,v] of [[0,0],[-r,32],[r,32],[64-r,32],[64+r,32],[32,0],[32,64],[31.999999,32.000001],[32.125,32.375],[32.5,32.5],[32.75,32.25]]) add(`clip:${r}:${u}:${v}`, [[u,v,r]]);
for (const d of [-1e-6,0,1e-6]) for (const r of [1,4,16]) add(`tangent:${r}:${d}`, [[32-r+d,32,r],[32+r,32,r]], 80);
for (const x of [0.1,1/3,1024.00006,4096.00025,8191.9995]) add(`float-rectangle:${x}`, [[x,32.000001,1.6]]);
// Explicit ordered red fill / line / black circle / fill commands: these are
// diagnostics of composition, not a claim of full furnitureSpots readiness.
add('ordered:stroke-then-circles', [[20.2,22.4,7.3],[27.3,23.1,4]], 120, {ordered:true});
add('ordered:circle-then-red-fill', [[31.125,31.875,7.3]], 80, {after_fill:true});

const treePath = 'rust/tests/fixtures/tree-instances.json.gz';
const treeBytes = readFileSync(new URL(treePath, root));
const treeFixture = JSON.parse(gunzipSync(treeBytes));
for (const c of treeFixture.cases.filter(c => c.name.startsWith('real:'))) {
  cases.push({name:`source-trees:${c.name}`, geo:{size:c.input.size,origin:c.input.origin}, scale:2, red:120,
    commands:[], tree_words:c.matrices, tree_count:c.count, reserved:[],
    source_tree_case:c.name, metadata_sha256:c.metadata_sha256});
}
// Survey-lamp loop inputs are explicitly synthetic Float32 values here; the
// upstream tree fixture does not contain worker-produced reserved lamps.
cases.push({name:'source-reserved:synthetic-f32',geo:base,scale:1,red:40,commands:[],reserved:[1/3,2/3,31.999999,32.000001,63.9,63.8]});
if(boundaryOnly){
  cases.length=0;
  const fbits=v=>{const b=Buffer.alloc(4);b.writeFloatLE(v);return b.readUInt32LE();};
  const frombits=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b.readFloatLE();};
  const addExtent=(name,size,commands,red=120)=>cases.push({name,geo:{size,origin:[0,0]},scale:1,red,commands:commands.map(([u,v,r])=>[u,size[1]-v,r])});
  for(const r of [1,1.6,4,16,42.2])for(const d of [-1e-6,0,1e-6])for(const [u,v] of [[-r+d,32],[r+d,32],[64-r+d,32],[64+r+d,32],[32,-r+d],[32,r+d],[32,64-r+d],[32,64+r+d],[32.125+d,32.375],[32.249999+d,32.500001]])add(`curve-clip:${r}:${d}:${u}:${v}`,[[u,v,r]],[40,80,120][cases.length%3]);
  for(let power=0;power<5;power++){
    const boundary=.25*4**power/(Math.abs((Math.SQRT1_2-1)/(4*(1+Math.SQRT1_2)))*Math.SQRT2),b=fbits(boundary);
    for(const delta of [-2,-1,0,1,2])for(const side of [-1,1]){
      const r=frombits(b+delta);add(`curve-power:${power}:${delta}:${side}`,[[(side<0?-r:64+r)+side*.0001,31.875,r]],120);
    }
  }
  for(const offset of [-1/65536,0,1/65536])for(const radius of [1,1.6,4,16])for(const axis of [0,1]){
    const size=axis===0?[4096,32]:[32,4096];const center=axis===0?[4096-radius+offset,16]:[16,4096-radius+offset];addExtent(`curve-canvas-max:${axis}:${radius}:${offset}`,size,[[...center,radius]],80);
  }
  for(const r of [1,4,16])for(const d of [-1/256,-1e-7,0,1e-7,1/256])add(`curve-compose:${r}:${d}`,[[16+d,32.125,r],[16+r+d,32.125,r],[16,32.125,r]],40);
  for(const red of [0,40,80,120,255])for(let paint=0;paint<256;paint++){
    addExtent(`curve-paint:${red}:${paint}`,[32,32],[[16.125,15.875,4]],red);cases.at(-1).paint=paint;
  }
  for(const red of [0,120,255]){addExtent(`curve-white:${red}`,[32,32],[[16.125,15.875,4]],red);cases.at(-1).paint_white=true;}
}

const launchArgs = ['--disable-gpu', '--disable-software-rasterizer'];
const profiles = [{name:'default',flag:[]},{name:'enabled',flag:['--enable-blink-features=CanvasUsesArcPaintOp']},{name:'disabled',flag:['--disable-blink-features=CanvasUsesArcPaintOp']}];
const engines = [];
for (const profile of profiles) {
  const browser = await chromium.launch({channel:'chrome', headless:true, args:[...launchArgs,...profile.flag]});
  try {
    if (browser.version() !== '158.0.8127.89') throw Error(`unqualified Chrome ${browser.version()}`);
    const page = await browser.newPage();
    await page.route('**/*', r=>r.abort());
    const ua = await page.evaluate(()=>navigator.userAgent);
    engines.push({profile:profile.name,browser:browser.version(),ua,args:[...launchArgs,...profile.flag]});
    for (const c of cases) {
      const result = await page.evaluate(({program,c})=>{
        const canvas = new OffscreenCanvas(Math.ceil(c.geo.size[0]*c.scale),Math.ceil(c.geo.size[1]*c.scale));
        const ctx = canvas.getContext('2d',{willReadFrequently:true});
        ctx.imageSmoothingEnabled=false;
        ctx.fillStyle=`rgb(${c.red},0,0)`;ctx.fillRect(0,0,canvas.width,canvas.height);
        if(c.ordered){ctx.fillStyle='rgb(40,0,0)';ctx.fillRect(0,0,36.25,64);ctx.strokeStyle='#000';ctx.lineWidth=5;ctx.beginPath();ctx.moveTo(0,26.75);ctx.lineTo(64,26.75);ctx.stroke();}
        ctx.fillStyle='#000';
        if(c.paint_white)ctx.fillStyle='#fff';else if(c.paint!==undefined)ctx.fillStyle=`rgb(${c.paint},0,0)`;
        const args=[],errors=[];
        const arc=ctx.arc.bind(ctx);
        ctx.arc=(...a)=>{args.push(a.slice(0,3));try{arc(...a);}catch(e){errors.push(e.name);throw e;}};
        const trees=c.tree_words?{count:c.tree_count,matrices:new Float32Array(new Uint32Array(c.tree_words).buffer)}:null;
        const d={reserved:new Float32Array(c.reserved??[])};
        const run = new Function('ctx','g','s','trees','d','commands',program.replace('const circle =','const geo = new Geo(g); const circle =')+'\nfor(const p of commands){try{circle(...p);}catch(e){if(e.name!=="IndexSizeError")throw e;}}');
        run(ctx,c.geo,c.scale,trees,d,c.commands);
        if(c.after_fill){ctx.fillStyle='rgb(120,0,0)';ctx.fillRect(32.25,0,31.75,64);}
        const rgba=ctx.getImageData(0,0,canvas.width,canvas.height).data;
        const red=new Uint8Array(canvas.width*canvas.height);
        for(let i=0;i<red.length;i++){if(rgba[i*4+3]!==255||(!c.paint_white&&(rgba[i*4+1]||rgba[i*4+2])))throw Error('nonopaque/red source');red[i]=rgba[i*4];}
        return{width:canvas.width,height:canvas.height,red:Array.from(red),args,errors};
      },{program,c});
      if(profile.name==='default') Object.assign(c,{pixels:result.red,width:result.width,height:result.height,args:result.args,errors:result.errors,pixel_sha256:hash(Buffer.from(result.red)),profiles:{}});
      if(JSON.stringify(c.args)!==JSON.stringify(result.args)||JSON.stringify(c.errors)!==JSON.stringify(result.errors))throw Error('profile argument/error divergence');
      let changed=0,max=0;for(let i=0;i<result.red.length;i++){const d=Math.abs(result.red[i]-c.pixels[i]);if(d)changed++;max=Math.max(max,d);}
      c.profiles[profile.name]={pixel_sha256:hash(Buffer.from(result.red)),changed,max};
    }
  } finally {await browser.close();}
}
const bits64=v=>{const b=Buffer.alloc(8);b.writeDoubleLE(v);return b.readBigUInt64LE().toString();};
const samples=[];
for (const c of cases) for (const input of c.args) for(const arc_paint of [true,false]) samples.push({input,input_bits:input.map(bits64),arc_paint,case:c.name});
const scalar = spawnSync(scalarExe, [], {input:samples.map(s=>s.input.map(v=>Object.is(v,-0)?'-0':String(v)).join(' ')+' '+Number(s.arc_paint)).join('\n')+'\n',encoding:'utf8',maxBuffer:32*1024*1024});
if(scalar.status!==0)throw Error(`scalar adapter failed status=${scalar.status} ${scalar.stderr} ${scalar.error??''}`);
const traces=scalar.stdout.trim().split('\n').map(s=>JSON.parse(s));
if(traces.length!==samples.length)throw Error('scalar trace count');
samples.forEach((s,i)=>s.trace=traces[i]);
const rawHash=createHash('sha256');for(const c of cases)rawHash.update(Buffer.from(c.pixels));
const scalarSource=readFileSync(new URL('scripts/reference-canvas-circle-scalars.cpp',root));
const value={scope:boundaryOnly?'additional raw full-circle curve/clip/power/4096-canvas composition boundaries; same actual source helper, no renderer admission':'isolated full-circle opaque identity dispatch/scalars; actual Chrome red pixels retained for FUTURE AA qualification; no native circle raster admission',engines,node:process.versions,
  source_hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,hash(s)])),tree_fixture:{path:treePath,sha256:hash(treeBytes),browser:treeFixture.browser,hashes:treeFixture.hashes},
  scalar_adapter:{source:'scripts/reference-canvas-circle-scalars.cpp',sha256:hash(scalarSource),compiler:process.env.CIRCLE_SCALAR_COMPILER??'UNRECORDED',flags:'-std=c++20 -O2 -ffp-contract=off -static; source-derived isolated adapter, not internal instrumentation'},
  raw_red_sha256:rawHash.digest('hex'),circle_body:circle,cases:cases.map(({tree_words,...c})=>c),samples};
const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>32*1024*1024)throw Error('fixture 32MiB cap '+bytes.length);
writeFileSync(new URL(boundaryOnly?'rust/tests/fixtures/canvas-circle-boundaries.json.gz':'rust/tests/fixtures/canvas-circles-audit.json.gz',root),gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,samples:samples.length,pixels:cases.reduce((n,c)=>n+c.pixels.length,0),decoded_bytes:bytes.length,raw_red_sha256:value.raw_red_sha256,enabled_changed:cases.filter(c=>c.profiles.enabled.changed).length,disabled_changed:cases.filter(c=>c.profiles.disabled.changed).length}));

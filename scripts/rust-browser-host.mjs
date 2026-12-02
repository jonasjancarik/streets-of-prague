/** Local secondary Rust host; serves canonical data without copying it. */
import {createServer} from 'node:http';
import {createReadStream,statSync} from 'node:fs';
import {resolve,dirname,extname,relative,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
const repo=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const args=process.argv.slice(2);
if(!args.every(a=>/^--(?:assets|port)=.+$/.test(a)))throw Error('supported: --assets=PROJECT/public --port=8175');
const assets=resolve(args.find(a=>a.startsWith('--assets='))?.slice(9)||resolve(repo,'public'));
const port=Number(args.find(a=>a.startsWith('--port='))?.slice(7)||8175);
if(!Number.isInteger(port)||port<1||port>65535)throw Error('invalid local port');
const types={'.html':'text/html; charset=utf-8','.mjs':'text/javascript; charset=utf-8','.js':'text/javascript; charset=utf-8','.wasm':'application/wasm','.json':'application/json','.png':'image/png','.jpg':'image/jpeg','.webp':'image/webp'};
const server=createServer((req,res)=>{try{const url=new URL(req.url,'http://127.0.0.1');if(url.pathname==='/'){res.writeHead(302,{Location:'/rust-host/index.html'+url.search});res.end();return;}const path=decodeURIComponent(url.pathname);const host=path.startsWith('/rust-host/');const base=host?resolve(repo,'rust/browser'):assets;
const tail=host?(path==='/'?'index.html':path.slice('/rust-host/'.length)):path.slice(1);
const target=resolve(base,tail),rel=relative(base,target);if(rel.startsWith('..')||isAbsolute(rel))throw Error('outside mounted assets');
if(!statSync(target).isFile())throw Error('not a file');res.writeHead(200,{'Content-Type':types[extname(target)]||'application/octet-stream','Cache-Control':'no-store','Cross-Origin-Opener-Policy':'same-origin','Cross-Origin-Embedder-Policy':'require-corp'});createReadStream(target).pipe(res);
}catch{res.writeHead(404);res.end('Not found');}});
server.listen(port,'127.0.0.1',()=>console.log(`Rust host: http://127.0.0.1:${port}/rust-host/index.html`));
for(const signal of ['SIGINT','SIGTERM'])process.on(signal,()=>server.close());

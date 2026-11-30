import http from 'node:http';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
// Owned localhost endpoints only; fake audio output, no GPU/station/device.
const output=resolve(process.argv[2]??'.codex-attachments/radio-http-reference');
mkdirSync(output,{recursive:true});
import {chromium} from 'playwright';
const mp3=readFileSync('rust/tests/fixtures/radio-mp3/sine440.mp3');
const requests=[];let current='';let a,b;
function serve(req,res){
 requests.push({case:current,url:req.url,headers:req.headers});
 if(requests.length>100){res.writeHead(429);res.end();return;}
 if(req.url==='/'){res.writeHead(200,{'Content-Type':'text/html'});res.end('<button id="go">start</button>');return;}
 const u=new URL(req.url,'http://127.0.0.1');
 if(u.pathname==='/redirect'){res.writeHead(302,{'Access-Control-Allow-Origin':'*',Location:`http://127.0.0.1:${a.address().port}/audio`});res.end();return;}
 const headers={'Content-Type':u.pathname==='/wrong'?'text/plain':'audio/mpeg','Cache-Control':'no-store'};
 if(u.pathname!='/blocked')headers['Access-Control-Allow-Origin']='*';
 if(u.pathname==='/status'){res.writeHead(403,headers);res.end('no');return;}
 if(u.pathname==='/starve'){
  res.writeHead(200,headers);res.write(mp3.subarray(0,8192));const timer=setTimeout(()=>{res.end(mp3.subarray(8192));},2000);res.on('close',()=>clearTimeout(timer));return;
 }
 headers['Content-Length']=mp3.length;res.writeHead(200,headers);res.end(mp3);
}
a=http.createServer(serve);b=http.createServer(serve);
await Promise.all([new Promise(r=>a.listen(0,'127.0.0.1',r)),new Promise(r=>b.listen(0,'127.0.0.1',r))]);
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--disable-audio-output','--disable-audio-input','--mute-audio','--disable-background-networking']});
const expected=JSON.parse(readFileSync('rust/tests/fixtures/radio-mp3/chrome.json')).browser;
try{
 if(await browser.version()!==expected)throw Error('browser version changed');
 const records=[];
 for(const [name,path,activation,wait] of [['same','same',true,5500],['cors','audio',true,700],['blocked','blocked',true,700],['wrong','wrong',true,700],['status','status',true,700],['redirect','redirect',true,700],['noactivation','audio',false,700],['starve','starve',true,3300],['hold','audio',true,700]]){
  current=name;const page=await browser.newPage();await page.route('**/*',route=>{const u=new URL(route.request().url());return u.hostname==='127.0.0.1'&&[a.address().port,b.address().port].includes(Number(u.port))?route.continue():route.abort();});
  await page.goto(`http://127.0.0.1:${a.address().port}/`);
  const port=path==='same'?a.address().port:b.address().port;
  await page.evaluate(({url,activation})=>{
   document.cookie='test_anon=local_only; SameSite=Lax';
   const ctx=new AudioContext();const el=new Audio();el.crossOrigin='anonymous';el.src=url;
   const gain=ctx.createGain();gain.gain.value=0;ctx.createMediaElementSource(el).connect(gain).connect(ctx.destination);
   const events=[];let dropped=0;
   const snapshot=name=>{if(events.length>=256){dropped++;return;}events.push({name,time:performance.now(),media:el.currentTime,context:ctx.currentTime,paused:el.paused,ended:el.ended,ready:el.readyState,network:el.networkState,error:el.error?.code??null});};
   for(const name of ['loadstart','progress','suspend','abort','emptied','error','loadedmetadata','loadeddata','canplay','canplaythrough','play','playing','pause','waiting','stalled','ended','timeupdate'])el.addEventListener(name,()=>snapshot(name));
   const play=()=>{snapshot('requestPlay');el.play().then(()=>snapshot('playResolved'),e=>snapshot('playRejected:'+e.name));};
   document.querySelector('#go').onclick=()=>{snapshot('activation:'+navigator.userActivation.isActive);ctx.resume().then(()=>snapshot('contextResumed'));play();};
   Object.assign(window,{probe:{ctx,el,events,snapshot,play,dropped}});if(!activation)play();
  },{url:`http://127.0.0.1:${port}/${path==='same'?'audio':path}`,activation});
  if(activation)await page.locator('#go').click();
  await page.waitForTimeout(wait);
  if(name==='hold'){
   await page.evaluate(async()=>{const p=window.probe;p.snapshot('holdBefore');await p.ctx.suspend();p.snapshot('holdAfter');});
   await page.waitForTimeout(500);
   await page.evaluate(async()=>{const p=window.probe;p.snapshot('holdEnd');await p.ctx.resume();p.snapshot('resume');});
   await page.waitForTimeout(300);
  }
  const record=await page.evaluate(()=>{const p=window.probe;p.snapshot('final');return{events:p.events,dropped:p.dropped};});records.push({name,...record});
  await page.evaluate(async()=>{const p=window.probe;p.el.pause();p.el.removeAttribute('src');p.el.load();await p.ctx.close();});await page.close();
 }
 writeFileSync(resolve(output,'trace.json'),JSON.stringify({browser:await browser.version(),flags:['disable-audio-output','disable-audio-input','mute-audio','disable-gpu'],records,requests},null,2));
 const compact={browser:await browser.version(),fake_output:true,gpu:false,stations:false,cases:records.map(r=>({name:r.name,playing:r.events.some(e=>e.name==='playing'),errors:r.events.filter(e=>e.name==='error').map(e=>e.error),ended:r.events.some(e=>e.name==='ended'),requests:requests.filter(q=>q.case===r.name&&q.url!=='/').map(q=>({url:q.url,origin:q.headers.origin?.replace(':'+a.address().port,':SOURCE').replace(':'+b.address().port,':MEDIA'),cookie:q.headers.cookie,range:q.headers.range,accept:q.headers.accept,encoding:q.headers['accept-encoding']}))})),autoplay:'Observed fresh headless fake/muted output admission only; production autoplay policy unqualified'};
 const hold=records.find(r=>r.name==='hold').events;const before=hold.find(e=>e.name==='holdAfter'),after=hold.find(e=>e.name==='holdEnd');compact.hold={media_delta:after.media-before.media,context_delta:after.context-before.context};
 if(compact.hold.media_delta!==0||compact.hold.context_delta!==0)throw Error('hold advanced');
 if(!compact.cases.find(c=>c.name==='same').ended||compact.cases.find(c=>c.name==='blocked').errors[0]!==4||compact.cases.find(c=>c.name==='status').errors[0]!==4)throw Error('media event reference changed');
 writeFileSync(resolve(output,'summary.json'),JSON.stringify(compact,null,2)+'\n');console.log(JSON.stringify(compact));
}finally{await browser.close();a.closeAllConnections();b.closeAllConnections();a.close();b.close();}

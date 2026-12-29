// Start the interactive native city from a worktree with a prepared tram bank.
// The duty runner imports the same city, profile and menu flags, then adds its
// own test channel and fixed clock. No bank is copied or cooked here.
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {existsSync,mkdirSync,readdirSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {checkIn} from './game-lock.mjs';

const root=resolve(import.meta.dirname,'..');
const usage='node scripts/rust-tram-play.mjs [BANK [EXE]] [--dry-run]';

export function tramCityArgs({bank,profile,city=true,slot=null,exists=existsSync}){
  const local=resolve(bank,'praha_now');
  const args=[
    '--stream','--traffic','--crowd','--cycles','--police','--trams',
    '--tram-model-cache',resolve(bank,'tram-services-v2.bin'),
    '--near-traffic-cache',resolve(bank,'near-traffic-v1.bin'),
    '--source-atmosphere','--data',local,'--assets',join(root,'public'),
    '--save-dir',profile,...(slot===null?['--start-screen','on']:['--resume',slot]),
    '--rapier-r1','--rapier-r2',
  ];
  if(city){
    // Like rust-scene, prefer timetable shards from the same edition.
    const departures=exists(join(local,'bus-timetable-0.json'))?local:join(root,'public/data/praha_now');
    if(!exists(join(departures,'bus-timetable-0.json')))throw Error('Missing bus timetable in the bank and public/data/praha_now');
    args.push('--buses','--bus-model-cache',resolve(bank,'bus-service-v1.bin'),
      '--departures',departures,'--refuse','--ambulances','--fire-brigade','--stop-waiting');
    const signs=resolve(bank,'stop-bank-v2');
    if(exists(signs))args.push('--stop-bank-cache',signs);
  }
  return args;
}

function localBank(){
  const local=join(root,'.codex-attachments');
  const candidates=existsSync(local)?readdirSync(local)
    .filter(n=>/^native-beta-[0-9a-f]+$/.test(n))
    .map(n=>join(local,n))
    .filter(d=>existsSync(join(d,'tram-services-v2.bin'))):[];
  if(candidates.length!==1)throw Error('Specify one prepared native city bank. Run '+usage);
  return candidates[0];
}

async function play(argv){
  if(argv.includes('--help'))return console.log(usage);
  const names=argv.filter(a=>a!=='--dry-run');
  if(names.length>2||names.some(a=>a.startsWith('-')))throw Error(usage);
  const bank=names[0]?resolve(names[0]):localBank();
  const file=process.platform==='win32'?'sop-native.exe':'sop-native';
  const night=join(root,'.night',file);
  const binary=names[1]?resolve(names[1]):existsSync(night)?night:join(root,'rust/target/release',file);
  const profile=join(root,'.night','tram-profile');
  const args=tramCityArgs({bank,profile});
  for(const path of [binary,...['praha_now/index.json','praha_now/lines.json',
    'tram-services-v2.bin','near-traffic-v1.bin','bus-service-v1.bin'].map(name=>join(bank,name))]){
    if(!existsSync(path))throw Error('Missing '+path+'. Run '+usage);
  }
  if(argv.includes('--dry-run'))return console.log(JSON.stringify({binary,args},null,2));
  const lease=await checkIn('game','Line 9 · interactive native menu');
  try{
    await lease.take();
    mkdirSync(profile,{recursive:true});
    console.log('Tram profile',profile);
    const child=spawn(binary,args,{cwd:root,stdio:'inherit'});
    const stop=()=>child.kill();
    process.once('exit',stop);
    try{
      const [code,signal]=await once(child,'close');
      if(signal)throw Error('Game closed by '+signal);
      process.exitCode=code;
    }finally{
      process.off('exit',stop);
    }
  }finally{
    lease.out();
  }
}

if(import.meta.main)await play(process.argv.slice(2));

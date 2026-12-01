// Same bounded genuine-foot-save/original-Hatch lifecycle harness; Root runs it.
import assert from 'node:assert/strict';
import {main,selfTest} from './rust-courier-smoke.mjs';
if(process.argv.includes('--self-test')){
  assert.equal(process.argv.length,3);await selfTest();
  console.log('Fetch Source/status/ordinary-route CPU self-check passed (no game/device).');
}else{
  const args=process.argv.slice(2).filter(a=>a!=='--fast');assert(!args.includes('--fetch-check'));
  await main(['--fetch-check',...args]);
}

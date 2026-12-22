// Extract only synchronous cursor calls, excluding other consumers on the same frame.
// Run with RUST_LOG=sop_native::placement=trace,sop_native::scatter=debug.
import assert from 'node:assert/strict';
import {createReadStream} from 'node:fs';
import {createInterface} from 'node:readline';
const [log] = process.argv.slice(2);
assert(log, 'pass a native JSON-lines log');
const rows = [];
let inRetry = false, batch = 0;
for await (const line of createInterface({input:createReadStream(log)})) {
  if (!line.includes('sop_native::placement')) continue;
  const {fields:f,target} = JSON.parse(line);
  if (target !== 'sop_native::placement') continue;
  if (f.message === 'retry begin') {
    assert(!inRetry, 'nested retry');
    inRetry = true;
    batch++;
  } else if (f.message === 'retry end') {
    assert(inRetry, 'orphan retry end');
    inRetry = false;
  } else if (inRetry) {
    assert(['road','cell','fence'].includes(f.message));
    assert(Number.isInteger(f.i) && Number.isInteger(f.j));
    assert(Number.isFinite(f.x) && Number.isFinite(f.y));
    assert(rows.length < 200000, 'split long traces before replay');
    rows.push({batch,...f});
  }
}
assert(!inRetry, 'incomplete cursor call');
assert(rows.length, 'no held cursor queries in this log');
console.log(JSON.stringify(rows));

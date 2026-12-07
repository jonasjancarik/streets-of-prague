import test from 'node:test';
import assert from 'node:assert/strict';
import {radioFailureBaseline,radioFailureObserved} from './rust-browser-radio-receipt.mjs';
test('cumulative station2 failures cannot complete a later generation15 pick',()=>{
 const before={r:{owner:'installed',owner_key:1,context:1,page:1,station_index:1,streams:[{index:1,generation:14}],stats:{fails:4,media_errors:5}},p:{context:1,page:1,streams:[{index:1,generation:14,error:null}],stats:{fails:4}}};
 const selected=structuredClone(before);selected.r.station_index=2;selected.r.failed_station=2;selected.r.loading_static=true;selected.r.streams=[{index:2,generation:15}];selected.p.streams=[{index:2,generation:15,error:null}];
 const receipt=radioFailureBaseline(before,selected,2);
 assert.equal(radioFailureObserved(selected,receipt),false,'the actual R176 stale cumulative-counter predicate');
 const finished=structuredClone(selected);finished.r.stats.fails++;finished.r.stats.media_errors++;finished.p.stats.fails++;finished.r.loading_static=false;finished.p.streams[0].error='source not supported';
 assert.equal(radioFailureObserved(finished,receipt),true);
 for(const change of [v=>v.r.streams[0].generation=12,v=>v.p.streams[0].generation=12,v=>v.r.context=2,v=>v.p.context=2,v=>v.p.page=2,v=>v.r.owner_key=2,v=>v.r.station_index=1,v=>v.r.stats.fails=4,v=>v.p.stats.fails=4,v=>v.r.stats.media_errors=5,v=>v.p.streams[0].error=null]){
  const stale=structuredClone(finished);change(stale);assert.equal(radioFailureObserved(stale,receipt),false);
 }
 assert.throws(()=>radioFailureBaseline(selected,selected,2),/new current owned stream/);
});

// Read-only observer receipt for the station selected by this action. Existing
// counters are cumulative; an earlier failure cannot complete a later pick.
export function radioFailureBaseline(before,selected,index){
 const stream=selected.r.streams.find(s=>s.index===index);
 if(!stream||selected.r.station_index!==index||selected.r.owner!=='installed'||selected.r.owner_key==null||selected.p.context!==selected.r.context||selected.p.page!==selected.r.page||!selected.p.streams.some(s=>s.index===index&&s.generation===stream.generation)||before.r.streams.some(s=>s.generation===stream.generation))throw Error('radio selection has no new current owned stream');
 return {index,generation:stream.generation,context:selected.r.context,page:selected.r.page,owner:selected.r.owner_key,fails:before.r.stats.fails,pageFails:before.p.stats.fails,errors:before.r.stats.media_errors};
}
export function radioFailureObserved(v,receipt){
 return v.r.owner==='installed'&&v.r.owner_key===receipt.owner&&v.r.context===receipt.context&&v.p.context===receipt.context&&v.r.page===receipt.page&&v.p.page===receipt.page
  &&v.r.station_index===receipt.index&&v.r.failed_station===receipt.index&&!v.r.loading_static
  &&v.r.streams.some(s=>s.index===receipt.index&&s.generation===receipt.generation)
  &&v.p.streams.some(s=>s.index===receipt.index&&s.generation===receipt.generation&&s.error!=null)
  &&v.r.stats.fails>receipt.fails&&v.p.stats.fails>receipt.pageFails&&v.r.stats.media_errors>receipt.errors;
}

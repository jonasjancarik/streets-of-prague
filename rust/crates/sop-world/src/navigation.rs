//! Worker-owned source graph inputs, separate from collision/render readiness.
use crate::{MapIndex, TileMetadata, streaming::TileId};
use anyhow::{Result, ensure,Context};
use sop_core::network::RawStreetEdge;
/// Hard transport guard, separate from the decoded worker and graph budgets.
pub const METADATA_BYTES: usize = 4 * 1024 * 1024;

/// Visit borrowed rows without an auxiliary Vec sized by untrusted array
/// lengths. Graph preflight and country built-up sampling share this reader.
pub(crate) fn for_rows(
    raw: &serde_json::value::RawValue,
    visit: impl FnMut(&serde_json::value::RawValue) -> Result<()>,
) -> Result<()> {
    struct Rows<F>(F);
    impl<'de, F> serde::de::Visitor<'de> for Rows<F>
    where F: FnMut(&serde_json::value::RawValue) -> Result<()> {
        type Value = ();
        fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
            out.write_str("an array of tile rows")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
            while let Some(row) = seq.next_element::<&'de serde_json::value::RawValue>()? {
                (self.0)(row).map_err(serde::de::Error::custom)?;
            }
            Ok(())
        }
    }
    let mut decoder = serde_json::Deserializer::from_str(raw.get());
    serde::Deserializer::deserialize_seq(&mut decoder, Rows(visit))?;
    decoder.end()?;
    Ok(())
}

pub struct Input {
    pub drive: Vec<RawStreetEdge>,
    pub walk: Vec<RawStreetEdge>,
}
impl Input {
    pub fn prepare(tile: &TileMetadata) -> Result<Self> {
        Self::prepare_streets(&tile.drive, &tile.walk)
    }
    fn prepare_streets(
        drive: &[crate::roads::Street],
        walk: &[crate::roads::Street],
    ) -> Result<Self> {
        let limits = sop_core::network::GraphLimits::default();
        ensure!(
            drive.len() <= limits.batch_edges && walk.len() <= limits.batch_edges,
            "navigation batch exceeds edge budget"
        );
        // Check counts before cloning pointer-rich arrays. Graph owners perform
        // their own complete numeric/text/topology admission before mutation.
        let mut points = 0usize;
        for e in drive.iter().chain(walk) {
            for text in [&e.id, &e.hw]
                .into_iter()
                .chain(e.u.iter())
                .chain(e.v.iter())
                .chain(e.name.iter())
                .chain(e.surface.iter())
            {
                ensure!(
                    text.len() <= limits.text_bytes,
                    "navigation text exceeds budget"
                );
            }
            ensure!(
                e.pts.len() <= limits.edge_points && e.source_lane.as_ref().is_none_or(|l|l.valid(limits.edge_points))
                    && e.levels
                        .as_ref()
                        .is_none_or(|p| p.len() <= limits.edge_points)
                    && e.deck
                        .as_ref()
                        .is_none_or(|p| p.len() <= limits.edge_points),
                "navigation edge exceeds point budget"
            );
            points = points.saturating_add(e.pts.len()+e.source_lane.as_ref().map_or(0,|l|l.points()));
            ensure!(
                points <= limits.points,
                "navigation inputs exceed point budget"
            );
        }
        let input = Self {
            drive: drive
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
            walk: walk
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
        };
        crate::streaming::checked_bytes([input.retained_bytes()])?;
        Ok(input)
    }
    /// Metadata-only source reader. The actual modern tile must explicitly
    /// contain both graph arrays; omission never certifies an empty graph.
    /// Height, IPR, levels and unrelated JSON geometry are never prepared.
    pub fn prepare_metadata(
        index: &MapIndex,
        id: TileId,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Self> {
        Self::prepare_metadata_bounded(index, id, bytes, cancel, usize::MAX)
    }
    /// A finite worker charge must cover decoded Street DTOs plus the cloned
    /// graph Input, before either pointer-rich cohort is constructed. The
    /// caller also keeps its encoded Vec and fingerprint scratch charged.
    pub fn prepare_metadata_bounded(
        index: &MapIndex,
        id: TileId,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
        peak_limit: usize,
    ) -> Result<Self> {
        ensure!(bytes.len() <= METADATA_BYTES, "navigation metadata read limit");
        // RawValue borrows from the original encoded allocation. Account
        // for its possible Vec overcapacity and parser scratch before scanning.
        let encoded = 2 * bytes.len() + 1024;
        ensure!(encoded + bytes.len() + 65536 <= peak_limit, "navigation scan budget");
        ensure!(!cancel(), "navigation metadata cancelled");
        ensure!(
            index.contains_tile(id),
            "navigation tile absent from map index"
        );
        #[derive(serde::Deserialize)]
        struct Header<'a> {
            i: i32,
            j: i32,
            r#box: [f64; 4],
            #[serde(borrow)]
            drive: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            walk: &'a serde_json::value::RawValue,
        }
        let h: Header<'_> = serde_json::from_slice(bytes)?;
        ensure!(
            h.i == id.0 && h.j == id.1,
            "navigation tile coordinates disagree"
        );
        for (actual, expected) in h.r#box.into_iter().zip(index.tile_bounds(id).context("navigation authenticated tile bounds")?) {
            ensure!(
                actual.is_finite() && (actual - expected).abs() < 0.02,
                "navigation box disagrees with map origin/scale"
            );
        }
        // Borrow row slices first, bounding the pointer-rich DTO count before
        // decoding it with the same Street implementation used by full tiles.
        let limits = sop_core::network::GraphLimits::default();
        let mut row_count = 0usize;
        for raw in [h.drive, h.walk] {
            let mut rows = 0usize;
            for_rows(raw, |_| {
                rows += 1;
                ensure!(rows <= limits.batch_edges, "navigation metadata edge count");
                if rows.is_multiple_of(256) { ensure!(!cancel(), "navigation metadata cancelled"); }
                Ok(())
            })?;
            row_count += rows;
        }
        // Vec growth <=2n, plus both arrays' small-capacity floor. Per row,
        //256B covers the three numeric Vec minimum capacities (4x16/16/32).
        //16x encoded bytes bounds growing numeric payloads, decoded/clone text,
        //serde scratch and borrowed-row scanning; even shortest [0,0] payloads
        //are covered. Raw Input clones use exact slice/iterator lengths.
        // Only road arrays are materialized. Other layers remain borrowed.
        let roads = h.drive.get().len() + h.walk.get().len();
        let dto = (row_count * 2 + 8) * std::mem::size_of::<crate::roads::Street>()
            + row_count * (std::mem::size_of::<RawStreetEdge>() + 256)
            + roads * 16
            + 65536
            + encoded;
        let output = row_count * std::mem::size_of::<RawStreetEdge>() + roads * 8 + 65536;
        let fingerprint = output + 16 * 1024 * 1024 + encoded;
        ensure!(
            dto.max(fingerprint) <= peak_limit,
            "navigation metadata decoded staging limit"
        );
        ensure!(!cancel(), "navigation metadata cancelled");
        let mut drive: Vec<crate::roads::Street> = serde_json::from_str(h.drive.get())?;
        let mut walk: Vec<crate::roads::Street> = serde_json::from_str(h.walk.get())?;
        let output = if let Some(p) = &index.bridge_preview {
            let extra = p.street_bytes(index,&drive,&walk)?;
            // Both the decoded streets and the graph copy own their spans.
            ensure!(crate::streaming::checked_bytes([dto,extra,extra])? <= peak_limit
                && crate::streaming::checked_bytes([fingerprint,extra])? <= peak_limit,
                "bridge navigation staging limit");
            p.patch_streets(&mut drive,&mut walk);
            output + extra
        } else { output };
        let input = Self::prepare_streets(&drive, &walk)?;
        ensure!(
            input.retained_bytes() <= output,
            "navigation metadata decoded allocation bound"
        );
        ensure!(!cancel(), "navigation metadata cancelled");
        Ok(input)
    }
    pub fn retained_bytes(&self) -> usize {
        let storage =
            (self.drive.capacity() + self.walk.capacity()) * std::mem::size_of::<RawStreetEdge>();
        storage
            + self
                .drive
                .iter()
                .chain(&self.walk)
                .map(|e| {
                    e.source_lane.as_ref().map_or(0,|l|l.bytes()) + e.id.capacity()
                        + e.u.capacity()
                        + e.v.capacity()
                        + e.hw.capacity()
                        + e.name.as_ref().map_or(0, String::capacity)
                        + e.surface.as_ref().map_or(0, String::capacity)
                        + e.pts.capacity() * std::mem::size_of::<[f64; 2]>()
                        + e.levels
                            .as_ref()
                            .map_or(0, |v| v.capacity() * std::mem::size_of::<(f64, i32)>())
                        + e.deck
                            .as_ref()
                            .map_or(0, |v| v.capacity() * std::mem::size_of::<[f64; 4]>())
                })
                .sum::<usize>()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_shipped_streets_keep_every_source_graph_field() {
        // Reuse the self-contained actual 8_4/8_5/8_6 street captures; do not make
        // the test depend on locally generated/uncommitted city map files.
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/network.json")).unwrap();
        let events = fixture["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == "actual-centrum-tile-stream")
            .unwrap()["events"]
            .as_array()
            .unwrap();
        for event in events.iter().take(3) {
            let source = serde_json::json!({"i":0,"j":0,"box":[0,0,250,250],"drive":event["drive"],"walk":event["walk"]});
            let tile: TileMetadata = serde_json::from_value(source.clone()).unwrap();
            let input = Input::prepare(&tile).unwrap();
            for (name, edges) in [("drive", input.drive), ("walk", input.walk)] {
                let expected: Vec<RawStreetEdge> =
                    serde_json::from_value(source[name].clone()).unwrap();
                assert_eq!(
                    serde_json::to_value(edges).unwrap(),
                    serde_json::to_value(expected).unwrap()
                );
            }
        }
    }
    #[test]
    fn legacy_render_streets_do_not_invent_graph_topology() {
        let edge: crate::roads::Street =
            serde_json::from_str(r#"{"pts":[[0,0],[1,1]],"width":2}"#).unwrap();
        assert_eq!(edge.pts.len(), 2);
        assert!(edge.graph_edge().is_err());
    }
    #[test]
    fn actual_praha_fare_metadata_matches_existing_full_tile_graph_parser() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index = MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        for p in [[-4373.75, 2443.97], [-3314.47, 1871.]] {
            let id = TileId(
                ((p[0] + index.origin[0]) / index.tile).floor() as i32,
                ((p[1] + index.origin[1]) / index.tile).floor() as i32,
            );
            let raw = std::fs::read(root.join(format!("tiles/{}_{}.json", id.0, id.1))).unwrap();
            let full =
                Input::prepare(&TileMetadata::decode(&raw, &index, id.0, id.1).unwrap()).unwrap();
            let only = Input::prepare_metadata(&index, id, &raw, &|| false).unwrap();
            assert!(!only.drive.is_empty());
            assert_eq!(
                serde_json::to_value((&only.drive, &only.walk)).unwrap(),
                serde_json::to_value((&full.drive, &full.walk)).unwrap()
            );
        }
    }
    #[test]
    #[ignore="requires actual Praha metadata; SOP_NATIVE_DATA"]
    fn actual_praha_bus_cold_topology_index_and_scatter_invoice() {
        use crate::streaming::{Coverage,NearbyTiles};
        use sop_core::{crowd::{Crowd,Limits},network::{DriveGraph,WalkGraph,GraphBudget}};
        let root=std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").expect("actual Praha Source root"));
        let index=std::sync::Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        assert_eq!(index.area,"praha");
        let coverage=Coverage::new(&index);
        let live=std::env::var_os("SOP_TEST_PRAHA_LIVE_TOPOLOGY").is_some();
        let initial=if live{[-4363.210589202378,2114.792835624474]}else{[-4369.662713652833,2382.116437682178]};
        let at=if live{[-4601.6952085310495,2016.484616435158]}else{[-4362.812668739024,2382.626979087069]};
        let mut nearby=NearbyTiles::new(128).unwrap();
        coverage.around(initial,380.,&mut nearby).unwrap();
        let mut tiles=nearby.entries().iter().map(|(_,t)|*t).collect::<Vec<_>>();
        assert_eq!(tiles.len(),15);
        let input=|tile:TileId|{
            let raw=std::fs::read(root.join(format!("tiles/{}_{}.json",tile.0,tile.1))).unwrap();
            Input::prepare_metadata(&index,tile,&raw,&||false).unwrap()
        };
        coverage.around(if live{initial}else{at},330.,&mut nearby).unwrap();
        let selection=nearby.entries().iter().map(|(_,t)|*t).collect::<Vec<_>>();
        for tile in &selection {
            for edge in input(*tile).drive {
                let p=*edge.pts.last().unwrap();
                coverage.around(p,30.,&mut nearby).unwrap();
                for (_,tile) in nearby.entries(){if !tiles.contains(tile){tiles.push(*tile);}}
            }
        }
        if !live{assert_eq!((tiles.len(),tiles[22],tiles[23]),(24,TileId(53,63),TileId(49,59)));}
        if live{
            coverage.around(initial,500.,&mut nearby).unwrap();
            for (_,tile) in nearby.entries(){if !tiles.contains(tile){tiles.push(*tile);}}
        }
        coverage.around(at,500.,&mut nearby).unwrap();
        for (_,tile) in nearby.entries(){if !tiles.contains(tile){tiles.push(*tile);}}
        if live{
            // Unique bounded raw-input completion matching R199's actual33
            // row edge/reference/point fingerprint; Core verifies it below.
            for tile in [TileId(47,60),TileId(47,61),TileId(48,58)]{assert!(!tiles.contains(&tile));tiles.push(tile);}
        }
        let completion=live&&std::env::var_os("SOP_TEST_PRAHA_METADATA_COMPLETION").is_some();
        if completion{let i=tiles.iter().position(|t|*t==TileId(48,61)).unwrap();let last=tiles.remove(i);tiles.push(last);}
        let budget=GraphBudget::new(sop_core::network::GraphLimits{bytes:if completion{32*1024*1024}else{256*1024*1024},..Default::default()});
        let mut drive=DriveGraph::with_budget(budget.clone());
        let mut walk=WalkGraph::with_budget(budget.clone());
        let mut crowd=Crowd::new(&walk,Limits{people:2416,..Default::default()}).unwrap();
        let mut rows=Vec::new();
        let mut baseline=None;let mut peak_delta=0usize;let mut observed_other_owners=None;
        // A 64-bit producer replay bounds these extra allocations conservatively
        // for the observed 32-bit baseline. No substitute actor/controller is
        // constructed and no production budget/roster is altered.
        for (i,tile) in tiles.iter().enumerate(){
            if completion&&i==32{
                let current=budget.usage();
                assert_eq!((current.edges,current.references),(3504,3900),"actual R201 precompletion edge/reference membership");
                // The runtime aggregate also includes live routing point
                // credits; do not pretend its4520 from R199 is a fixed offset.
                assert!(current.points<27_162);
                // Retain EVERY captured other owner, including existing side
                // caches/Police/Service. Replace only the previous full65536
                // scratch allowance with the complete typed MAXIMUM retained
                // backing capacity of the new two bounded Vecs, not zero.
                let maximum=65_536*(5*std::mem::size_of::<f64>()+std::mem::size_of::<[f64;6]>());
                let old_lane=2*maximum;
                let other=33_369_583usize.checked_sub(current.bytes).unwrap();
                // Same independent typed Row/Arc/BTree bound used below for
                // browser receipt headers; reserve the NEW33rd row as well.
                use std::mem::{align_of,size_of};
                let fields=[size_of::<usize>(),32,size_of::<sop_core::network::DriveBatch>(),size_of::<sop_core::network::WalkBatch>(),size_of::<Option<crate::built_up::Receipt>>(),size_of::<sop_core::network::GraphMemory>()];
                let alignments=[align_of::<usize>(),1,align_of::<sop_core::network::DriveBatch>(),align_of::<sop_core::network::WalkBatch>(),align_of::<Option<crate::built_up::Receipt>>(),align_of::<sop_core::network::GraphMemory>()];
                let row=fields.iter().sum::<usize>()+fields.len()*(alignments.into_iter().max().unwrap()-1)+2*size_of::<usize>()+128+11*(size_of::<TileId>()+size_of::<std::sync::Arc<usize>>())+12*size_of::<usize>();
                observed_other_owners=Some(budget.reserve_memory(other-old_lane+maximum+row).unwrap());
                eprintln!("R201 actual32 + ALL captured other owners: graph={} old_lane={old_lane} maximum_retained_lane={maximum} final_tile={tile:?}",budget.usage().bytes);
            }
            let data=input(*tile);
            rows.push((*tile,drive.add_batch(data.drive).unwrap(),walk.add_batch(data.walk).unwrap()));
            if i==22&&!live {
                let usage=budget.usage();
                assert_eq!((usage.edges,usage.points,usage.references),(2605,16776,2855));
                // Other already-admitted owners retain the remaining5420
                // point credits in the actual22196-point Source receipt.
                assert_eq!(22_196-usage.points,5420);
                baseline=Some(usage.bytes);
            }
            if let Some(base)=baseline {
                // Exact existing sync_graph replacement expression: segments
                // are 24B on both targets (asserted by Core's owner layout).
                let count=walk.edges().iter().map(|e|e.path().pts().len()-1).sum::<usize>();
                let replacement=count*24+std::mem::size_of_val(walk.edges())+walk.edges().len()*8+256;
                peak_delta=peak_delta.max(budget.usage().bytes+replacement-base);
            }
            crowd.sync_graph(&walk).unwrap();
            if live{eprintln!("R199 actual topology row{} {:?}: {:?} crowd_index_and_people={}",i+1,tile,budget.usage(),crowd.retained_bytes());}
        }
        if live{
            let actual=budget.usage();
            if completion{assert_eq!((tiles.len(),actual.edges,actual.references),(33,3635,4051));}
            else{assert_eq!((tiles.len(),actual.edges,actual.points+4520,actual.references),(33,3635,27788,4051));}
            // Actual topology-only replay, not a substitute City/actor or a
            // claim that its retained/requested rows equal the runtime packet.
            eprintln!("R199 actual topology replay rows={} tiles={tiles:?} final={:?}; runtime fingerprint edges3635 points27788 refs4051 includes other real owners",tiles.len(),budget.usage());
            if completion{assert!(observed_other_owners.is_some());assert!(budget.usage().bytes<32*1024*1024);drop(observed_other_owners);}
            return;
        }
        let base=baseline.unwrap();
        // Source's sampler retains occurrence order and duplicates, rather than
        // substituting the graph's unique-edge list.
        let occurrences=selection.iter().flat_map(|t|rows.iter().find(|r|r.0==*t).unwrap().2.edges().iter().cloned()).collect::<Vec<_>>();
        let sampler=sop_core::crowd::population::Sampler::new(&walk,&occurrences,|e|Ok(e.path().length())).unwrap();
        peak_delta=peak_delta.max(budget.usage().bytes-base);
        drop(sampler);
        struct Near<'a>{coverage:&'a Coverage,rows:&'a [(TileId,sop_core::network::DriveBatch,sop_core::network::WalkBatch)]}
        impl sop_core::police::Nearby for Near<'_>{
            fn learned_drive(&mut self,at:[f64;2],radius:f64,visit:&mut dyn FnMut(&std::sync::Arc<sop_core::network::DriveEdge>))->Result<bool,sop_core::network::NetworkError>{
                let mut near=NearbyTiles::new(128).unwrap();self.coverage.around(at,radius,&mut near).unwrap();
                let mut ready=true;
                for (_,tile) in near.entries(){if let Some(row)=self.rows.iter().find(|r|r.0==*tile){for edge in row.1.edges(){visit(edge);}}else{ready=false;}}
                Ok(ready)
            }
            fn drive(&mut self,at:[f64;2],radius:f64,visit:&mut dyn FnMut(&std::sync::Arc<sop_core::network::DriveEdge>))->Result<(),sop_core::network::NetworkError>{
                if self.learned_drive(at,radius,visit)?{Ok(())}else{Err(sop_core::network::NetworkError::Invalid("actual missing Source road"))}
            }
            fn walk(&mut self,at:[f64;2],radius:f64,visit:&mut dyn FnMut(&std::sync::Arc<sop_core::network::WalkEdge>))->Result<(),sop_core::network::NetworkError>{
                let mut near=NearbyTiles::new(128).unwrap();self.coverage.around(at,radius,&mut near).unwrap();
                for (_,tile) in near.entries(){let row=self.rows.iter().find(|r|r.0==*tile).ok_or(sop_core::network::NetworkError::Invalid("actual missing Source walk"))?;for edge in row.2.edges(){visit(edge);}}
                Ok(())
            }
        }
        let network_quote=sop_core::police::Network::preparation_bytes(&drive,&walk).unwrap();
        peak_delta=peak_delta.max(budget.usage().bytes+network_quote-base);
        let network=sop_core::police::Network::refresh(None,&drive,&walk,&mut Near{coverage:&coverage,rows:&rows}).unwrap();
        peak_delta=peak_delta.max(budget.usage().bytes-base);
        let cache=crate::streaming::Cache::<()>::new(crate::streaming::Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let resident=cache.reserve_temporary_cpu(523_714_984).unwrap();
        // Wasm CycleView::population_bytes(2480), including 1,024 group links and 20 heads, 48 worn courier poses, stands and rental frames.
        let view=2_973_296usize;
        let current=cache.reserve_temporary_cpu(view).unwrap();
        let candidate=cache.reserve_temporary_cpu(view).unwrap();
        let cold=cache.reserve_temporary_cpu(176*1024*1024).unwrap();
        let raw=std::fs::read(root.join("buses.json")).unwrap();
        let dom=crate::bus_service::Prepared::preparation_bound(&raw).unwrap()+raw.capacity();
        let mut staging=crate::bus_service::Preparation::new(&cache,cache.reserve_temporary_cpu(dom).unwrap()).unwrap();
        let service=crate::bus_service::Prepared::prepare_source(index.clone(),drive.identity(),&budget,&raw,&||false,&mut staging).unwrap();
        assert_eq!(service.lines.len(),602);
        let lanes=selection.iter().flat_map(|t|rows.iter().find(|r|r.0==*t).unwrap().1.edges().iter().cloned()).collect::<Vec<_>>();
        // All three initial Source Runs have the same fixed4096-edge plan
        // invoice, regardless of which genuine line the later draw selects.
        let runs=service.lines.iter().take(3).map(|line|sop_core::buses::Run::new(line.clone(),0.,&budget).unwrap()).collect::<Vec<_>>();
        let starts=sop_core::buses::Starts::prepare(&drive,&service.lines,&lanes).unwrap();
        // Existing traffic::bus factory's three8192B CityVehicle allocations.
        // This is its admission invoice, not synthetic bodies or Source draws.
        let births=budget.reserve_memory(3*8192).unwrap();
        peak_delta=peak_delta.max(budget.usage().bytes-base);
        // The browser also owns one Row/Arc/BTree receipt per new tile. Bound
        // its exact field types with independent worst-case alignment gaps;
        // Native pointer widths conservatively cover the32-bit Web receipt.
        use std::mem::{align_of,size_of};
        let fields=[size_of::<usize>(),32,size_of::<sop_core::network::DriveBatch>(),size_of::<sop_core::network::WalkBatch>(),size_of::<Option<crate::built_up::Receipt>>(),size_of::<sop_core::network::GraphMemory>()];
        let alignments=[align_of::<usize>(),1,align_of::<sop_core::network::DriveBatch>(),align_of::<sop_core::network::WalkBatch>(),align_of::<Option<crate::built_up::Receipt>>(),align_of::<sop_core::network::GraphMemory>()];
        let row=fields.iter().sum::<usize>()+fields.len()*(alignments.into_iter().max().unwrap()-1)
            +2*size_of::<usize>()+128+11*(size_of::<TileId>()+size_of::<std::sync::Arc<usize>>())+12*size_of::<usize>();
        let row_delta=(tiles.len()-23)*row;
        peak_delta+=row_delta;
        let dom_peak=cache.counts().cpu_bytes;
        assert!(dom_peak<=768*1024*1024);
        drop((births,starts,runs,lanes,service,staging));
        assert_eq!(cache.counts().cpu_bytes,523_714_984+2*view+176*1024*1024);
        // R179's authentic row23 receipt, before its failed index replacement.
        // The old CycleView Graph invoice is measured by the Wasm compiler;
        // the 8B loan and R658's group links belong only to the Cache.
        let old_view=2_941_048usize;
        assert_eq!(view,old_view+8+4*(1024+20));
        let observed=33_419_961usize;
        // Actual target-Wasm cold Police invoices (compiler layout receipt):
        // State+Storage26176, View47904, Local4328, Search+Routes92296,
        // all2710 signal definitions/4016 heads980352. No officer/controller
        // birth is invented; later actual obligations keep their existing guard.
        let police=26_176+47_904+4328+92_296+980_352;
        assert!(observed+peak_delta+police-old_view<32*1024*1024,"full cold Graph: baseline={observed}, delta={peak_delta}, Police={police}, view={old_view}");
        assert_eq!(cache.counts().cpu_bytes,523_714_984+2*view+176*1024*1024);
        drop(candidate);assert!(cache.owns_temporary_cpu(&current));
        drop((cold,current,resident,network,crowd,occurrences,rows,drive,walk));
        assert_eq!(budget.usage().bytes,0);assert_eq!(cache.counts().cpu_bytes,0);
        eprintln!("actual Praha cold bus row23→24 +500m rows{} index/scatter/Network/selection/3Run+birth delta peak={peak_delta} (new Row receipts {row_delta}); observed Graph={observed}; moved picture={old_view}; Police={police}; Graph after peak={}; Cache current+candidate+Ground={} remaining={}; DOM={dom} peak={dom_peak}",tiles.len(),observed+peak_delta+police-old_view,523_714_984+2*view+176*1024*1024,768*1024*1024-(523_714_984+2*view+176*1024*1024));
    }
    #[test]
    fn metadata_absence_identity_limits_and_cancellation_are_not_empty_receipts() {
        let index=MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10}}"#).unwrap();
        for raw in [
            br#"{"i":0,"j":0,"box":[0,0,10,10]}"#.as_slice(),
            br#"{"i":1,"j":0,"box":[0,0,10,10],"drive":[],"walk":[]}"#,
            br#"{"i":0,"j":0,"box":[1,0,10,10],"drive":[],"walk":[]}"#,
        ] {
            assert!(Input::prepare_metadata(&index, TileId(0, 0), raw, &|| false).is_err());
        }
        let raw = br#"{"i":0,"j":0,"box":[0,0,10,10],"drive":[],"walk":[]}"#;
        assert!(Input::prepare_metadata(&index, TileId(0, 0), raw, &|| true).is_err());
        assert!(
            Input::prepare_metadata(&index, TileId(0, 0), &vec![b' '; METADATA_BYTES + 1], &|| false)
                .is_err()
        );
        let mut dense = raw[..raw.len()-1].to_vec();
        dense.extend_from_slice(br#","buildings":["#);
        for _ in 0..40000 { dense.extend_from_slice(br#"{"rings":[],"own":false},"#); }
        dense.pop();
        dense.extend_from_slice(b"]}");
        let read = |limit| Input::prepare_metadata_bounded(&index, TileId(0, 0), &dense, &|| false, limit);
        assert!(dense.len() > 512 * 1024 && read(32 * 1024 * 1024).is_ok());
        assert!(read(dense.len()).is_err());
        let empty = Input::prepare_metadata(&index, TileId(0, 0), raw, &|| false).unwrap();
        assert!(empty.drive.is_empty() && empty.walk.is_empty());
    }
}

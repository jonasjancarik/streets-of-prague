// Explicit complete synthetic source scene: certified empty onPolygons([])
// road/building inputs and source height with an explicit NaN region rejecting the second direction.
// Never a native missing-data fallback.
use sop_core::network::{DriveBatch, DriveGraph};
use sop_world::sign_placement::{
    self as signs,
    geometry::{self, NeverCancel, Packet},
    parking, raw,
};
use std::sync::Arc;
struct Scene;
impl signs::Environment for Scene {
    fn on_road(&mut self, _x: f64, _y: f64) -> Result<bool, signs::ProviderError> {
        Ok(false)
    }
    fn inside(&mut self, _x: f64, _y: f64) -> Result<bool, signs::ProviderError> {
        Ok(false)
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, signs::ProviderError> {
        Ok(if x > 25. && y > 9. { f64::NAN } else { 3.5 })
    }
}
pub struct Fixture {
    pub catalogue: parking::CatalogueOwner,
    pub graph: DriveGraph,
    pub batch: Arc<DriveBatch>,
    pub inputs: parking::TileInputs,
}
impl Fixture {
    pub fn new() -> Self {
        let raw = raw::decode_source(
            include_bytes!("../../../../tests/fixtures/atlas-binding-input.json"),
            raw::ReaderLimits::default(),
        )
        .unwrap()
        .unwrap();
        let asset = Arc::new(raw::admit_native(&raw, raw::AdmissionLimits::default()).unwrap());
        let catalogue =
            parking::CatalogueOwner::new(asset, parking::ParkingLimits::default()).unwrap();
        let mut graph = DriveGraph::default();
        let batch=Arc::new(graph.add_batch(serde_json::from_str(r#"[{"id":"atlas-source","u":"u","v":"v","hw":"residential","width":8,"kerb":[6,6],"pts":[[0,0],[100,0]]}]"#).unwrap()).unwrap());
        let sections = vec![parking::Section {
        bays: None,
            code: "P1-100".into(),
            category: "RES".into(),
            polys: vec![vec![vec![
                [-100., -100.],
                [500., -100.],
                [500., 100.],
                [-100., 100.],
            ]]],
        }];
        let inputs = parking::TileInputs::new(
            &graph,
            &batch,
            sections,
            vec![],
            [-100., -100., 500., 100.],
            parking::ParkingLimits::default(),
        )
        .unwrap();
        Self {
            catalogue,
            graph,
            batch,
            inputs,
        }
    }
    pub fn packet(&mut self, search: &str) -> Arc<Packet> {
        let candidate = parking::prepare_tile(
            &self.catalogue.snapshot(),
            &self.inputs.snapshot(),
            parking::Flags::from_search(search),
            parking::ParkingLimits::default(),
        )
        .unwrap();
        let committed = self.catalogue.commit(&self.inputs, candidate).unwrap();
        Arc::new(
            geometry::prepare_packet(
                &committed,
                &mut Scene,
                geometry::GeometryLimits::default(),
                &NeverCancel,
            )
            .unwrap(),
        )
    }
    pub fn release(mut self) {
        let batch = self.inputs.retire();
        drop(batch);
        let batch = Arc::try_unwrap(self.batch)
            .unwrap_or_else(|_| panic!("outstanding atlas/packet graph lease"));
        self.graph.release(batch).unwrap();
    }
}

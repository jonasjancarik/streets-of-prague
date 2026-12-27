//! Map-specific entrance pictures only. No metro interaction, tickets or rides.
//! JSON/Canvas decompression belongs to bounded cold workers, not refresh().
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, play::Ground};
use sop_render::{
    Renderer,
    metro_markers::{Instance, MAX_VISIBLE},
};
use sop_world::{
    MapIndex,
    metro_markers::{Catalogue, Placements, View},
    models::metro_markers::{DETAIL_SLOTS, PreparedMetroMarkers, Print},
};
use std::{mem::size_of, sync::Arc};

// Arrival and the marker can independently select the same genuine pavement.
// Leave the map, entrance, label and player exactly where Source put them.
#[cfg(not(target_arch="wasm32"))]
fn shaft_fade(root: [f64;4], [x,y,z]: [f64;3]) -> f32 {
    if !z.is_finite() || (root[1]-z).abs() > 0.6 { return 0.; }
    let distance = (root[0]-x).hypot(root[2]+y);
    let t = ((0.8-distance)/0.42).clamp(0.,1.);
    (0.94*t*t*(3.-2.*t)) as f32
}

// The overhead sign is a north-aligned 2.2 m square (metro.ts). Only
// attenuate the marker on the walker's actual floor. The icon stays
// anchored at the entrance and becomes opaque again over the last step.
#[cfg(not(target_arch="wasm32"))]
fn overview_fade(root: [f64;4], [x,y,z]: [f64;3]) -> f32 {
    if ![x,y,z].into_iter().all(f64::is_finite) || (root[1]-z).abs() > 0.6 { return 0.; }
    let distance = (root[0]-x).abs().max((root[2]+y).abs());
    let t = ((1.55-distance)/0.65).clamp(0.,1.);
    (t*t*(3.-2.*t)) as f32
}

pub struct Prepared {
    pub catalogue: Arc<Catalogue>,
    pub source: Option<PreparedMetroMarkers>,
}
impl Prepared {
    /// Bytes MUST come from the same data root as index (metro.json has no CRS).
    pub fn decode(index: Arc<MapIndex>, bytes: &[u8]) -> Result<Self> {
        Self::decode_with_rail(index, bytes, None)
    }
    pub fn decode_with_rail(index: Arc<MapIndex>, bytes: &[u8], trains: Option<Box<[u8]>>) -> Result<Self> {
        let catalogue = Arc::new(Catalogue::decode_with_rail(index, bytes, trains)?);
        // Entrances farther than32m from every available map tile cannot reach
        // loaded pavement with Source nearestWalkable(30). Újezd has none.
        let potential = catalogue.entrances().iter().any(|e| {
            [-32., 0., 32.].into_iter().any(|x| {
                [-32., 0., 32.]
                    .into_iter()
                    .any(|y| catalogue.available([e.point[0] + x, e.point[1] + y]))
            })
        });
        let source = potential
            .then(|| PreparedMetroMarkers::canonical(&catalogue))
            .transpose()?;
        Ok(Self { catalogue, source })
    }
    pub fn cpu_bytes(&self) -> usize {
        self.catalogue.retained_bytes()
            + self
                .source
                .as_ref()
                .map_or(0, PreparedMetroMarkers::retained_bytes)
    }
    /// Immutable applicability is the SAME prerequisite used by decode_request.
    /// All eight slot/Arc headers remain paid even when this map cannot request
    /// any print pixels. A different map requires its own Prepared owner.
    #[cfg(any(target_arch="wasm32",test))]
    pub fn detail_print_reservation_bytes(&self)->usize{
        DETAIL_SLOTS*(Print::retained_bytes_bound()-if self.source.is_none(){Print::pixel_bytes_bound()}else{0})
    }
}
struct Pending {
    serial: u64,
    epoch: u64,
    station: usize,
}
pub struct DecodeRequest {
    context: Arc<()>,
    serial: u64,
    epoch: u64,
    station: usize,
    source: PreparedMetroMarkers,
}
pub struct Completion {
    context: Arc<()>,
    serial: u64,
    epoch: u64,
    result: Result<Print>,
}
impl DecodeRequest {
    pub fn run(self) -> Completion {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.source.station_print(self.station)
        }))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("metro print worker panicked")));
        Completion {
            context: self.context,
            serial: self.serial,
            epoch: self.epoch,
            result,
        }
    }
}
pub struct State {
    prepared: Arc<Prepared>,
    placement: Placements,
    instances: Vec<Instance>,
    context: Arc<()>,
    pictures: [Option<Print>; DETAIL_SLOTS],
    uploaded: [bool; DETAIL_SLOTS],
    wanted: [usize; DETAIL_SLOTS],
    wanted_len: usize,
    few_reach:Option<f64>,
    /// Stairs one can walk down, and the place beside them where their sign stands.
    pub beside: Vec<[[f64;2];2]>,
    pending: Option<Pending>,
    serial: u64,
    epoch: u64,
    error: Option<String>,
}
#[derive(serde::Serialize)]
pub struct Status<'a> {
    pub stations: usize,
    pub entrances: usize,
    pub mapped_entrances: usize,
    pub source_ready: bool,
    pub cpu_bytes: usize,
    pub placement: sop_world::metro_markers::Status,
    pub instances: usize,
    pub detail_ready: usize,
    pub detail_wanted: usize,
    pub few_reach:Option<f64>,
    pub detail_enter_m:Option<f64>,
    pub detail_keep_m:Option<f64>,
    pub decode_pending: bool,
    pub error: Option<&'a str>,
}
impl State {
    #[cfg(target_arch="wasm32")]
    pub fn preparation_bytes(prepared:&Prepared)->usize{
        size_of::<Self>()+prepared.catalogue.entrances().len()*size_of::<sop_world::metro_markers::Placement>()
            +MAX_VISIBLE*size_of::<Instance>()+2*size_of::<usize>()
            +prepared.detail_print_reservation_bytes()+2*256*4
    }
    pub fn new(prepared: Arc<Prepared>) -> Self {
        Self {
            placement: Placements::new(prepared.catalogue.clone()),
            prepared,
            instances: Vec::with_capacity(MAX_VISIBLE),
            context: Arc::new(()),
            pictures: std::array::from_fn(|_| None),
            uploaded: [false; DETAIL_SLOTS],
            wanted: [0; DETAIL_SLOTS],
            wanted_len: 0,
            few_reach:None,
            beside: Vec::new(),
            pending: None,
            serial: 0,
            epoch: 0,
            error: None,
        }
    }
    pub fn prepared(&self) -> &Arc<Prepared> {
        &self.prepared
    }
    pub fn source(&self) -> Option<&PreparedMetroMarkers> {
        self.prepared().source.as_ref()
    }
    pub fn placements(&self) -> &Placements {
        &self.placement
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn clear_walker_silhouette(&mut self, walker: [f64;3], street: bool) {
        for instance in &mut self.instances {
            instance.shaft_fade = if street { shaft_fade(instance.root[3],walker) }
                else { overview_fade(instance.root[3],walker) };
        }
    }

    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }
    /// Source page-equivalent load resets pavement merging, not immutable assets.
    /// A real in-flight decode remains pending until its matching completion.
    #[cfg(target_arch="wasm32")]
    pub fn preflight_reset_scene(&self)->Result<()>{self.epoch.checked_add(1).context("metro scene serial")?;Ok(())}
    pub fn reset_scene(&mut self) -> Result<()> {
        self.epoch = self.epoch.checked_add(1).context("metro scene serial")?;
        self.placement.reset();
        self.instances.clear();
        self.wanted_len = 0;
        self.error = None;
        Ok(())
    }
    pub fn gpu_reset(&mut self) {
        self.uploaded = [false; DETAIL_SLOTS];
    }
    pub fn refresh(
        &mut self,
        world: &impl Ground,
        point: [f64;2],
        source_radius: f64,
        street: bool,
        few_reach:f64,
    ) -> Result<()> {
        self.instances.clear();
        self.wanted_len = 0;
        let result = self.refresh_inner(world, point, source_radius, street,few_reach);
        if result.is_ok(){self.few_reach=Some(few_reach);}
        if let Err(ref e) = result {
            self.instances.clear();
            self.wanted_len = 0;
            self.record_error(e);
        }
        result
    }
    fn refresh_inner(
        &mut self,
        world: &impl Ground,
        point: [f64;2],
        source_radius: f64,
        street: bool,
        few_reach:f64,
    ) -> Result<()> {
        ensure!(
            source_radius.is_finite() && (0.0..=4036.).contains(&source_radius),
            "metro source view radius"
        );
        let source = &self.prepared.catalogue;
        self.placement.sync(
            View {
                eye: point,
                radius: source_radius + 60.,
                street,
                few_reach,
            },
            |x, y| {
                if !source.available([x, y]) {
                    Some(255)
                } else {
                    sop_core::support::untracked_cell(world, x, y)
                }
            },
            |x, y| world.ready(x, y).then(|| sop_core::support::guess(world,x,y).1),
        )?;
        for (i, row) in self.placement.rows().iter().enumerate() {
            if !row.shown {
                continue;
            }
            ensure!(
                self.instances.len() < MAX_VISIBLE,
                "metro visible entrance cap"
            );
            let station = source.entrances()[i].station;
            if row.detail && !self.wanted[..self.wanted_len].contains(&station) {
                ensure!(
                    self.wanted_len < DETAIL_SLOTS,
                    "metro simultaneous station print cap"
                );
                self.wanted[self.wanted_len] = station;
                self.wanted_len += 1;
            }
            let far = |b: &[[f64;2];2]| (b[0][0]-row.point[0]).hypot(b[0][1]-row.point[1]);
            let stand = self.beside.iter().filter(|b| far(b) < 9.).min_by(|a, b| far(a).total_cmp(&far(b)))
                .filter(|_| street).map_or(row.point, |b| b[1]);
            self.instances.push(Instance {
                key: i as u32,
                station,
                root: [
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [stand[0], row.height.unwrap(), -stand[1], 1.],
                ],
                angle: row.facing,
                detail: row.detail,
                shaft_fade: 0.,
            });
        }
        Ok(())
    }
    /// One physical decode at a time, including stale scene completions. No
    /// decompression, allocation or IO when the visible station set is unchanged.
    pub fn decode_request(&mut self) -> Result<Option<DecodeRequest>> {
        if self.pending.is_some() || self.error.is_some() {
            return Ok(None);
        }
        let Some(station) = self.wanted[..self.wanted_len].iter().copied().find(|i| {
            !self
                .pictures
                .iter()
                .flatten()
                .any(|p| p.station() == Some(*i))
        }) else {
            return Ok(None);
        };
        let Some(source) = self.source().cloned() else {
            return Ok(None);
        };
        let serial = self.serial.checked_add(1).context("metro decode serial")?;
        self.serial = serial;
        self.pending = Some(Pending {
            serial,
            epoch: self.epoch,
            station,
        });
        Ok(Some(DecodeRequest {
            context: self.context.clone(),
            serial,
            epoch: self.epoch,
            station,
            source,
        }))
    }
    pub fn complete(&mut self, completion: Completion) -> Result<bool> {
        if !Arc::ptr_eq(&completion.context, &self.context)
            || !self
                .pending
                .as_ref()
                .is_some_and(|p| p.serial == completion.serial && p.epoch == completion.epoch)
        {
            return Ok(false);
        }
        let pending = self.pending.take().unwrap();
        if pending.epoch != self.epoch || !self.wanted[..self.wanted_len].contains(&pending.station)
        {
            return Ok(false);
        }
        let picture = match completion.result {
            Ok(p) => p,
            Err(e) => {
                self.record_error(&e);
                return Err(e);
            }
        };
        ensure!(
            picture.station() == Some(pending.station)
                && self.source().is_some_and(|s| s.owns_print(&picture)),
            "metro decoded print owner"
        );
        let slot = self
            .pictures
            .iter()
            .position(|p| {
                p.is_none()
                    || !self.wanted[..self.wanted_len]
                        .contains(&p.as_ref().unwrap().station().unwrap())
            })
            .context("metro decoded slot reservation")?;
        self.pictures[slot] = Some(picture);
        self.uploaded[slot] = false;
        Ok(true)
    }
    /// Called only after actual-camera refresh, immediately before window/capture
    /// draw. Cold completions upload into retained arrays; unchanged draws only
    /// update the bounded pose/material buffers. Actual sky.dark supplies dark.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        camera: Camera,
        aspect: f32,
        street: bool,
        dark: f64,
    ) -> Result<()> {
        let Some(source) = self.source().cloned() else {
            renderer.clear_metro_markers();
            return Ok(());
        };
        if !renderer.metro_markers_ready() {
            return Ok(());
        }
        for (i, p) in self.pictures.iter().enumerate() {
            if !self.uploaded[i]
                && let Some(p) = p
            {
                renderer.upload_metro_print(&source, i, p)?;
                self.uploaded[i] = true;
            }
        }
        renderer.update_metro_markers(
            &source,
            camera,
            aspect,
            street,
            1.,
            dark as f32,
            self.instances(),
        )
    }
    fn record_error(&mut self, error: &anyhow::Error) {
        let s = error.to_string();
        self.error = Some(s.chars().take(256).collect());
    }
    pub fn status(&self) -> Status<'_> {
        Status {
            stations: self.prepared.catalogue.stations().len(),
            entrances: self.prepared.catalogue.entrances().len(),
            mapped_entrances: self.prepared.catalogue.in_map_entrances(),
            source_ready: self.source().is_some(),
            cpu_bytes: size_of::<Self>()
                + self.prepared.cpu_bytes()
                + std::mem::size_of_val(self.placement.rows())
                + self.instances.capacity() * size_of::<Instance>()
                + self
                    .pictures
                    .iter()
                    .flatten()
                    .map(Print::retained_bytes)
                    .sum::<usize>()
                + self.error.as_ref().map_or(0, String::capacity),
            placement: self.placement.status(),
            instances: self.instances.len(),
            detail_ready: self.wanted[..self.wanted_len]
                .iter()
                .filter(|&&s| {
                    self.pictures
                        .iter()
                        .flatten()
                        .any(|p| p.station() == Some(s))
                })
                .count(),
            detail_wanted: self.wanted_len,
            few_reach:self.few_reach,
            detail_enter_m:self.few_reach.map(|r|55.*r),
            detail_keep_m:self.few_reach.map(|r|55.*r*1.15),
            decode_pending: self.pending.is_some(),
            error: self.error.as_deref(),
        }
    }
}

#[cfg(test)]
mod invoice_tests {
    use super::*;
    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn malostranska_walkthrough_keeps_other_floors_and_nearby_signs_opaque() {
        let root = [-4020.,10.708759898532549,-3466.9,1.];
        let fade = |dx:f64,dz:f64| shaft_fade(root,[root[0]+dx,-root[2],root[1]+dz]);
        assert!(fade(0.,0.)>0.9);
        assert!(fade(0.,0.)>fade(0.56,0.) && fade(0.56,0.)>fade(0.75,0.));
        assert_eq!(fade(1.,0.),0.);
        assert_eq!(fade(0.,3.),0.);
        assert_eq!(fade(0.,-3.),0.);
    }

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn overhead_metro_cutaway_tracks_the_square_on_the_same_floor() {
        let root=[-4020.,10.,-3466.9,1.];
        let fade=|dx:f64,dy:f64,dz:f64|overview_fade(root,[root[0]+dx,-root[2]+dy,root[1]+dz]);
        assert_eq!(fade(0.,0.,0.),1.);
        assert_eq!(fade(0.85,-0.85,0.),1.);
        assert!(fade(1.1,0.,0.)>fade(1.4,0.,0.));
        assert_eq!(fade(0.,-1.6,0.),0.);
        assert_eq!(fade(0.,0.,-3.),0.);
        assert_eq!(fade(0.,0.,3.),0.);
    }

    #[test]
    fn actual_empty_metro_print_pixels_yield_required_ground_credit(){
        use sop_world::streaming::{Budget,Cache};
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let prepared=|area:&str|{
            let root=public.join(format!("data/{area}_now"));
            let map=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
            Prepared::decode(map,&std::fs::read(root.join("metro.json")).unwrap()).unwrap()
        };
        let ujezd=prepared("ujezd");let praha=prepared("praha");
        assert!(ujezd.source.is_none()&&ujezd.catalogue.in_map_entrances()==0);
        assert!(praha.source.is_some()&&praha.catalogue.in_map_entrances()>0);
        let full=DETAIL_SLOTS*Print::retained_bytes_bound();
        let pixels=DETAIL_SLOTS*Print::pixel_bytes_bound();
        assert_eq!(praha.detail_print_reservation_bytes(),full,"every applicable map still prepays all eight prints");
        assert_eq!(ujezd.detail_print_reservation_bytes(),full-pixels,"all slot/Arc headers remain paid");
        assert_eq!(pixels,10_747_904);
        let cpu=768*1024*1024;let headroom=308_584_830;let ground=318_767_104;let actual_old_metro=10_906_621;
        let cache=Cache::<()>::new(Budget{cpu_bytes:cpu,..Default::default()}).unwrap();
        let other=cache.reserve_temporary_cpu(cpu-headroom-actual_old_metro).unwrap();
        let mut metro=cache.reserve_temporary_cpu(actual_old_metro).unwrap();
        assert_eq!(cache.cpu_headroom(),headroom);
        assert!(cache.reserve_temporary_cpu(ground).is_none(),"preserved R172 actual held-ground deficit");
        // This is the same cold-to-retained loan shrink at publication; there
        // are no decoded pixels or escaped print workers under source=None.
        metro.shrink_to(actual_old_metro-pixels).unwrap();
        let worker=cache.reserve_temporary_cpu(ground).expect("required actual304MiB worker fits after only impossible pixels are unreserved");
        assert_eq!(cache.cpu_headroom(),565_630);
        assert_eq!(metro.bytes(),158_717);
        assert_eq!(other.bytes(),cpu-headroom-actual_old_metro,"no Scene/actor/donor credit lent or refunded");
        drop(worker);drop(metro);drop(other);assert_eq!(cache.cpu_headroom(),cpu);
        eprintln!("R172 exact held Ground318767104B: old shortfall10182274B; impossible pixel allowance{pixels}B; remaining565630B; catalogue/headers/actors/donors unchanged");
    }
}

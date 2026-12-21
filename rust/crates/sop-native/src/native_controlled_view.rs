//! One actual controlled city's retained picture/history owner. No gameplay,
//! clock, camera policy, pipelines or resources are created here. GPU absence
//! skips prepare; a proven same-epoch return hands picture history to the near
//! bank. External wheel history additionally survives renderer recreation.
use crate::presentation::{ControlledFourWheel, ControlledRole};
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, city_identity::CityActorId};
use sop_render::{
    Renderer,
    near_city_cars::{
        NearView,
        player::{ControlledMotion, DrivenInstance},
    },
};
use sop_world::models::near_traffic::PreparedNearTraffic;

struct Owned {
    epoch: u32,
    motion: ControlledMotion,
}
#[derive(Default)]
pub struct State {
    owned: Option<Owned>,
    packet: Option<DrivenInstance>,
    role: Option<ControlledRole>,
    awaiting_return: bool,
    prepares: u64,
    handoffs: u64,
    last_returned: Option<(u32, CityActorId)>,
    /// External wheel phase/registration survives a renderer-only reset even
    /// after the real lease has returned to Motion. This is picture history,
    /// never a second Car or CityActorLease.
    external_returned:Option<Owned>,
}
pub struct Inputs<'a> {
    pub epoch: u32,
    pub source: &'a PreparedNearTraffic,
    pub body: Option<ControlledFourWheel>,
    /// Actual private Motion/Bridge returned lease/pose identity; never inferred
    /// from a missing body, a traffic actor or a caller-provided ready boolean.
    pub returned_id: Option<CityActorId>,
    pub renderer: &'a mut Renderer,
    pub camera: Camera,
    pub aspect: f32,
    pub view: NearView,
}
#[derive(Debug, PartialEq, Eq)]
enum Change {
    Empty,
    Body,
    Pending,
    Return,
    History,
}
impl State {
    /// Run before moving a game lease. An error never replaces an existing pair.
    pub fn can_adopt(&self, epoch: u32) -> Result<()> {
        ensure!(
            epoch != 0,
            "controlled view requires actual nonzero scene epoch"
        );
        ensure!(
            self.owned.is_none() && self.packet.is_none(),
            "controlled history still owned; complete actual return first"
        );
        Ok(())
    }
    pub fn adopt(&mut self, epoch: u32, motion: ControlledMotion) -> Result<()> {
        self.can_adopt(epoch)?;
        if self.external_returned.as_ref().is_some_and(|o|o.motion.id()==motion.id()){self.external_returned=None;}
        self.owned = Some(Owned { epoch, motion });
        self.role = None;
        self.awaiting_return = false;
        Ok(())
    }
    /// Whole-scene replacement only; device recreation must retain this State.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn id(&self) -> Option<CityActorId> {
        self.owned.as_ref().map(|o| o.motion.id())
    }
    pub fn history_id(&self)->Option<CityActorId>{self.id().or_else(||self.external_returned.as_ref().map(|o|o.motion.id()))}
    pub fn has_external_history(&self)->bool{self.external_returned.is_some()}
    pub fn epoch(&self) -> Option<u32> {
        self.owned.as_ref().map(|o| o.epoch)
    }
    pub fn packet(&self) -> Option<&DrivenInstance> {
        self.packet.as_ref()
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
    }
    /// Diagnostic JSON allocation is explicit; prepare itself stores fixed data.
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"id":self.id(),"epoch":self.epoch(),"role":self.role,
            "registration":self.owned.as_ref().and_then(|o|o.motion.registration()),
            "packet_ready":self.packet.is_some(),"near":self.packet.as_ref().is_some_and(|p|p.near()),
            "external_wheels":self.packet.as_ref().and_then(|p|p.external_wheels()).map(|e|e.values),
            "external_returned":self.external_returned.as_ref().map(|o|serde_json::json!({"epoch":o.epoch,"id":o.motion.id(),"registration":o.motion.registration()})),
            "pending_return":self.awaiting_return,
            "prepares":self.prepares,"handoffs":self.handoffs,"last_returned":self.last_returned,
            "cpu_bytes":self.retained_bytes()})
    }
    fn change(
        &self,
        epoch: u32,
        body: Option<ControlledFourWheel>,
        returned: Option<CityActorId>,
    ) -> Result<Change> {
        if let Some(o) = &self.owned {
            ensure!(o.epoch == epoch, "controlled view scene epoch mismatch");
        }
        if let Some(body) = body {
            ensure!(
                returned.is_none(),
                "body cannot also be a returned loose lease"
            );
            let o = self
                .owned
                .as_ref()
                .context("controlled picture was not cold-adopted")?;
            ensure!(o.motion.id() == body.id, "foreign controlled body lease");
            return Ok(Change::Body);
        }
        if let Some(returned) = returned {
            if self.owned.is_none()&&let Some(o)=&self.external_returned{
                ensure!(o.epoch==epoch&&o.motion.id()==returned,"foreign/stale external history");
                return Ok(Change::History);
            }
            let o = self
                .owned
                .as_ref()
                .context("no retained history for returned lease")?;
            ensure!(o.motion.id() == returned, "foreign returned body lease");
            return Ok(Change::Return);
        }
        Ok(if self.owned.is_some() {
            Change::Pending
        } else {
            Change::Empty
        })
    }
    fn picture(
        &mut self,
        source: &PreparedNearTraffic,
        body: ControlledFourWheel,
        camera: Camera,
        aspect: f32,
        view: NearView,
    ) -> Result<()> {
        let owned = self.owned.as_mut().context("controlled motion absent")?;
        let packet = owned
            .motion
            .prepare_picture(source, camera, aspect, view, body.driven_input(), body.accepted_phase)?;
        self.packet = Some(packet);
        self.role = Some(body.role);
        self.awaiting_return = false;
        self.prepares = self.prepares.saturating_add(1);
        Ok(())
    }
    pub fn prepare(&mut self, input: Inputs<'_>) -> Result<()> {
        match self.change(input.epoch, input.body, input.returned_id)? {
            Change::Body => {
                input.renderer.check_near_city_source(input.source)?;
                self.picture(
                    input.source,
                    input.body.unwrap(),
                    input.camera,
                    input.aspect,
                    input.view,
                )?;
            }
            Change::Return => {
                let owned = self.owned.as_ref().unwrap();
                // Genuine owner/source/device/generation checks happen in the
                // renderer before it acknowledges history-only restoration.
                input
                    .renderer
                    .restore_near_city_motion(input.source, &owned.motion)?;
                self.last_returned = Some((owned.epoch, owned.motion.id()));
                if owned.motion.external_history(){
                    self.external_returned=self.owned.take();
                }else{self.owned=None;}
                self.packet = None;
                self.role = None;
                self.awaiting_return = false;
                self.handoffs = self.handoffs.saturating_add(1);
            }
            Change::History=>{
                input.renderer.restore_near_city_motion(input.source,&self.external_returned.as_ref().unwrap().motion)?;
            }
            Change::Pending | Change::Empty => {
                self.packet = None;
                self.role = None;
                self.awaiting_return = self.owned.is_some();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
        presentation::Transform,
        vehicle::FourWheelClass,
    };
    #[test]
    #[ignore = "requires existing actual source near-traffic cache; CPU planning only, no device claim"]
    fn actual_motion_epoch_identity_and_pending_return_plan_are_explicit() {
        for class in [
            FourWheelClass::Sedan,
            FourWheelClass::Van,
            FourWheelClass::Suv,
            FourWheelClass::Estate,
            FourWheelClass::Coupe,
            FourWheelClass::Pickup,
        ] {
            actual_motion_for_class(class);
        }
    }
    fn actual_motion_for_class(class: FourWheelClass) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let public = std::env::var_os("SOP_NATIVE_PUBLIC")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("public"));
        let cache = std::fs::read(
            std::env::var_os("SOP_NEAR_TRAFFIC_CACHE")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| root.join(".codex-attachments/cache/near-traffic-v1.bin")),
        )
        .unwrap();
        let source = PreparedNearTraffic::decode(
            &cache,
            &std::fs::read(public.join("cars.glb")).unwrap(),
        )
        .unwrap();
        let seats = sop_world::models::avatar::AvatarDriverSeats::prepare(
            &std::fs::read(public.join("car-drivers.glb")).unwrap(),
        )
        .unwrap();
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
        let lease = ids.allocate().unwrap();
        let other = ids.allocate().unwrap();
        let motion = || ControlledMotion::new(&source, lease.id(), class).unwrap();
        let mut state = State::default();
        assert!(state.can_adopt(0).is_err());
        state.adopt(1, motion()).unwrap();
        let before = state.status();
        assert!(state.adopt(2, motion()).is_err());
        assert_eq!(state.status(), before);
        let body = ControlledFourWheel {
            accepted_phase: None,
            dents:Default::default(),
            external:None,
            id: lease.id(),
            class,
            transform: Transform {
                origin: [1., -8., 0.],
                axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            },
            paint: [0.2, 0.3, 0.4, 1.],
            lamps: 0,
            position: [1., -8.],
            heading: 0.,
            steering: 0.,
            occupied: true,
            forward_speed: 0.,
            travel: [0.; 4],
            doors: [0.; 4],
            role: ControlledRole::Seated,
        };
        assert!(state.change(2, Some(body), None).is_err());
        assert_eq!(state.status(), before);
        assert!(
            state
                .change(
                    1,
                    Some(ControlledFourWheel {
                        id: other.id(),
                        ..body
                    }),
                    None
                )
                .is_err()
        );
        assert!(state.change(1, None, Some(other.id())).is_err());
        assert!(state.change(1, Some(body), Some(lease.id())).is_err());
        let camera = Camera {
            eye: [0., 2., 8.],
            target: [0., 1., 0.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        };
        sop_render::near_city_cars::player::preflight_seat(
            &source,
            &seats,
            class,
            body.transform.render_matrix_f64(),
        )
        .unwrap();
        assert_eq!(state.change(1, Some(body), None).unwrap(), Change::Body);
        state
            .picture(
                &source,
                body,
                camera,
                1.5,
                NearView {
                    cockpit: None,
                    street: true,
                    reach: 30.,
                },
            )
            .unwrap();
        let view = NearView {
            street: true,
            reach: 30.,
            cockpit: None,
        };
        let packet = state.packet().unwrap();
        let layout = &source.get(class).unwrap().cabin_layout;
        let expected = seats
            .put_at(
                [layout[9] - 0.14, layout[3] + 0.205, -layout[10], layout[5]],
                packet.registration().unwrap(),
                false,
                body.transform.render_matrix_f64(),
                None,
            )
            .unwrap();
        assert_eq!(
            packet.seat(&source, &seats).unwrap().unwrap().seat,
            expected
        );
        if class == FourWheelClass::Van {
            let sedan = &source.get(FourWheelClass::Sedan).unwrap().cabin_layout;
            assert_ne!(layout[3], sedan[3]);
            assert_ne!(layout[5], sedan[5]);
            // Cabin::Ordinary uses the Van's own layout. Entry still cannot
            // claim an occupied cockpit before the boarding handoff.
            let eye = NearView { cockpit: Some(lease.id()), ..view };
            let entering = ControlledFourWheel {
                occupied: false, role: ControlledRole::Entering, ..body
            };
            let before = state.status();
            assert!(state.picture(&source, entering, camera, 1.5, eye).is_err());
            assert_eq!(state.status(), before);
            state.picture(&source, body, camera, 1.5, eye).unwrap();
            let seated = state.packet().unwrap();
            assert_eq!(seated.id(), lease.id());
            assert_eq!(seated.seat(&source, &seats).unwrap().unwrap().seat, expected);
        }
        for _ in 0..32 {
            state.picture(&source, body, camera, 1.5, view).unwrap();
        }
        let plate = state.packet().unwrap().registration();
        assert!(plate.is_some());
        let current = state.status();
        assert!(
            state
                .picture(
                    &source,
                    ControlledFourWheel {
                        class: FourWheelClass::Hatch,
                        ..body
                    },
                    camera,
                    1.5,
                    NearView {
                        cockpit: None,
                        street: true,
                        reach: 30.
                    }
                )
                .is_err()
        );
        assert_eq!(state.status(), current);
        // Merely losing a body/renderer is not a returned-lease receipt. This
        // pure plan check never invokes or fabricates successful GPU restore.
        assert_eq!(state.change(1, None, None).unwrap(), Change::Pending);
        assert_eq!(state.id(), Some(lease.id()));
        assert!(state.can_adopt(1).is_err());
        assert_eq!(
            state.change(1, None, Some(lease.id())).unwrap(),
            Change::Return
        );
        assert_eq!(state.packet().unwrap().registration(), plate);
        state.reset();
        assert!(state.id().is_none() && state.packet().is_none());
        assert!(state.can_adopt(2).is_ok());
        println!(
            "controlled-view fixed CPU={} (diagnostic JSON excluded)",
            state.retained_bytes()
        );
    }
}

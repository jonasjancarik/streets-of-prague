//! Browser seated first-person eye. The SAME native in-cab eye
//! (`sop-native/src/native_vehicle_eye.rs`, compiled here unchanged: car.ts
//! VR_SEAT from the actual prepared cabin, Source VR_CAB for the procedural
//! buses, native neutral pitch, close dashboard near plane) placed on the same
//! body transform the browser draws that body with. No camera clock, smoothing,
//! physics or seat of its own: the frame is a pure function of the current
//! Game look and that transform, so it is settled on the first frame.
//!
//! Families (native prepare_cockpit order): saved Bus/Minibus (Source VR_CAB),
//! then the saved ordinary body (Hatch: the formed Hatch cabin; Sedan: the
//! formed Sedan cabin; Van/SUV/Estate/Pickup/Taxi/Coupe: that near body's
//! cabin), otherwise the Original Hatch (formed Hatch cabin, detailed profiles
//! only). Two-wheelers and every refusal keep the chase camera, as native.
//! The cockpit bits (own glass and SELF hidden) are set only while this frame
//! is actually the camera.
use sop_core::{
    Camera,
    city_identity::CityActorId,
    play::{Game, View},
    presentation::Transform,
};

#[allow(
    dead_code,
    reason = "shared native module; the browser admits only its own families"
)]
#[path = "../../sop-native/src/native_vehicle_eye.rs"]
mod vehicle_eye;
pub use vehicle_eye::{Cabin, Error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Body {
    OriginalHatch,
    City(CityActorId),
    Bus(CityActorId),
}
/// The body the player is seated in this frame, with its actual cabin and
/// the transform it is drawn with.
pub struct Seat<'a> {
    pub body: Body,
    pub cabin: Cabin<'a>,
    pub transform: Transform,
}
pub enum Decision {
    /// The in-cab eye is the camera; set this body's cockpit bits.
    Eye(Camera),
    /// Not seated in first person, or no cabin for this body: chase camera.
    Chase,
    /// Malformed cabin/transform/look: keep the previous frame's camera and
    /// cockpit (native), never a guessed seat.
    Hold,
}
#[derive(Default)]
pub struct Cockpit {
    current: Option<(Body, vehicle_eye::Frame)>,
    refusal: Option<Error>,
    frames: u64,
}
impl Cockpit {
    /// `seat` is None when the host has no drawn body for the eye yet (GPU
    /// family or support not ready): Unready, chase camera.
    pub fn update(&mut self, game: &Game, immersive: bool, seat: Option<Seat<'_>>) -> Decision {
        self.refusal = None;
        // A headset keeps its own eyes; other views and boarding use the chase.
        if immersive || game.view != View::Eye || !game.driving || game.boarding.play.is_some() {
            self.current = None;
            return Decision::Chase;
        }
        if game.car.two_wheel().is_some() {
            // Native: cycles keep the ordinary chase path.
            self.current = None;
            self.refusal = Some(Error::UnsupportedBody);
            return Decision::Chase;
        }
        let Some(seat) = seat else {
            self.current = None;
            self.refusal = Some(Error::Unready);
            return Decision::Chase;
        };
        match vehicle_eye::frame(game, seat.cabin, seat.transform) {
            Ok(frame) => {
                self.current = Some((seat.body, frame));
                self.frames += 1;
                Decision::Eye(frame.camera)
            }
            Err(error @ (Error::Unready | Error::UnsupportedBody | Error::Inactive)) => {
                self.current = None;
                self.refusal = Some(error);
                Decision::Chase
            }
            Err(error) => {
                self.refusal = Some(error);
                Decision::Hold
            }
        }
    }
    /// The body whose cockpit bits belong to the current camera.
    pub fn body(&self) -> Option<Body> {
        self.current.map(|(body, _)| body)
    }
    pub fn city(&self) -> Option<CityActorId> {
        match self.body() {
            Some(Body::City(id) | Body::Bus(id)) => Some(id),
            _ => None,
        }
    }
    pub fn original(&self) -> bool {
        self.body() == Some(Body::OriginalHatch)
    }
    /// A Source load or a new scene: the next frame decides afresh.
    pub fn reset(&mut self) {
        self.current = None;
        self.refusal = None;
    }
    pub fn status(&self, render: Option<sop_render::CockpitVisibility>) -> serde_json::Value {
        serde_json::json!({"profile":self.current.map(|_|vehicle_eye::PROFILE),"body":self.body(),
            "local_eye":self.current.map(|(_,f)|f.local_eye),"eye":self.current.map(|(_,f)|f.camera.eye),
            "fov":self.current.map(|(_,f)|f.camera.fov),"near":self.current.map(|(_,f)|f.camera.near),
            "hide_self":self.current.is_some_and(|(_,f)|f.visibility.hide_self),
            "hide_own_glazing":self.current.is_some_and(|(_,f)|f.visibility.hide_own_glazing),
            "refusal":self.refusal.map(|e|format!("{e:?}")),"frames":self.frames,"render":render})
    }
}

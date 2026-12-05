//! Canonical Source camPos/height follow, shared by Native lamps and browser weather.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub point: [f64; 2],
    pub velocity: [f64; 2],
    pub height: f64,
    pub lead: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct View {
    pub point: [f64; 2],
    pub height: f64,
    pub radius: f64,
    pub box_xy: Option<[f64; 2]>,
}
#[derive(Clone, Copy, Default)]
pub struct ViewOrigin {
    epoch: Option<u32>,
    point: [f64; 2],
    height: f64,
}
impl ViewOrigin {
    pub const fn epoch(&self) -> Option<u32> {
        self.epoch
    }
    /// Genuine same-map Scene publication may retain this accepted Source view.
    pub fn rebind_epoch(&mut self, epoch: u32) {
        self.epoch = Some(epoch);
    }

    /// Existing accepted camera dt (zero while held), not Clock/Game elapsed.
    /// Source's initial height100, actor look lead, dt4 follow, independent
    /// overview-height spring, and genuine Photo target are explicit inputs.
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source camera/Photo/timing inputs remain explicit"
    )]
    pub fn update(
        &mut self,
        epoch: u32,
        actor: Actor,
        zoom: f64,
        photo: Option<[f64; 2]>,
        street: bool,
        fov: f64,
        aspect: f64,
        dt: f64,
    ) -> Result<View> {
        ensure!(
            actor
                .point
                .into_iter()
                .chain(actor.velocity)
                .chain([actor.height, actor.lead, zoom, fov, aspect, dt])
                .all(f64::is_finite)
                && actor.height > 0.
                && zoom > 0.
                && aspect > 0.
                && (1. ..179.).contains(&fov)
                && (0. ..=1.).contains(&dt),
            "lamp actual view inputs"
        );
        if self.epoch != Some(epoch) {
            self.epoch = Some(epoch);
            self.point = actor.point;
            self.height = 100.;
        }
        let wanted = actor.height * zoom;
        self.height +=
            (wanted - self.height) * (dt * if wanted > self.height { 1.6 } else { 0.9 }).min(1.);
        let target =
            std::array::from_fn::<_, 2, _>(|i| actor.point[i] + actor.velocity[i] * actor.lead);
        for (i, t) in target.into_iter().enumerate() {
            self.point[i] += (t - self.point[i]) * (dt * 4.).min(1.);
        }
        if let Some(p) = photo {
            ensure!(p.into_iter().all(f64::is_finite), "lamp Photo target");
            self.point = p;
        }
        let half = self.height * (fov.to_radians() * 0.5).tan();
        let radius = half * 1_f64.hypot(aspect) + 25.;
        ensure!(
            radius.is_finite() && radius > 0. && radius <= 2400.,
            "lamp Source view radius bound"
        );
        Ok(View {
            point: self.point,
            height: self.height,
            radius,
            box_xy: (!street && photo.is_none()).then_some([half * aspect + 6., half + 6.]),
        })
    }
}

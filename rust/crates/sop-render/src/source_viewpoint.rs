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
    /// Genuine same-map Scene publication may retain an already accepted view.
    /// A cold owner has no view to retain: leave it uninitialized so its first
    /// update still installs the actual actor point and Source height100.
    pub fn rebind_epoch(&mut self, epoch: u32) {
        self.epoch = self.epoch.map(|_| epoch);
    }

    /// Rebinding a genuinely relocated player starts at that player's new
    /// Source origin. Same-position stops and device recreation retain follow.
    pub fn rebind_player_epoch(&mut self,epoch:u32,before:[f64;2],after:[f64;2])->Result<()> {
        ensure!(epoch>0&&before.into_iter().chain(after).all(f64::is_finite),"Source relocated view inputs");
        if before!=after{*self=Self::default();}
        self.rebind_epoch(epoch);Ok(())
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
        self.project(street || photo.is_some(), fov, aspect)
    }

    /// The native host already advanced camPos and height for this frame.
    /// Publishing to the light and weather maps must not advance them again.
    pub fn publish(&mut self, epoch:u32, point:[f64;2], height:f64, street:bool, fov:f64, aspect:f64) -> Result<View> {
        ensure!(point.into_iter().chain([height,fov,aspect]).all(f64::is_finite)
            && height>0. && aspect>0. && (1. ..179.).contains(&fov), "published Source view inputs");
        let next=Self{epoch:Some(epoch),point,height};
        let view=next.project(street,fov,aspect)?;
        *self=next;
        Ok(view)
    }
    fn project(&self, street:bool, fov:f64, aspect:f64) -> Result<View> {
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
            box_xy: (!street).then_some([half * aspect + 6., half + 6.]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_view_does_not_apply_a_second_spring_or_rewind_on_repeated_refresh() {
        let mut origin=ViewOrigin::default();
        let actor=Actor{point:[18.,9.],velocity:[3.,-4.],height:161.,lead:0.5};
        let expected=ViewOrigin::default().update(4,actor,1.,None,false,55.,1.5,0.05).unwrap();
        for _ in 0..3 {
            let view=origin.publish(4,[18.3,8.6],104.88,false,55.,1.5).unwrap();
            assert_eq!(view.point,expected.point);
            assert!((view.height-expected.height).abs()<1e-10);
            assert!((view.radius-expected.radius).abs()<1e-10);
            assert!(view.box_xy.is_some());
        }
        assert!(origin.publish(5,[0.,0.],1e9,false,55.,1.5).is_err());
        assert_eq!(origin.epoch(),Some(4));
        let held=origin.update(4,actor,1.,None,true,55.,1.5,0.).unwrap();
        assert_eq!(held.point,expected.point);
        assert!(held.box_xy.is_none());
    }

    #[test]
    fn cold_publication_rebind_preserves_first_source_view_initialization() {
        let actor = Actor {
            point: [-4.871159071578785, -241.0456719457111],
            velocity: [0., 0.],
            height: 100.,
            lead: 0.3,
        };
        let mut cold = ViewOrigin::default();
        cold.rebind_epoch(7);
        assert_eq!(cold.epoch(), None);
        let view = cold.update(7, actor, 1., None, true, 55., 1.5, 0.).unwrap();
        let fresh = ViewOrigin::default()
            .update(7, actor, 1., None, true, 55., 1.5, 0.)
            .unwrap();
        assert_eq!(cold.epoch(), Some(7));
        assert_eq!(view.point, actor.point);
        assert_eq!(view.height, 100.);
        assert_eq!(view.radius.to_bits(), fresh.radius.to_bits());
        assert_eq!(view.box_xy, fresh.box_xy);
    }

    #[test]
    fn stopped_same_map_rebind_keeps_the_accepted_follow_recipe() {
        let actor = Actor {
            point: [35., -120.],
            velocity: [8., -3.],
            height: 160.,
            lead: 0.7,
        };
        let mut origin = ViewOrigin::default();
        let accepted = origin
            .update(3, actor, 1.5, None, false, 55., 1.5, 0.1)
            .unwrap();
        origin.rebind_epoch(4);
        assert_eq!(origin.epoch(), Some(4));
        let held = origin
            .update(4, actor, 1.5, None, false, 55., 1.5, 0.)
            .unwrap();
        assert_eq!(
            held.point.map(f64::to_bits),
            accepted.point.map(f64::to_bits)
        );
        assert_eq!(held.height.to_bits(), accepted.height.to_bits());
        assert_eq!(held.radius.to_bits(), accepted.radius.to_bits());
        assert_eq!(held.box_xy, accepted.box_xy);
    }
    #[test]
    fn real_player_relocation_reinitializes_only_the_replaced_source_origin() {
        let old=Actor{point:[-3913.10089437618,2053.5202318775378],velocity:[0.;2],height:112.4622357028481,lead:0.3};
        let actor=Actor{point:[2.7,-184.],velocity:[0.;2],height:100.,lead:0.3};
        let mut accepted=ViewOrigin::default();let before=accepted.update(2,old,1.,None,true,55.,1.5,0.1).unwrap();
        let mut same=accepted;same.rebind_player_epoch(3,old.point,old.point).unwrap();let held=same.update(3,old,1.,None,true,55.,1.5,0.).unwrap();assert_eq!(before.point,held.point);assert_eq!(before.height,held.height);
        accepted.rebind_player_epoch(3,old.point,actor.point).unwrap();let reset=accepted.update(3,actor,1.,None,true,55.,1.5,0.).unwrap();assert_eq!(reset.point,actor.point);assert_eq!(reset.height,100.);
        let saved=accepted;assert!(accepted.rebind_player_epoch(4,[f64::NAN,0.],actor.point).is_err());assert_eq!(accepted.epoch(),saved.epoch());
    }

}

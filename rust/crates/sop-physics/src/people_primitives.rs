//! Canonical Source Figure atlas bounds, shared unchanged by Native and browser.
//! This observes authentic retained geometry and never advances animation.
use anyhow::{Context,Result,ensure};
use crate::actors::Primitive;
pub struct PeoplePrimitives {
    owner: sop_world::models::ModelIdentity,
    upright: Primitive,
    fallen: Primitive,
}
impl PeoplePrimitives {
    pub fn owns(&self,model:&sop_world::models::Model)->bool{model.owns(&self.owner)}
    pub fn prepare(model: &sop_world::models::Model) -> Result<Self> {
        let atlas = model
            .baked_actions()
            .context("R2 canonical Figure atlas unavailable")?;
        let count = model.vertices.len();
        ensure!(
            count > 0
                && count <= 16384
                && atlas.width > 0
                && atlas.rows > 0
                && (atlas.rows as usize)
                    .checked_mul(count)
                    .is_some_and(|n| n <= 1_000_000),
            "R2 canonical person work bound"
        );
        let sample = model.action_sample(sop_world::models::ActionSample {
            clip: "idle",
            time: 0.,
            from: None,
            from_time: 0.,
            weight: 0.,
        })?;
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for i in 0..count {
            let (p, _) = atlas.sample_vertex(sample, i)?;
            low = low.min(p[1] as f64);
            high = high.max(p[1] as f64);
        }
        ensure!(
            low.is_finite() && high.is_finite() && high > low,
            "R2 real upright bounds"
        );
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for row in atlas
            .positions
            .chunks_exact(atlas.width as usize)
            .take(atlas.rows as usize)
        {
            for p in row.iter().take(count) {
                for a in 0..3 {
                    let v = f64::from(p[a]);
                    ensure!(v.is_finite(), "R2 canonical vertex invalid");
                    min[a] = min[a].min(v);
                    max[a] = max[a].max(v);
                }
            }
        }
        let half = std::array::from_fn(|a| (max[a] - min[a]) / 2.);
        let offset = std::array::from_fn(|a| (max[a] + min[a]) / 2.);
        ensure!(
            half.into_iter().all(|v| v > 0. && v <= 3.),
            "R2 canonical envelope bound"
        );
        Ok(Self {
            owner: model.identity(),
            upright: Primitive::Capsule {
                radius: 0.3,
                half_segment: ((high - low) / 2. - 0.3).max(0.),
                offset: (high + low) / 2.,
            },
            fallen: Primitive::Box { half, offset },
        })
    }
    pub fn primitive(&self, down: bool, animation: sop_core::player::AnimationState) -> Primitive {
        if down
            || matches!(
                animation.name,
                sop_core::player::Clip::Fall | sop_core::player::Clip::Getup
            )
        {
            self.fallen
        } else {
            self.upright
        }
    }
}

//! Source main.ts getOff(true) -> fallOut. Read the actual cab speed and
//! middle-section angle before leaving. Apply only after landing is committed.
use anyhow::{Result,ensure};
use sop_app::recovery::{Context,Capabilities};

pub(super) struct Fall {
    velocity: [f64; 2],
    points: f64,
}

impl Fall {
    pub(super) fn prepare(driver_exit: bool, speed: f64, heading: f64) -> Result<Option<Self>> {
        if !driver_exit {
            return Ok(None);
        }
        ensure!(speed.is_finite() && speed >= 0. && heading.is_finite(), "invalid tram exit motion");
        let vx = heading.cos() * speed;
        let vy = heading.sin() * speed;
        let speed = sop_core::interaction::distance(vx, vy);
        let points = speed * 1.2;
        ensure!(points.is_finite(), "invalid tram exit damage");
        Ok((speed >= 4.).then_some(Self { velocity: [vx * 0.6, vy * 0.6], points }))
    }

    fn knock(&self, game: &mut sop_core::play::Game) {
        game.walker.knock(self.velocity[0], self.velocity[1]);
    }

    pub(super) fn apply(self, app: &mut crate::App, (context,caps): (Context,Capabilities)) -> Result<()> {
        ensure!(!app.tram_service.active(), "tram must release rider before fall");
        app.statistics.did(crate::native_statistics::Event::MovingExit);
        self.knock(&mut app.game);
        crate::native_foot_injury::apply(app,self.points,(context,caps))?;
        app.camera_shake = app.camera_shake.max(0.6);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn driver_only_uses_source_threshold_direction_and_knock() {
        for speed in [0.,0.2,3.9999999999999996] {
            assert!(Fall::prepare(true,speed,0.).unwrap().is_none());
        }
        assert!(Fall::prepare(false,19.,1.).unwrap().is_none());
        assert!(Fall::prepare(true,f64::INFINITY,0.).is_err());
        assert!(Fall::prepare(true,4.,f64::NAN).is_err());
        let mut game=sop_core::play::Game::default();
        for (speed,h,v) in [(4.,0.,[2.4,0.]),(10.,-std::f64::consts::FRAC_PI_2,[0.,-6.]),
            (19.,std::f64::consts::PI,[-11.4,0.])] {
            let fall=Fall::prepare(true,speed,h).unwrap().unwrap();
            assert!((fall.points-speed*1.2).abs()<1e-12);
            fall.knock(&mut game);
            assert_eq!(game.walker.down,2.2);
            assert!((game.walker.vx-v[0]).hypot(game.walker.vy-v[1])<1e-12);
        }
    }
}

//! Browser playback consumes shared Source recipes and actual presentation events.
use anyhow::{Result, ensure};
use sop_app::sound::{DoorSpatial, EarRight, Gate, Listener, door_recipe};
use sop_core::{Camera, play::Game, random::SessionRandom};

pub struct Audio {
    running: bool,
    on: bool,
    seconds: Option<f64>,
    random: SessionRandom,
    sequence: u64,
    played: u64,
    pending: Vec<serde_json::Value>,
}
impl Default for Audio {
    fn default() -> Self {
        Self {
            running: false,
            on: true,
            seconds: None,
            random: SessionRandom::default(),
            sequence: 0,
            played: 0,
            pending: Vec::with_capacity(8),
        }
    }
}
impl Audio {
    pub fn state(&mut self, running: bool, on: bool, seconds: f64) -> Result<()> {
        ensure!(
            seconds.is_finite() && (0. ..=8.).contains(&seconds),
            "invalid door sample duration"
        );
        self.running = running;
        self.on = on;
        self.seconds = (seconds > 0.).then_some(seconds);
        if !running || !on {
            self.clear();
        }
        Ok(())
    }
    pub fn clear(&mut self) {
        self.pending.clear();
    }
    pub fn doors(&mut self, count: u8, game: &Game, camera: Camera) -> Result<()> {
        self.doors_at(&[([game.car.x,game.car.y],count)],game,camera)
    }
    pub fn doors_at(&mut self,events:&[([f64;2],u8)],game:&Game,camera:Camera)->Result<()> {
        ensure!(events.len()<=3&&events.iter().all(|(p,n)|*n<=8&&p.iter().all(|v|v.is_finite())),"actual bounded body door events");
        let count:usize=events.iter().map(|(_,n)|usize::from(*n)).sum();
        // Actual Car.swing returns a count, never a mask or inferred animation edge.
        ensure!(
            count <= 16,
            "door event count exceeds bounded browser voices"
        );
        self.clear();
        if count == 0 {
            return Ok(());
        }
        let listener = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let f: [f64; 3] = std::array::from_fn(|i| camera.target[i] - camera.eye[i]);
        let r = [
            f[1] * camera.up[2] - f[2] * camera.up[1],
            f[2] * camera.up[0] - f[0] * camera.up[2],
            f[0] * camera.up[1] - f[1] * camera.up[0],
        ];
        let len = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let right = (len.is_finite() && len > 0.).then(|| EarRight {
            x: r[0] / len,
            z: r[2] / len,
        });
        for (position,count) in events {
        let spatial = DoorSpatial::from_positions(
            Listener {
                east: listener[0],
                north: listener[1],
                right,
            },
            *position,
        );
        for _ in 0..*count {
            self.sequence = self
                .sequence
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("audio sequence exhausted"))?;
            if let Ok(recipe) = door_recipe(
                Gate {
                    running: self.running,
                    on: self.on,
                    playing: !game.paused,
                },
                self.seconds,
                spatial,
                || self.random.draw(),
            ) {
                self.played += 1;
                self.pending.push(serde_json::json!({"sample":"door","sequence":self.sequence,"offset":recipe.offset,"duration":recipe.duration,"rate":recipe.rate,"gain":recipe.gain,"pan":recipe.pan,"lowpass":recipe.lowpass,"q_db":recipe.q_db}));
            }
        }
        }
        Ok(())
    }
    pub fn take(&mut self) -> Result<String> {
        let json = serde_json::to_string(&self.pending)?;
        self.clear();
        Ok(json)
    }
    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"door_events":self.sequence,"recipes":self.played,"pending":self.pending.len(),"running":self.running,"on":self.on,"sample_ready":self.seconds.is_some(),"scope":"actual_shared_car_swing_door_recipe"})
    }
}

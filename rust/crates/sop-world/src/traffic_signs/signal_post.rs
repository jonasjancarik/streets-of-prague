//! Source signals.ts. The graph owns the shared pole identity. Its
//! authoritative body belongs to the existing sign-post transaction.
use super::*;

/// Source main.ts only allows bridge heads to select an elevated surface.
/// Use the same rule for the standing collider and every visual refresh.
pub fn signal_height(ground: &impl sop_core::play::Ground, [x, y]: [f64; 2], bridge: bool) -> f64 {
    if bridge {
        sop_core::support::guess(ground, x, y).1
    } else {
        ground.terrain_height(x, y)
    }
}

impl Post {
    pub fn signal_id(&self) -> Option<u32> {
        match self.key.part {
            Part::Signal(id) => Some(id),
            _ => None,
        }
    }

    pub fn signal_reservation_bytes() -> usize {
        Self::stop_reservation_bytes()
    }

    pub fn prepare_signal(
        ticket: Ticket,
        world: &Arc<World>,
        world_digest: [u8; 32],
        signals: &crate::signals::Source,
        pole: SignalPole,
        available: usize,
    ) -> Result<Arc<Self>> {
        ensure!(
            ticket.generation > 0
                && world_digest != [0; 32]
                && signals.owns(&world.index)
                && available >= Self::signal_reservation_bytes(),
            "signal pole Source owners"
        );
        let SignalPole {
            id,
            point: [x, y],
            bridge,
        } = pole;
        let b = world.bounds;
        ensure!(
            x >= b[0] && y >= b[1] && x < b[2] && y < b[3],
            "signal pole world bounds"
        );
        let z = signal_height(world.as_ref(), [x, y], bridge);
        ensure!(z.is_finite(), "signal pole ground");
        let root = [x, z, -y];
        let result = Arc::new(Self {
            key: Key {
                ticket,
                part: Part::Signal(id),
                source: signals.source_hash(),
                metadata: sha256(&[u8::from(bridge)]),
                geometry: sha256(b"signals.ts POLE 0.1 3.1 0.25 80"),
            },
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
            receipt: Weak::new(),
            source: Weak::new(),
            world_digest,
            mesh: 3,
            part: id,
            range: 0..0,
            vertices: Vec::new(),
            legs: vec![root],
            direction_ids: Vec::new(),
            bounds: [[x - 0.25, z, -y - 0.25], [x + 0.25, z + 3.1, -y + 0.25]],
        });
        ensure!(
            result.retained_bytes() <= available,
            "signal pole descriptor charge"
        );
        Ok(result)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignalPole {
    pub id: u32,
    pub point: [f64; 2],
    pub bridge: bool,
}

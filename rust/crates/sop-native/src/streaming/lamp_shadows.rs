//! Read-only current standing-pole source visitor; no demand or physics jobs.
use super::*;
impl Streaming {
    pub(crate) fn visit_lamp_shadow_posts(
        &self,
        epoch: u32,
        physics: &crate::native_physics_main::State,
        mut visit: impl FnMut(crate::native_lamp_shadows::Key, [f64; 2], f64) -> Result<()>,
    ) -> Result<()> {
        #[cfg(not(feature = "rapier-physics"))]
        let _ = (epoch, physics);
        for resident in self.cache.residents() {
            let Some(tile) = resident.payload.as_ref() else {
                continue;
            };
            let Some(receipt) = self.wires.receipt(&self.cache, resident.ticket) else {
                continue;
            };
            anyhow::ensure!(
                receipt.owns_world(&tile.world),
                "Source lamplight current wire World"
            );
            for (i, p) in receipt.geometry.standing.iter().enumerate() {
                #[cfg(feature = "rapier-physics")]
                if self.wire_poles.lamp_shadow_down(
                    u64::from(epoch),
                    physics,
                    sop_world::native_wire_poles::LiveSource {
                        ticket: resident.ticket,
                        world: &tile.world,
                        receipt,
                    },
                    i as u32,
                )? {
                    continue;
                }
                visit(
                    crate::native_lamp_shadows::Key::Wire {
                        tile: resident.ticket.tile,
                        ordinal: i as u32,
                        source: receipt.source_digest,
                        json: receipt.json_sha256,
                    },
                    [p.x, p.y],
                    p.z,
                )?;
            }
        }
        Ok(())
    }
}

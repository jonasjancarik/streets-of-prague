//! Narrow immutable optional source-bank mutation; world/ticket remain untouched.
use super::*;
impl Cache<crate::tile_job::PreparedTile> {
    pub fn replace_close_bank(
        &mut self,
        ticket: Ticket,
        source: &Arc<crate::building_close::Source>,
        next: Arc<Vec<Arc<crate::building_close::Complete>>>,
    ) -> Result<Arc<Vec<Arc<crate::building_close::Complete>>>> {
        ensure!(next.len() <= crate::building_close::MAX_SOURCE_WALLS, "Source close wall cap");
        let row = self
            .entries
            .get_mut(&ticket.tile)
            .filter(|r| r.ticket == ticket)
            .ok_or_else(|| anyhow::anyhow!("close current tile ticket retired"))?;
        let p = row
            .payload
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("close current tile payload absent"))?;
        let actual = p
            .shell
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("close shell context absent"))?
            .close
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        ensure!(
            Arc::ptr_eq(actual, source) && source.owns(&p.world.index),
            "close current Source allocation/map"
        );
        for (i, c) in next.iter().enumerate() {
            ensure!(
                c.primary.key.ticket == ticket
                    && Arc::ptr_eq(&c.primary.source, source)
                    && !next[..i]
                        .iter()
                        .any(|o| o.primary.key.wall == c.primary.key.wall)
                    && c.flights.iter().all(|f| f.owns_world(&p.world)),
                "close complete source/world/group identity"
            );
        }
        Ok(std::mem::replace(&mut p.close, next))
    }
}

//! R1-only render replacement AFTER genuine source capture scratch is gone.
use super::*;
#[cfg(test)]
mod tests;
impl TileBytes {
    pub(super) fn apply_captured_facades(
        &self,
        world: &mut World,
        span: crate::bounded::IprSpan,
        ipr: &[u8],
        ipr_capacity: usize,
        receipts: usize,
        cancelled: &impl Fn() -> bool,
    ) -> Result<(
        Arc<crate::facade_route::PreparedTile>,
        Vec<crate::facade_route::FacadeChunk>,
    )> {
        ensure!(!cancelled(), "R1 facade cancelled");
        let cache = self
            .facades
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .as_ref()
            .context("R1 facade input missing")?;
        let tile = &world.tiles[0].metadata;
        let plan = crate::facade_route::plan(cache, &world.index, tile, ipr)?;
        let encoded = checked_bytes([
            self.metadata.capacity(),
            self.heights.capacity(),
            self.ipr.as_ref().map_or(0, Vec::capacity),
            self.tin.as_ref().map_or(0, Vec::capacity),
            self.levels.as_ref().map_or(0, Vec::capacity),
            self.facade_staging_bytes,
        ])?;
        // All actual retained World buffers, conservative captured IR maximum,
        // metadata/receipts, raw decoded IPR and still-owned encoded Vecs.
        let persistent = checked_bytes([
            world.retained_bytes()?,
            32 * 1024 * 1024,
            receipts,
            ipr_capacity,
            encoded,
            64 * 1024,
        ])?;
        let _phases = physics_budget::facade_phases_with_budget(
            self.facade_staging_bytes,
            persistent,
            world.mesh.vertices.len(),
            &plan,self.worker_budget,
        )?;
        #[cfg(test)]
        eprintln!("R1 facade persistent={persistent} phases={_phases:?}");
        let mut prepared = crate::facade_route::prepare(cache, &world.index, tile, ipr)?;
        prepared.exclude_passage_parents(world.passages.prepared.as_deref());
        prepared.exclude_landmark_parents(&world.landmarks);
        ensure!(
            prepared.retained_bytes() <= plan.retained_bound,
            "R1 facade retained plan mismatch"
        );
        prepared.check_input(
            "index.json",
            self.facade_index
                .as_ref()
                .context("facade source index missing")?,
        )?;
        let key = format!("tiles/{}_{}", self.id.0, self.id.1);
        let suffix = if world.index.gzip { ".gz" } else { "" };
        prepared.check_input(&format!("{key}.json"), &self.metadata)?;
        prepared.check_input(&format!("{key}.height.bin{suffix}"), &self.heights)?;
        prepared.check_input(
            &format!("{key}.ipr.bin{suffix}"),
            self.ipr.as_ref().context("facade IPR input missing")?,
        )?;
        if world.index.tin.as_ref().is_some_and(|t|t.tiles.contains(&format!("{}_{}",tile.i,tile.j))) {
            prepared.check_input(&format!("{key}.tin.bin.gz"),self.tin.as_deref().context("R1 facade actual TIN input missing")?)?;
        }
        let mut replacement = span.copy(&world.mesh)?;
        let chunks = prepared.apply_families(&mut replacement)?;
        ensure!(
            replacement.vertices.len() <= plan.normal_vertices,
            "R1 facade normal plan mismatch"
        );
        let actual_typed = chunks
            .iter()
            .map(|c| c.retained_bytes() + std::mem::size_of_val(c))
            .sum::<usize>();
        ensure!(
            actual_typed <= plan.typed_bytes_bound,
            "R1 facade typed plan mismatch"
        );
        ensure!(!cancelled(), "R1 facade cancelled");
        span.replace(&mut world.mesh, replacement)?;
        Ok((Arc::new(prepared), chunks))
    }
}

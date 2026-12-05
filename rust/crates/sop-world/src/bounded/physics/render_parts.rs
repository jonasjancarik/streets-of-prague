//! Captured-only normal render staging. Completed ground components are indexed
//! with the existing full-attribute Chunk partition before later raw components.
//! This output MUST accompany the scratch World until the final ChunkArc commit.
use super::*;
/// Snapshot of the real cold Source caller, after clipping/kerb scratch drops.
/// Metadata/container estimates stay conservative; shared model data is billed once.
#[derive(Clone,Copy,Debug)]
pub(crate) struct StageScope {
 pub external:usize,pub world:usize,pub model_alias:usize,pub raw_ipr:usize,
 pub buildings:usize,pub stairs:usize,pub other_meshes:usize,pub capture:usize,pub bores:usize,pub limit:usize,
}
impl StageScope{fn child(self)->Result<usize>{Ok(self.limit.checked_sub(self.held()?).context("Source stage remaining worker loan")?.min(192*1024*1024))}pub(crate) fn held(self)->Result<usize>{ensure!(self.limit<=crate::tile_job::physics_budget::WORKER_BYTES,"Source stage actual worker loan");crate::streaming::checked_bytes([self.external.checked_sub(self.model_alias).context("Source stage model alias invoice")?,self.world,self.raw_ipr,self.buildings,self.stairs,self.other_meshes,self.capture,self.bores])}}
#[derive(Default)]
pub(crate) struct RenderParts {
    chunks: Vec<crate::chunks::Chunk>,
    processed_corners: usize,
    #[cfg(test)]
    reference: Mesh,
}
impl RenderParts {
    pub(crate) fn stage_visible(
        &mut self,
        mesh: Mesh,
        bores: Option<&crate::tunnel_earth::Index>,
        scope:StageScope,
    ) -> Result<()> {
        let mesh = if let Some(index) = bores {
            let available = scope.child()?.min(128*1024*1024)
                .checked_sub(self.retained_bytes())
                .context("R1 staged tunnel phase budget")?;
            crate::tunnel_earth::split_captured(mesh, index, available)?
        } else {
            mesh
        };
        self.stage(mesh,scope)
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        self.chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>()
            + self
                .chunks
                .iter()
                .map(crate::chunks::Chunk::retained_bytes)
                .sum::<usize>()
    }
    pub(crate) fn stage(&mut self, mesh: Mesh, scope:StageScope) -> Result<()> {
        ensure!(
            mesh.vertices.len() <= 262_144,
            "R1 component raw corner limit"
        );
        self.processed_corners = self
            .processed_corners
            .checked_add(mesh.vertices.len())
            .context("R1 render corner overflow")?;
        ensure!(
            self.processed_corners <= 3 * 262_144,
            "R1 processed render triangle limit"
        );
        self.partition(mesh, scope.child()?,Some(scope))
    }
    fn partition(&mut self, mesh: Mesh, budget: usize,scope:Option<StageScope>) -> Result<()> {
        #[cfg(test)]
        self.reference.append(Mesh {
            vertices: mesh.vertices.clone(),
            double_sided: mesh.double_sided.clone(),
            visibility: mesh
                .visibility
                .iter()
                .map(|r| crate::VisibilityRange {
                    vertices: r.vertices.clone(),
                    policy: r.policy,
                })
                .collect(),
            materials: mesh
                .materials
                .iter()
                .map(|r| crate::MaterialRange {
                    vertices: r.vertices.clone(),
                    family: r.family,
                })
                .collect(),
            render_roles: mesh
                .render_roles
                .iter()
                .map(|r| crate::render_roles::Range {
                    vertices: r.vertices.clone(),
                    role: r.role,
                })
                .collect(),
        });
        // After f64/clip scratch is gone, reuse its two32MiB categories beside
        // the existing64MiB publication category, inside the SAME336MiB recipe.
        // Conservative full-corner/group/index/lookup overlap preflight.
        let next = self
            .retained_bytes()
            .checked_add(self.chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>())
            .context("R1 staged record growth overflow")?
            .checked_add(crate::pavement_laying::mesh_bytes(&mesh))
            .context("R1 component actual input owner overflow")?
            .checked_add(mesh.vertices.len() * 640)
            .context("R1 component partition overflow")?;
        ensure!(next <= budget,"R1 staged partition budget: role={:?} corners={} vertex_capacity={} input={} retained_parts={} need={next} child_limit={budget} caller={scope:?} caller_held={:?}",mesh.render_roles.first().map(|r|r.role),mesh.vertices.len(),mesh.vertices.capacity(),crate::pavement_laying::mesh_bytes(&mesh),self.retained_bytes(),scope.map(StageScope::held).transpose()?);
        if let Some(scope)=scope{let whole=scope.held()?.checked_add(next).context("Source complete stage overlap overflow")?;ensure!(whole<=scope.limit,"Source complete stage exceeds actual worker: {whole}/{}",scope.limit);}
        let mut chunks = crate::chunks::partition_exact(&mesh, 64.)?;
        #[cfg(test)]
        prove_attributes(&mesh, &chunks);
        // Mesh and temporary grouping/lookup storage are actually gone before
        // the next source component is partitioned.
        drop(mesh);
        self.chunks.try_reserve_exact(chunks.len())?;
        self.chunks.append(&mut chunks);
        ensure!(
            self.retained_bytes() <= 64 * 1024 * 1024,
            "R1 retained partition budget"
        );
        Ok(())
    }
    pub(crate) fn finish(
        mut self,
        mesh: Mesh,
        budget: usize,
        fine: bool,
    ) -> Result<Vec<crate::chunks::Chunk>> {
        // Same512K allocation envelope checked by captured append. The actual
        // retained/input/grouping/reallocation invoice below must still fit
        // the caller's remaining Source worker bytes before partitioning.
        let bound = if fine { 3_000_000 } else { 524_288 };
        ensure!(mesh.vertices.len() <= bound, "R1 final raw corner bound");
        if !fine {
            ensure!(
                self.processed_corners + mesh.vertices.len() <= 3 * 262_144,
                "R1 processed render triangle limit"
            );
        }
        self.partition(mesh, budget,None)?;
        #[cfg(test)]
        {
            let reference = crate::chunks::partition_exact(&self.reference, 64.)?;
            eprintln!(
                "R1 complete render: one-partition-reference={} component-chunks={} triangles={}",
                reference.len(),
                self.chunks.len(),
                self.reference.vertices.len() / 3
            );
        }
        Ok(self.chunks)
    }
}

#[cfg(test)]
fn prove_attributes(mesh: &Mesh, chunks: &[crate::chunks::Chunk]) {
    type Record = (
        crate::Visibility,
        bool,
        crate::MaterialFamily,
        crate::render_roles::Role,
        [[u32; 11]; 3],
    );
    fn bits(v: &crate::Vertex) -> [u32; 11] {
        bytemuck::cast::<crate::Vertex, [f32; 11]>(*v).map(f32::to_bits)
    }
    let mut before: Vec<Record> = mesh
        .vertices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .map(|(i, tri)| {
            let at = i * 3;
            let visibility = mesh
                .visibility
                .iter()
                .find(|r| r.vertices.contains(&at))
                .map_or(crate::Visibility::default(), |r| r.policy);
            let material = mesh
                .materials
                .iter()
                .find(|r| r.vertices.contains(&at))
                .map_or(crate::MaterialFamily::default(), |r| r.family);
            let sided = mesh.double_sided.iter().any(|r| r.contains(&at));
            (
                visibility,
                sided,
                material,
                crate::render_roles::at(&mesh.render_roles, at),
                tri.map(|v| bits(&v)),
            )
        })
        .collect();
    let mut after: Vec<Record> = chunks
        .iter()
        .flat_map(|c| {
            c.indices.as_chunks::<3>().0.iter().map(|t| {
                (
                    c.visibility,
                    c.double_sided,
                    c.material,
                    c.role,
                    t.map(|i| bits(&c.vertices[i as usize])),
                )
            })
        })
        .collect();
    before.sort_unstable();
    after.sort_unstable();
    assert_eq!(
        before, after,
        "normal chunks lost/duplicated a face, attribute, winding or render policy"
    );
}

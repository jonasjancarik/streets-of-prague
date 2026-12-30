//! Captured-only normal render staging. Completed ground components are indexed
//! with the existing full-attribute Chunk partition before later raw components.
//! This output MUST accompany the scratch World until the final ChunkArc commit.
use super::*;
mod border;
#[cfg(not(target_arch="wasm32"))]
mod paint_laying;
#[cfg(not(target_arch="wasm32"))]
pub(crate) use paint_laying::deck_paint;
mod junction;
/// Snapshot of the real cold Source caller, after clipping/kerb scratch drops.
/// Metadata/container estimates stay conservative; shared model data is billed once.
#[derive(Clone,Copy,Debug)]
pub(crate) struct StageScope {
 pub external:usize,pub world:usize,pub model_alias:usize,pub raw_ipr:usize,
 pub buildings:usize,pub stairs:usize,pub other_meshes:usize,pub capture:usize,pub bores:usize,pub limit:usize,
}
impl StageScope {
    /// The caller moves the landmark outcome into World, but retains
    /// a distinct decompressed IPR input until shell preparation.
    pub(crate) fn external_inputs(external: usize, model_alias: usize, raw_ipr: usize) -> Result<usize> {
        crate::streaming::checked_bytes([
            external.checked_sub(model_alias).context("Source stage model alias invoice")?,
            raw_ipr,
        ])
    }
}
impl StageScope{fn child(self)->Result<usize>{Ok(self.limit.checked_sub(self.held()?).context("Source stage remaining worker loan")?.min(192*1024*1024))}pub(crate) fn held(self)->Result<usize>{ensure!(self.limit<=crate::tile_job::physics_budget::WORKER_BYTES,"Source stage actual worker loan");crate::streaming::checked_bytes([Self::external_inputs(self.external,self.model_alias,self.raw_ipr)?,self.world,self.buildings,self.stairs,self.other_meshes,self.capture,self.bores])}}
#[derive(Default)]
pub(crate) struct RenderParts {
    support_only: bool,
    bore_witness_enabled:bool,
    bore_witness:crate::tunnel_earth::Witness,
    chunks: Vec<crate::chunks::Chunk>,
    processed_corners: usize,
    #[cfg(test)]
    reference: Mesh,
}
impl RenderParts {
    pub(crate) fn enable_bore_witness(&mut self,enabled:bool){self.bore_witness_enabled=enabled;}
    pub(crate) fn take_bore_witness(&mut self)->crate::tunnel_earth::Witness{std::mem::take(&mut self.bore_witness)}
    pub(crate) fn bore_witness_enabled(&self)->bool{self.bore_witness_enabled&&!self.support_only}
    pub(crate) fn split_structural_bore(&mut self,mesh:Mesh,index:&crate::tunnel_earth::Index,scope:StageScope)->Result<Mesh>{
        let available=scope.child()?.min(128*1024*1024).checked_sub(self.retained_bytes()).context("Source final bore actual phase")?;
        crate::tunnel_earth::split_captured_witness(mesh,index,available,&mut self.bore_witness)
    }
    pub(crate) fn is_support_only(&self)->bool{self.support_only}
    pub(crate) fn support_only()->Self{Self{support_only:true,..Self::default()}}
    pub(crate) fn stage_visible(
        &mut self,
        mesh: Mesh,
        bores: Option<&crate::tunnel_earth::Index>,
        scope:StageScope,
        profile:crate::ground_work::Profile,
        cancel:Option<&dyn Fn()->bool>,
    ) -> Result<()> {
        self.stage_clipped(mesh, bores, scope, profile, cancel, None)
    }
    pub(crate) fn stage_ground(
        &mut self,
        mesh: Mesh,
        bores: Option<&crate::tunnel_earth::Index>,
        scope: StageScope,
        profile: crate::ground_work::Profile,
        cancel: Option<&dyn Fn() -> bool>,
        bounds: [f64; 4],
    ) -> Result<()> {
        self.stage_clipped(mesh, bores, scope, profile, cancel, Some(bounds))
    }
    fn stage_clipped(
        &mut self,
        mesh: Mesh,
        bores: Option<&crate::tunnel_earth::Index>,
        scope: StageScope,
        profile: crate::ground_work::Profile,
        cancel: Option<&dyn Fn() -> bool>,
        ground: Option<[f64; 4]>,
    ) -> Result<()> {
        ensure!(!cancel.is_some_and(|f|f()),"R1 component staging cancelled");
        let mesh = if let Some(index) = bores {
            let available = scope.child()?.min(128*1024*1024)
                .checked_sub(self.retained_bytes())
                .context("R1 staged tunnel phase budget")?;
            if self.bore_witness_enabled&&!self.support_only {
                crate::tunnel_earth::split_captured_witness(mesh,index,available,&mut self.bore_witness)?
            }else{crate::tunnel_earth::split_captured(mesh,index,available)?}
        } else {
            mesh
        };
        // No new support, collision, bore or witness faces. The derived strips
        // enter the same raw corner, partition and retained limits as their tops.
        let mut mesh = mesh;
        if let Some(bounds) = ground.filter(|_| !self.support_only) {
            let available = scope.child()?.checked_sub(self.retained_bytes())
                .and_then(|n| n.checked_sub(crate::pavement_laying::mesh_bytes(&mesh)))
                .context("ground border worker overlap")?;
            junction::conform(&mut mesh, available, cancel)?;
            let available = scope.child()?.checked_sub(self.retained_bytes())
                .and_then(|n| n.checked_sub(crate::pavement_laying::mesh_bytes(&mesh)))
                .context("ground border after road junctions")?;
            border::append(&mut mesh, bounds, available, cancel)?;
        }
        self.stage_component(mesh,scope,profile,cancel,true)
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        self.bore_witness.retained_bytes()+self.chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>()
            + self
                .chunks
                .iter()
                .map(crate::chunks::Chunk::retained_bytes)
                .sum::<usize>()
    }
    pub(crate) fn stage(&mut self, mesh: Mesh, scope:StageScope,profile:crate::ground_work::Profile,cancel:Option<&dyn Fn()->bool>) -> Result<()> {
        self.stage_component(mesh,scope,profile,cancel,false)
    }
    fn stage_component(&mut self, mesh: Mesh, scope: StageScope, profile: crate::ground_work::Profile,
        cancel: Option<&dyn Fn()->bool>, allow_split: bool) -> Result<()> {
        ensure!(!cancel.is_some_and(|f|f()),"R1 component staging cancelled");
        // A staged component is moved into partitioning. There is no second
        // raw append buffer. Pay its actual capacity and all live siblings,
        // then require the structural partition quote before any allocation.
        // Keep the browser's 16 MiB display allocation limit. Larger than
        // legacy components also pay the actual backing stores and all
        // retained chunks inside the remaining worker loan.
        if profile == crate::ground_work::Profile::Shared && mesh.vertices.len() > 262_144 {
            ensure!(mesh.vertices.capacity() <= (16 * 1024 * 1024) / std::mem::size_of::<crate::Vertex>(),
                "R1 shared component exceeds display allocation");
        }
        if profile != crate::ground_work::Profile::Shared || mesh.vertices.len() > 262_144 {
            self.check_raw_owner(&mesh, scope.child()?)?;
        }
        let processed_corners = self
            .processed_corners
            .checked_add(mesh.vertices.len())
            .context("R1 render corner overflow")?;
        ensure!(
            processed_corners <= 3 * crate::physics_source::Limits::tile_capture(profile).triangles,
            "R1 processed render triangle limit"
        );
        if self.support_only {
            ensure!(scope.held()?.checked_add(crate::pavement_laying::mesh_bytes(&mesh)).is_some_and(|n|n<=scope.limit),"support component actual worker overlap");
            drop(mesh); // No renderer consumer, Chunk allocation or publication.
        }else{self.partition(mesh, scope.child()?,Some(scope),profile,cancel,allow_split)?;}
        self.processed_corners=processed_corners;
        Ok(())
    }
    fn check_raw_owner(&self, mesh: &Mesh, budget: usize) -> Result<()> {
        let input = crate::pavement_laying::mesh_bytes(mesh);
        let retained = self.retained_bytes();
        let available = budget.checked_sub(retained).context("R1 retained parts exceed worker")?
            .min(RENDER_APPEND_BYTES);
        ensure!(input <= available,
            "R1 component storage: corners={} input={input} retained={retained} available={available}",
            mesh.vertices.len());
        Ok(())
    }
    fn partition(&mut self, mesh: Mesh, budget: usize,scope:Option<StageScope>,profile:crate::ground_work::Profile,cancel:Option<&dyn Fn()->bool>,allow_split:bool) -> Result<()> {
        // After f64/clip scratch is gone, reuse its two32MiB categories beside
        // the existing64MiB publication category, inside the SAME336MiB recipe.
        // Conservative full-corner/group/index/lookup overlap preflight.
        let _=(profile,cancel);
        let legacy=mesh.vertices.len().checked_mul(640).context("R1 component partition overflow")?;
        // Both invoices bound this SAME exact partition. The structural quote
        // uses target-sized headers and pays all simultaneous allocation growth;
        // Shared keeps the legacy bound whenever fragmented input makes it less.
        // Validation/cancellation/layout errors propagate, never become a quote.
        let quote=crate::chunks::preparation_bound(&mesh,64.,cancel)?;
        let partition_bytes=if mesh.vertices.len() > 262_144 { quote.bytes } else { legacy.min(quote.bytes) };
        #[cfg(not(target_arch="wasm32"))]
        let partition_bytes=if profile==crate::ground_work::Profile::NativeFullCityCache49{
            if std::env::var_os("SOP_SOURCE_GROUND_WORK").is_some(){eprintln!("Source partition native role={:?} corners={} vertex_capacity={} input={} retained_parts={} caller_held={:?} child_limit={budget} group_runs={} joint_runs={} chunks={} bound={}",mesh.render_roles.first().map(|r|r.role),mesh.vertices.len(),mesh.vertices.capacity(),crate::pavement_laying::mesh_bytes(&mesh),self.retained_bytes(),scope.map(StageScope::held).transpose()?,quote.group_runs,quote.joint_runs,quote.chunk_bound,quote.bytes);}
            quote.bytes
        }else{
            if std::env::var_os("SOP_SOURCE_GROUND_WORK").is_some(){eprintln!("Source partition shared role={:?} corners={} input={} retained_parts={} child_limit={budget} legacy={legacy} structural={} chosen={partition_bytes} group_runs={} joint_runs={} chunks={}",mesh.render_roles.first().map(|r|r.role),mesh.vertices.len(),crate::pavement_laying::mesh_bytes(&mesh),self.retained_bytes(),quote.bytes,quote.group_runs,quote.joint_runs,quote.chunk_bound);}
            partition_bytes
        };
        let owners = self
            .retained_bytes()
            .checked_add(self.chunks.capacity() * std::mem::size_of::<crate::chunks::Chunk>())
            .context("R1 staged record growth overflow")?
            .checked_add(crate::pavement_laying::mesh_bytes(&mesh))
            .context("R1 component actual input owner overflow")?;
        // Clipped display components can trade extra draw chunks for lower
        // scratch. Collision, direct tunnel and final publication stay exact.
        let mut batch = crate::chunks::MAX_CHUNK_TRIANGLES;
        let mut selected = partition_bytes;
        if allow_split && selected > budget.saturating_sub(owners) {
            for smaller in [4096, 2048, 1024] {
                let cost = crate::chunks::reduced_bound(&mesh, &quote, smaller)?;
                if cost < selected {
                    batch = smaller;
                    selected = cost;
                }
                if selected <= budget.saturating_sub(owners) { break; }
            }
        }
        let next = owners.checked_add(selected)
            .context("R1 component partition overflow")?;
        ensure!(next <= budget,"R1 staged partition budget: role={:?} corners={} vertex_capacity={} input={} retained_parts={} need={next} child_limit={budget} caller={scope:?} caller_held={:?}",mesh.render_roles.first().map(|r|r.role),mesh.vertices.len(),mesh.vertices.capacity(),crate::pavement_laying::mesh_bytes(&mesh),self.retained_bytes(),scope.map(StageScope::held).transpose()?);
        if let Some(scope)=scope{let whole=scope.held()?.checked_add(next).context("Source complete stage overlap overflow")?;ensure!(whole<=scope.limit,"Source complete stage exceeds actual worker: {whole}/{}",scope.limit);}
        let mut chunks = crate::chunks::partition_limited(&mesh, 64., batch, cancel)?;
        ensure!(!cancel.is_some_and(|f| f()), "partition publication cancelled");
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
        #[cfg(test)]
        prove_attributes(&mesh, &chunks);
        // Mesh and temporary grouping/lookup storage are actually gone before
        // the next source component is partitioned.
        drop(mesh);
        self.chunks.try_reserve_exact(chunks.len())?;
        let incoming = crate::streaming::checked_bytes(chunks.iter().map(crate::chunks::Chunk::retained_bytes))?;
        ensure!(self.retained_bytes().checked_add(incoming).is_some_and(|n| n <= 64 * 1024 * 1024),
            "R1 retained partition budget");
        self.chunks.append(&mut chunks);
        Ok(())
    }
    pub(crate) fn finish(
        mut self,
        mesh: Mesh,
        budget: usize,
        fine: bool,
        profile:crate::ground_work::Profile,
        _joints: &[[f64; 4]],
        cancel:Option<&dyn Fn()->bool>,
    ) -> Result<Vec<crate::chunks::Chunk>> {
        // SupportWorld has no render consumer. Its already constructed raw
        // owner stays inside the actual remaining worker bytes until dropped;
        // render publication counts below do not describe an escaping owner.
        if self.support_only {
            ensure!(self.chunks.is_empty(),"support World retained render output");
            ensure!(crate::pavement_laying::mesh_bytes(&mesh)<=budget,"support final raw owner overlap: raw={} remaining={budget}",crate::pavement_laying::mesh_bytes(&mesh));
            ensure!(!cancel.is_some_and(|f|f()),"support World cancelled");
            drop(mesh);return Ok(Vec::new());
        }
        if fine || profile == crate::ground_work::Profile::Shared {
            let bound = if fine { 3_000_000 } else { raw_vertex_limit(profile) };
            ensure!(mesh.vertices.len() <= bound, "R1 final raw corner bound");
        } else {
            self.check_raw_owner(&mesh, budget)?;
        }
        if !fine {
            ensure!(
                self.processed_corners.checked_add(mesh.vertices.len()).is_some_and(|n|n<=3*crate::physics_source::Limits::tile_capture(profile).triangles),
                "R1 processed render triangle limit"
            );
        }
        self.partition(mesh, budget,None,profile,cancel,false)?;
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
        #[cfg(not(target_arch="wasm32"))]
        if profile == crate::ground_work::Profile::NativeFullCityCache49 {
            let scratch = budget.checked_sub(self.retained_bytes()).context("paint laying worker credit")?;
            paint_laying::apply(&mut self.chunks, scratch, _joints, cancel)?;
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

#[cfg(all(test,not(target_arch="wasm32")))]
mod admission_tests{
    use super::*;
    fn scope(limit:usize)->StageScope{StageScope{external:0,world:0,model_alias:0,raw_ipr:0,buildings:0,stairs:0,other_meshes:0,capture:0,bores:0,limit}}
    #[test]
    fn support_input_charge_removes_only_the_moved_model() -> Result<()> {
        // 30 encoded + 80 landmark bytes, with a separate 12 byte raw input.
        assert_eq!(StageScope::external_inputs(110, 80, 12)?, 42);
        let mut phase = scope(142);
        phase.external = 110;
        phase.model_alias = 80;
        phase.raw_ipr = 12;
        phase.world = 100;
        assert_eq!(phase.held()?, 142);
        assert_eq!(phase.child()?, 0);
        phase.limit -= 1;
        assert!(phase.child().is_err());
        assert!(StageScope::external_inputs(79, 80, 12).is_err());
        assert!(StageScope::external_inputs(usize::MAX, 0, 1).is_err());
        Ok(())
    }

    fn same_chunks(before:&[crate::chunks::Chunk],after:&[crate::chunks::Chunk]){
        assert_eq!(before.len(),after.len());
        for(a,b)in before.iter().zip(after){assert_eq!(a.indices,b.indices);assert_eq!(bytemuck::cast_slice::<_,u8>(&a.vertices),bytemuck::cast_slice::<_,u8>(&b.vertices));assert_eq!((a.visibility,a.double_sided,a.material,a.role),(b.visibility,b.double_sided,b.material,b.role));assert!(a.bounds.iter().flatten().zip(b.bounds.iter().flatten()).all(|(a,b)|a.to_bits()==b.to_bits()));}
    }
    fn mesh(n:usize)->Mesh{
        let mut m=Mesh::default();m.vertices.reserve_exact(n);
        for i in 0..n{let zero=if i%2==0{-0.0}else{0.0};m.vertices.push(crate::Vertex{position:[(i%17)as f32*0.25,(i%3)as f32*0.125,(i/3%5)as f32*0.5],normal:[zero,1.,0.],color:[0.3,(i%11)as f32/10.,0.6],uv:[(i%7)as f32*0.125,zero]});}
        let half=n/6*3;
        m.double_sided.push(0..half);
        m.visibility.push(crate::VisibilityRange{vertices:half..n,policy:crate::Visibility{above_only:true,..Default::default()}});
        m.materials.push(crate::MaterialRange{vertices:0..half,family:crate::MaterialFamily::TunnelWall});
        m.materials.push(crate::MaterialRange{vertices:half..n,family:crate::MaterialFamily::TunnelSoffit});
        m.render_roles.push(crate::render_roles::Range{vertices:0..half,role:crate::render_roles::Role::BridgeSlab});
        m
    }
    #[test]
    fn native_raw_room_keeps_shared_refusal_and_exact_chunk_words()->Result<()>{
        use crate::ground_work::Profile;
        let mut old=Mesh::default();assert!(append(&mut old,mesh(600_000),true,Profile::Shared).is_err());assert!(old.vertices.is_empty());
        let expected=mesh(600_000);let mut actual=Mesh::default();append(&mut actual,mesh(600_000),true,Profile::NativeFullCityCache49)?;
        assert_eq!(bytemuck::cast_slice::<_,u8>(&actual.vertices),bytemuck::cast_slice::<_,u8>(&expected.vertices));
        let before=crate::chunks::partition_exact(&expected,64.)?;
        let after=RenderParts::default().finish(actual,crate::tile_job::physics_budget::WORKER_BYTES,false,Profile::NativeFullCityCache49,&[],None)?;
        same_chunks(&before,&after);
        let mut shared=RenderParts::default();
        assert!(shared.stage_visible(mesh(600_000),None,scope(crate::tile_job::physics_budget::WORKER_BYTES),Profile::Shared,None).is_err());
        assert_eq!(shared.processed_corners,0);assert!(shared.chunks.is_empty());
        let mut staged=RenderParts::default();
        staged.stage_visible(mesh(600_000),None,scope(crate::tile_job::physics_budget::WORKER_BYTES),Profile::NativeFullCityCache49,None)?;
        assert_eq!(staged.processed_corners,600_000);
        same_chunks(&before,&staged.chunks);
        Ok(())
    }
    #[test]
    fn dense_native_component_uses_worker_bytes() -> Result<()> {
        use crate::ground_work::Profile::{NativeFullCityCache49 as Native,Shared};
        let n=780_000;
        assert!(n>raw_vertex_limit(Native));
        let m=mesh(n);
        let required=crate::chunks::preparation_bound(&m,64.,None)?.bytes
            +crate::pavement_laying::mesh_bytes(&m);
        let mut stage=RenderParts::default();
        let mut caller=scope(required+1024);
        caller.capture=1025;
        assert!(stage.stage(m,caller,Native,None).is_err());
        assert_eq!(stage.processed_corners,0);
        assert!(stage.chunks.is_empty());
        caller.capture=1024;
        stage.stage(mesh(n),caller,Native,None)?;
        assert_eq!(stage.processed_corners,n);
        assert!(!stage.chunks.is_empty());
        // Retained output must reduce the next component's budget.
        assert!(stage.stage(mesh(n),caller,Native,None).is_err());
        assert_eq!(stage.processed_corners,n);
        assert!(RenderParts::default().stage(mesh(n),caller,Shared,None).is_err());
        Ok(())
    }
    #[test]
    fn clipped_batches_fit_both_profiles_or_fail_atomically() -> Result<()> {
        use crate::ground_work::Profile::{NativeFullCityCache49, Shared};
        let n = 262_851;
        let m = mesh(n);
        let full = crate::chunks::preparation_bound(&m,64.,None)?;
        let reduced = crate::chunks::reduced_bound(&m,&full,1024)?;
        assert!(reduced < full.bytes);
        let required = reduced + crate::pavement_laying::mesh_bytes(&m);
        for profile in [Shared, NativeFullCityCache49] {
            let mut parts = RenderParts::default();
            assert!(parts.stage_visible(mesh(n),None,scope(required-1),profile,None).is_err());
            assert!(parts.chunks.is_empty());
            assert_eq!(parts.processed_corners,0);
            let calls = std::cell::Cell::new(0);
            let cancel = || { calls.set(calls.get()+1); calls.get() > n/3 + 100 };
            assert!(parts.stage_visible(mesh(n),None,scope(required),profile,Some(&cancel)).is_err());
            assert!(parts.chunks.is_empty());
            assert_eq!(parts.processed_corners,0);
            assert!(parts.reference.vertices.is_empty());
            parts.stage_visible(mesh(n),None,scope(required),profile,None)?;
            assert_eq!(parts.processed_corners,n);
            assert!(parts.chunks.iter().all(|c| c.indices.len() <= 3072));
            assert_eq!(parts.chunks.iter().map(|c| c.indices.len()).sum::<usize>(),n);
        }
        Ok(())
    }
    #[test]
    fn dense_shared_component_pays_peak_before_publication() -> Result<()> {
        use crate::ground_work::Profile::Shared;
        let n = 262_851;
        let m = mesh(n);
        let required = crate::chunks::preparation_bound(&m,64.,None)?.bytes
            + crate::pavement_laying::mesh_bytes(&m);
        let mut stage = RenderParts::default();
        let mut caller = scope(required + 1024);
        caller.capture = 1025;
        assert!(stage.stage(m,caller,Shared,None).is_err());
        assert_eq!(stage.processed_corners,0);
        assert!(stage.chunks.is_empty());
        caller.capture = 1024;
        stage.stage(mesh(n),caller,Shared,None)?;
        assert_eq!(stage.processed_corners,n);
        assert!(!stage.chunks.is_empty());
        assert!(stage.stage(mesh(n),caller,Shared,None).is_err());
        Ok(())
    }
    #[test]
    fn native_partition_prep_refuses_before_mutation_on_credit_or_cancel()->Result<()>{
        let m=mesh(60_000);let before=bytemuck::cast_slice::<_,u8>(&m.vertices).to_vec();
        assert!(crate::chunks::preparation_bound(&m,64.,Some(&||true)).is_err());
        assert_eq!(before,bytemuck::cast_slice::<_,u8>(&m.vertices));
        let q=crate::chunks::preparation_bound(&m,64.,None)?;
        let required=q.bytes+crate::pavement_laying::mesh_bytes(&m);
        assert!(RenderParts::default().finish(m,required-1,false,crate::ground_work::Profile::NativeFullCityCache49,&[],None).is_err());
        let mut staged=RenderParts::default();
        assert!(staged.stage(mesh(60_000),scope(required-1),crate::ground_work::Profile::NativeFullCityCache49,None).is_err());
        assert_eq!(staged.processed_corners,0);assert!(staged.chunks.is_empty());assert!(staged.reference.vertices.is_empty());
        assert!(staged.stage(mesh(60_000),scope(crate::tile_job::physics_budget::WORKER_BYTES),crate::ground_work::Profile::NativeFullCityCache49,Some(&||true)).is_err());
        assert_eq!(staged.processed_corners,0);assert!(staged.chunks.is_empty());assert!(staged.reference.vertices.is_empty());
        Ok(())
    }
}

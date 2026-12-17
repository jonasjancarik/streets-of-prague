//! Cache-charged actor descriptors/current draws survive visual tile retirement.
use super::*;
use glam::{DMat4, DVec3};
use sop_world::{building_close::Board, facade_route::FacadeFamily};
pub(super) const CAPACITY: usize = sop_world::building_close::MAX_FRONTAGE_BOARDS;
pub(super) struct Kept {
    pub source: Arc<Board>,
    pub chunks: Vec<FacadeChunk>,
    pub charge: TemporaryCpu,
    pose: [[f64; 4]; 4],
}
pub(super) fn same(a: &Board, b: &Board) -> bool {
    a.key().ticket.tile == b.key().ticket.tile
        && a.key().wall == b.key().wall
        && a.ordinal() == b.ordinal()
        && a.key().digest == b.key().digest
}
impl Kept {
    pub fn prepare(cache: &Cache<PreparedTile>, source: Arc<Board>) -> Result<Option<Self>> {
        // Reserve before allocating. Each family has <=N corners, at most the
        // ordinary next-power-of-two Vec growth; fixed two-family outer storage.
        let bound = source.retained_bytes()
            // A Weak<World> retains its empty Arc allocation after the birth
            // page drops. Geometry buffers drop normally; charge this inline
            // allocation without pinning the tile or its payload.
            + std::mem::size_of::<World>() + 2*std::mem::size_of::<usize>()
            + 2 * source.draw().len().next_power_of_two() * 84
            + 4 * std::mem::size_of::<FacadeChunk>()
            + std::mem::size_of::<Self>();
        let Some(charge) = cache.reserve_temporary_cpu(bound) else {
            return Ok(None);
        };
        let chunks = source.draw_chunks();
        let actual = source.retained_bytes()
            + std::mem::size_of::<World>()
            + 2 * std::mem::size_of::<usize>()
            + chunks
                .iter()
                .map(FacadeChunk::retained_bytes)
                .sum::<usize>()
            + chunks.capacity() * std::mem::size_of::<FacadeChunk>()
            + std::mem::size_of::<Self>();
        ensure!(actual <= bound, "actual board retained draw envelope");
        Ok(Some(Self {
            source,
            chunks,
            charge,
            pose: DMat4::IDENTITY.to_cols_array_2d(),
        }))
    }
    pub fn distance(&self, eye: [f64; 3]) -> f64 {
        self.chunks
            .iter()
            .map(|c| {
                let b = c.geometry.bounds;
                // Independent street actors share the normal overhead view.
                // Camera height alone must not retire an adjacent real board.
                [0,2].into_iter()
                    .map(|i| {
                        (f64::from(b[0][i]) - eye[i])
                            .max(0.)
                            .max(eye[i] - f64::from(b[1][i]))
                    })
                    .map(|d| d * d)
                    .sum::<f64>()
                    .sqrt()
            })
            .fold(f64::INFINITY, f64::min)
    }
    pub fn update(&mut self, pose: [[f64; 4]; 4]) -> Result<bool> {
        if self.pose == pose {
            return Ok(false);
        }
        let m = DMat4::from_cols_array_2d(&pose);
        let axes = [
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ];
        ensure!(
            m.is_finite()
                && m.x_axis.w == 0.
                && m.y_axis.w == 0.
                && m.z_axis.w == 0.
                && m.w_axis.w == 1.
                && axes.iter().all(|v| (v.length_squared() - 1.).abs() < 1e-5)
                && axes[0].dot(axes[1]).abs() < 1e-5
                && axes[0].dot(axes[2]).abs() < 1e-5
                && axes[1].dot(axes[2]).abs() < 1e-5
                && (m.determinant() - 1.).abs() < 1e-5,
            "board actual unscaled rigid pose"
        );
        for c in &mut self.chunks {
            let kind = if c.family == FacadeFamily::Paint {
                11.
            } else {
                13.
            };
            let mut original = self
                .source
                .draw()
                .iter()
                .zip(self.source.attributes())
                .filter(|(_, a)| a.detail[2] == kind);
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for v in &mut c.geometry.vertices {
                let (from, _) = original
                    .next()
                    .context("board fixed Source vertex layout")?;
                let p = m.transform_point3(DVec3::from_array(from.position.map(f64::from)));
                let n = m.transform_vector3(DVec3::from_array(from.normal.map(f64::from)));
                ensure!(
                    p.is_finite() && n.is_finite(),
                    "board transformed Source position/normal"
                );
                v.position = p.to_array().map(|p| p as f32);
                v.normal = n.to_array().map(|p| p as f32);
                for k in 0..3 {
                    bounds[0][k] = bounds[0][k].min(v.position[k]);
                    bounds[1][k] = bounds[1][k].max(v.position[k]);
                }
            }
            ensure!(
                original.next().is_none(),
                "board complete Source vertex update"
            );
            c.geometry.bounds = bounds;
        }
        self.pose = pose;
        Ok(true)
    }
}
impl State {
    pub(super) fn update_boards(
        &mut self,
        epoch: u64,
        physics: &native_physics_main::State,
        renderer: &mut Renderer,
        cache: &Cache<PreparedTile>,
    ) -> Result<()> {
        if self.epoch != epoch {
            return Ok(());
        }
        for kept in &mut self.boards {
            let pose = physics
                .board_pose(epoch, &kept.source)?
                .context("live Scene board authority lost")?;
            if kept.update(pose)? {
                self.board_upload_bytes = self.board_upload_bytes.saturating_add(
                    renderer.update_frontage_board(&kept.source, &kept.chunks)? as u64,
                );
            }
        }
        // A recreated renderer prepares these existing material kits
        // asynchronously. Retain the current CPU pose and Scene authority
        // while their actual readiness is pending.
        if !self.boards.is_empty() && !renderer.close_materials_ready() {
            return Ok(());
        }
        let draws = self
            .boards
            .iter()
            .map(|b| sop_render::frontage_boards::Draw {
                source: &b.source,
                chunks: &b.chunks,
            })
            .collect::<Vec<_>>();
        // Recovery of an already admitted bank changes only GPU resources.
        use sop_render::frontage_boards::Admission;
        match renderer.prepare_frontage_boards(cache, &draws)? {
            Admission::Ready(Some(prepared)) => renderer.publish_frontage_boards(prepared),
            Admission::Ready(None) => {}
            Admission::Wait => self.backpressure = Some("shared board recovery budget"),
        }
        Ok(())
    }
}

//! Source posts.near and posts.touches consume the same standing owners,
//! with distinct near-query reach and physical post radii.
use super::{Page, Post, Sources};
type Region = [[f64; 2]; 2];
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy)]
pub(crate) enum Probe {
    #[cfg(feature = "rapier-physics")]
    Placement(Region),
    Departure {
        point: [f64; 2],
        radius: f64,
        lo: [f64; 2],
        hi: [f64; 2],
    },
}
impl Probe {
    pub(crate) fn departure(point: [f64; 2], radius: f64) -> Self {
        Self::Departure {
            point,
            radius,
            lo: point.map(|x| ((x - radius - 1.) / 8.).floor()),
            hi: point.map(|x| ((x + radius + 1.) / 8.).floor()),
        }
    }
    // Match posts.ts' 8 m cell enumeration even for unusually wide shrubs.
    fn contains_cell(self, p: [f64; 2]) -> bool {
        match self {
            #[cfg(feature = "rapier-physics")]
            Self::Placement(_) => true,
            Self::Departure { lo, hi, .. } => (0..2).all(|axis| {
                let cell = (p[axis] / 8.).floor();
                cell >= lo[axis] && cell <= hi[axis]
            }),
        }
    }
    fn accepts(self, post: Post, reach: f64) -> bool {
        match self {
            #[cfg(feature = "rapier-physics")]
            Self::Placement(_) => true,
            Self::Departure { point, radius, .. } => {
                self.contains_cell(post.point)
                    && (post.point[0] - point[0]).hypot(post.point[1] - point[1]) < radius + reach
            }
        }
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn boards(
        self,
        physics: &crate::native_physics_main::State,
        epoch: u32,
        mut add: impl FnMut(Post) -> Result<()>,
    ) -> Result<bool> {
        let Some(scene) = physics.police_scene() else {
            return Ok(false);
        };
        let boards = scene
            .standing_board_posts(u64::from(epoch))
            .map_err(|e| anyhow::anyhow!("frontage board owner: {e:?}"))?;
        for point in boards.into_iter().flatten() {
            let post = Post {
                point,
                radius: sop_world::building_close::Board::POST_RADIUS,
            };
            if self.accepts(post, post.radius) {
                add(post)?;
            }
        }
        Ok(true)
    }
}
impl Sources<'_> {
    /// Only for post-construction gameplay. Cold parking retains its own
    /// immutable recipe and constructor order.
    pub(crate) fn visit_live(
        &self,
        probe: Probe,
        mut add: impl FnMut(Post) -> Result<()>,
    ) -> Result<bool> {
        let page = self.page;
        let world = page.world();
        ensure!(
            page.candidate_epoch().is_none(),
            "live posts on pristine parking candidate"
        );
        let [x, y, u, v] = world.bounds;
        if self
            .signals
            .is_some_and(|s| !s.parking_ready_for([x - 10., y - 10., u + 10., v + 10.]))
        {
            return Ok(false);
        }
        if world.standing.is_none() {
            return Ok(false);
        };
        self.visit(|post| {
            if probe.accepts(post, post.radius) {
                add(post)?;
            }
            Ok(())
        })?;
        probe.worker_posts(page, add)
    }
}

impl Probe {
    fn region(self) -> Region {
        match self {
            #[cfg(feature = "rapier-physics")]
            Self::Placement(region) => region,
            Self::Departure { lo, hi, .. } => [lo.map(|x| x * 8.), hi.map(|x| (x + 1.) * 8.)],
        }
    }

    // Only the tile-local workers can put these posts across an ownership
    // seam. Global lamps, stop signs and signals are queried by position.
    pub(crate) fn overlaps_worker(self, world: &sop_world::bounded::World) -> bool {
        let region = self.region();
        world
            .standing
            .as_ref()
            .is_some_and(|t| t.post_bounds.overlaps(region))
            || world
                .traffic_signs
                .get()
                .is_some_and(|s| s.post_bounds.overlaps(region))
    }

    pub(crate) fn worker_posts(
        self,
        page: Page<'_>,
        mut add: impl FnMut(Post) -> Result<()>,
    ) -> Result<bool> {
        let world = page.world();
        let trees = world.standing.as_ref().context("missing live post trees")?;
        let region = self.region();
        // treeFalls.ts receives the worker's Float32Array, including reach.
        for (k, m) in trees.instances.matrices.iter().enumerate() {
            let point = [f64::from(m[12]), -f64::from(m[14])];
            if (0..2).all(|i| point[i] >= region[0][i] && point[i] <= region[1][i])
                && self.contains_cell(point)
                && !trees.down(k)
                && let Some(snap) = trees.breakable(k)
            {
                let post = Post {
                    point,
                    radius: 0.12,
                };
                if self.accepts(post, f64::from(snap.reach as f32)) {
                    add(post)?;
                }
            }
        }
        if let Some(signs) = world.traffic_signs.get() {
            ensure!(
                signs.owns_world(world) && signs.metadata_digest == page.receipt().json_sha256(),
                "standing street sign owner"
            );
            let revision = signs.occupancy.revision();
            let worker = signs.worker();
            for (g, group) in worker.groups.iter().enumerate() {
                if signs.occupancy.group_down(g) {
                    continue;
                }
                for &k in &group.posts {
                    let p = worker
                        .sign_post_list
                        .get(k as usize)
                        .context("street sign leg")?;
                    let post = Post {
                        point: [f64::from(p[0]), f64::from(p[1])],
                        radius: 0.06,
                    };
                    if (0..2)
                        .all(|i| post.point[i] >= region[0][i] && post.point[i] <= region[1][i])
                        && self.accepts(post, 0.5)
                    {
                        add(post)?;
                    }
                }
            }
            ensure!(
                revision == signs.occupancy.revision(),
                "live post sign revision"
            );
        } else if world.traffic_signs_requested {
            return Ok(false);
        }
        ensure!(page.current(), "live post tree revision");
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "rapier-physics")]
    #[tokio::test]
    async fn home_worker_queries_follow_published_legs_and_live_group_changes() -> Result<()> {
        use sop_world::{
            AssetSource, MapIndex, standing_trees,
            streaming::{Ticket, TileId},
            tile_job::TileBytes,
            tile_sources::TileSources,
        };
        use std::sync::Arc;
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
        let files = crate::assets::Assets::new(root.to_str().unwrap())?;
        let index = Arc::new(MapIndex::decode(&files.read("index.json").await?)?);
        let sources = Arc::new(TileSources::fetch(&files).await?);
        let id = TileId(2, 1);
        let mut bytes = TileBytes::fetch(&files, &index, id)
            .await?
            .with_source_ground()
            .with_standing_request(standing_trees::Request::Requested);
        bytes
            .fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false)
            .await?;
        let tile = bytes.build_r1(index.clone(), Some(sources), None, || false)?;
        let ticket = Ticket {
            tile: id,
            generation: 1,
        };
        let page = || Page::from_prepared(&index, ticket, &tile);
        let signs = tile.world.traffic_signs.get().unwrap();
        let leg = signs.worker().groups[0].posts[0] as usize;
        let xy = signs.worker().sign_post_list[leg];
        let point = [f64::from(xy[0]), f64::from(xy[1])];
        let count = |probe: Probe, point: [f64; 2], radius: f64| -> Result<usize> {
            assert!(probe.overlaps_worker(&tile.world));
            let mut n = 0;
            assert!(probe.worker_posts(page()?, |post| {
                n += usize::from(post.radius == radius && post.point == point);
                Ok(())
            })?);
            Ok(n)
        };
        for probe in [
            Probe::Placement([point, point]),
            Probe::departure(point, 1.1),
        ] {
            let initial = count(probe, point, 0.06)?;
            assert!(initial > 0);
            assert!(signs.occupancy.detach(0)?);
            assert!(count(probe, point, 0.06)? < initial);
            signs.occupancy.reset_scene();
            assert_eq!(count(probe, point, 0.06)?, initial);
        }
        let trees = tile.world.standing.as_ref().unwrap();
        let (i, m) = trees
            .instances
            .matrices
            .iter()
            .enumerate()
            .find(|(i, _)| trees.breakable(*i).is_some())
            .unwrap();
        let p = [f64::from(m[12]), -f64::from(m[14])];
        let probe = Probe::Placement([p, p]);
        let before = count(probe, p, 0.12)?;
        assert!(trees.snap(i, 0.));
        assert_eq!(count(probe, p, 0.12)? + 1, before);
        assert!(!Probe::Placement([[1e7; 2]; 2]).overlaps_worker(&tile.world));
        Ok(())
    }

    #[test]
    fn pavement_near_uses_reach_while_touches_keeps_body_radius() {
        let q = Probe::departure([0., 0.], 1.125);
        for (r, reach) in [
            (0.06, 0.5),
            (0.12, f64::from(0.87_f32)),
            (0.32, 0.32),
            (0.15, 0.15),
        ] {
            let limit = 1.125 + reach;
            let post = Post {
                point: [limit - 1e-8, 0.],
                radius: r,
            };
            assert!(q.accepts(post, reach));
            assert!(!q.accepts(
                Post {
                    point: [limit, 0.],
                    ..post
                },
                reach
            ));
            if r < reach {
                assert!(!q.accepts(post, r));
            }
            #[cfg(feature = "rapier-physics")]
            {
                use sop_world::parking_inputs::producer::touches;
                let car = sop_core::driving::Car::new(0., 0., 0.);
                let p = Post {
                    point: [car.dimensions().length / 2. + 0.15 + r + 0.001, 0.],
                    ..post
                };
                assert!(Probe::Placement([[-10.; 2], [10.; 2]]).accepts(p, reach));
                assert!(!touches(&car, p));
            }
        }
    }
    #[test]
    fn near_limits_wide_reach_to_source_cells_at_negative_boundaries() {
        let q = Probe::departure([-10.125, 0.], 1.125);
        assert!(q.contains_cell([-8., 0.]));
        assert!(!q.contains_cell([-16.00001, 0.]));
        let q = Probe::departure([-10.12501, 0.], 1.125);
        assert!(!q.accepts(
            Post {
                point: [-8., 0.],
                radius: 0.12
            },
            1.05
        ));
    }
}

//! Compact qualified lamp-post source; no display buffers, mover or clock.
//! Native producer code supplies its SAME ground/deck/facing/model decisions.
use anyhow::{Context as _, Result, ensure};
use crate::{
    MapIndex,
    asset_hash::sha256,
    bounded::World,
    models::street_lamps::Prepared,
    streaming::Ticket,
    street_lamps::{Row, Source, lit::Index},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const CAPACITY: usize = 32;
pub const MASS: f64 = 150.;
pub const TOUGH: f64 = 5.;
pub const GIVE: f64 = 0.2;
pub const RADIUS: f64 = 0.15;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Survey { row: u32 },
    Generated { point: [u64; 2], kind: u8 },
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Key {
    pub ticket: Ticket,
    pub origin: Origin,
    pub survey_hash: [u8; 32],
    pub lit_hash: Option<[u8; 32]>,
    pub recipe: [u8; 32],
}
pub struct Lamp {
    key: Key,
    map: Weak<MapIndex>,
    world: Weak<World>,
    models: Weak<Prepared>,
    world_digest: [u8; 32],
    point: [f64; 2],
    ground: f64,
    head: f64,
    model: u8,
    rest: [[f32; 4]; 4],
}
/// Actual publication owner of the terrain/deck recipe, distinct from a
/// generated row's reusable presentation slot and from future body support.
pub struct Owner<'a> {
    pub ticket: Ticket,
    pub world: &'a Arc<World>,
    pub digest: [u8; 32],
}
#[derive(Clone, Copy)]
pub struct Style {
    pub ground: f64,
    pub angle: f64,
    pub model: u8,
}
impl Lamp {
    pub fn eligible(kind: u8) -> bool {
        matches!(kind, 0 | 2 | 3)
    }
    pub fn head(kind: u8) -> Option<f64> {
        match kind {
            0 => Some(7.5),
            2 => Some(4.2),
            3 => Some(5.5),
            _ => None,
        }
    }
    pub fn survey(
        source: &Source,
        row: Row,
        owner: Owner<'_>,
        models: &Arc<Prepared>,
        style: Style,
    ) -> Result<Arc<Self>> {
        let actual = source
            .rows()
            .binary_search_by_key(&row.id, |r| r.id)
            .ok()
            .map(|i| source.rows()[i])
            .context("actual surveyed lamp row absent")?;
        ensure!(
            actual.kind == row.kind
                && actual.point.map(f64::to_bits) == row.point.map(f64::to_bits),
            "actual surveyed lamp immutable placement"
        );
        Self::prepare(
            source,
            None,
            row,
            Origin::Survey { row: row.id },
            owner,
            models,
            style,
        )
    }
    /// The existing generated producer authenticates its current live owner
    /// membership BEFORE this consumes the immutable coordinate/kind recipe.
    /// Slot IDs are deliberately absent from Origin and identity comparisons.
    pub fn generated(
        source: &Source,
        lit: &Index,
        row: Row,
        owner: Owner<'_>,
        models: &Arc<Prepared>,
        style: Style,
        owns: impl FnOnce(Row) -> bool,
    ) -> Result<Arc<Self>> {
        ensure!(
            row.id >= crate::street_lamps::MAX_ROWS as u32
                && lit.owns(&owner.world.index)
                && owns(row),
            "actual generated lamp current producer/owner"
        );
        Self::prepare(
            source,
            Some(lit.source_hash()),
            row,
            Origin::Generated {
                point: row.point.map(f64::to_bits),
                kind: row.kind,
            },
            owner,
            models,
            style,
        )
    }
    fn prepare(
        source: &Source,
        lit_hash: Option<[u8; 32]>,
        row: Row,
        origin: Origin,
        owner: Owner<'_>,
        models: &Arc<Prepared>,
        style: Style,
    ) -> Result<Arc<Self>> {
        let head = Self::head(row.kind).context("lamp kind has no Source knockable pole")?;
        let meta = &owner
            .world
            .tiles
            .first()
            .context("lamp actual terrain owner absent")?
            .metadata;
        ensure!(
            source.owns(&owner.world.index)
                && owner.ticket.generation > 0
                && owner.ticket.tile == crate::streaming::TileId(meta.i, meta.j)
                && owner.digest != [0; 32]
                && row
                    .point
                    .into_iter()
                    .chain([style.ground, style.angle])
                    .all(f64::is_finite)
                && owner
                    .world
                    .lamp_terrain(row.point[0], row.point[1])
                    .is_some(),
            "lamp actual qualified map/World/ground publication"
        );
        ensure!(
            models.metadata().kinds[row.kind as usize].pole
                && models.metadata().kinds[row.kind as usize].head.to_bits() == head.to_bits()
                && matches!((row.kind, style.model), (0, 0) | (2, 1 | 2) | (3, 4))
                && models.mesh(style.model, false).is_some(),
            "actual Source lamp model family"
        );
        let (s, c) = style.angle.sin_cos();
        let rest = [
            [c as f32, 0., -s as f32, 0.],
            [0., 1., 0., 0.],
            [s as f32, 0., c as f32, 0.],
            [
                row.point[0] as f32,
                style.ground as f32,
                -row.point[1] as f32,
                1.,
            ],
        ];
        let mut recipe = Vec::with_capacity(256);
        recipe.extend(source.source_hash());
        recipe.extend(lit_hash.unwrap_or([0; 32]));
        recipe.extend(owner.digest);
        match origin {
            Origin::Survey { row } => {
                recipe.push(0);
                recipe.extend(row.to_le_bytes());
            }
            Origin::Generated { point, kind } => {
                recipe.push(1);
                for n in point {
                    recipe.extend(n.to_le_bytes());
                }
                recipe.push(kind);
            }
        }
        for n in row
            .point
            .into_iter()
            .chain([style.ground, style.angle, head])
        {
            recipe.extend(n.to_bits().to_le_bytes());
        }
        recipe.push(row.kind);
        recipe.push(style.model);
        recipe.extend(Prepared::encoded_sha256().as_bytes());
        let recipe = sha256(&recipe);
        Ok(Arc::new(Self {
            key: Key {
                ticket: owner.ticket,
                origin,
                survey_hash: source.source_hash(),
                lit_hash,
                recipe,
            },
            map: Arc::downgrade(&owner.world.index),
            world: Arc::downgrade(owner.world),
            models: Arc::downgrade(models),
            world_digest: owner.digest,
            point: row.point,
            ground: style.ground,
            head,
            model: style.model,
            rest,
        }))
    }
    pub fn key(&self) -> Key {
        self.key
    }
    /// Exact authored Source point, also used by cross-crate CPU carriers.
    pub fn point(&self) -> [f64; 2] {
        self.point
    }
    pub fn model(&self) -> u8 {
        self.model
    }
    pub fn ground(&self) -> f64 {
        self.ground
    }
    pub fn world_digest(&self) -> [u8; 32] {
        self.world_digest
    }
    pub fn rest(&self) -> [[f32; 4]; 4] {
        self.rest
    }
    pub fn root(&self) -> [f64; 3] {
        [self.point[0], self.ground, -self.point[1]]
    }
    pub fn centre(&self) -> [f64; 3] {
        [self.point[0], self.ground + self.head / 2., -self.point[1]]
    }
    pub fn half(&self) -> [f64; 3] {
        [0.18, self.head / 2., 0.18]
    }
    pub fn owns_map(&self, map: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(map))
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.owns_map(&world.index)
            && self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
    }
    pub fn owns_models(&self, models: &Arc<Prepared>) -> bool {
        self.models.strong_count() > 0 && self.models.ptr_eq(&Arc::downgrade(models))
    }
    pub fn same_actor(&self, other: &Self) -> bool {
        self.map.ptr_eq(&other.map)
            && self.key.origin == other.key.origin
            && self.key.survey_hash == other.key.survey_hash
            && self.key.lit_hash == other.key.lit_hash
    }
    pub fn same_body(&self, other: &Self) -> bool {
        self.same_actor(other)
            && self.point.map(f64::to_bits) == other.point.map(f64::to_bits)
            && self.ground.to_bits() == other.ground.to_bits()
            && self.head.to_bits() == other.head.to_bits()
    }
    pub fn reservation_bytes() -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + size_of::<MapIndex>()
            + size_of::<World>()
            + size_of::<Prepared>()
            + 6 * size_of::<usize>()
    }
    pub fn owner_current(
        &self,
        source: &Source,
        lit: Option<&Index>,
        row: Row,
        owner: &Owner<'_>,
        models: &Arc<Prepared>,
    ) -> bool {
        self.key.ticket == owner.ticket
            && self.owns_world(owner.world)
            && self.owns_models(models)
            && self.world_digest == owner.digest
            && self.key.survey_hash == source.source_hash()
            && self.key.lit_hash
                == if row.id >= crate::street_lamps::MAX_ROWS as u32 {
                    lit.map(Index::source_hash)
                } else {
                    None
                }
            && self.point.map(f64::to_bits) == row.point.map(f64::to_bits)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + size_of::<MapIndex>()
            + size_of::<World>()
            + size_of::<Prepared>()
            + 6 * size_of::<usize>()
    }
    /// Display follows only the sole body's delta around Source's authored box
    /// centre, premultiplied onto the unchanged canonical rest model transform.
    pub fn matrix(&self, centre: [f64; 3], rotation: [f64; 4]) -> Result<[[f32; 4]; 4]> {
        let q = glam::DQuat::from_array(rotation);
        ensure!(
            centre.into_iter().all(f64::is_finite)
                && q.is_finite()
                && (q.length_squared() - 1.).abs() <= 1e-8,
            "actual lamp sole rigid pose"
        );
        let delta = glam::DMat4::from_rotation_translation(q, glam::DVec3::from_array(centre))
            * glam::DMat4::from_translation(-glam::DVec3::from_array(self.centre()));
        let out = (delta * glam::Mat4::from_cols_array_2d(&self.rest).as_dmat4())
            .as_mat4()
            .to_cols_array_2d();
        ensure!(
            out.iter().flatten().all(|n| n.is_finite()),
            "finite actual lamp draw delta"
        );
        Ok(out)
    }
}

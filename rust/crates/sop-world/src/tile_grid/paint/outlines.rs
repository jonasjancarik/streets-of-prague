//! tiles.ts outlines are independent of roof ownership and decorative parts.
//! An explicitly empty IPR solid list is authoritative, an absent one isn't.
use super::*;
use crate::{TileMetadata, landmarks::Outcome, streaming::TileId};

pub(crate) struct Outlines<'a> {
    pub levels: bool,
    pub tile: &'a TileMetadata,
    pub landmarks: &'a Outcome,
    pub sources: Option<&'a crate::tile_sources::TileSources>,
    pub shelter_rows: &'a [u32],
}
impl Outlines<'_> {
    pub(crate) fn surveyed(&self) -> bool {
        self.tile.ipr.is_some() && self.tile.source_solid_present
    }
    pub(super) fn buildings(&self) -> Result<impl Iterator<Item = &Polygon> + Clone> {
        let surveyed = self.surveyed();
        let tile = TileId(self.tile.i, self.tile.j);
        // tiles.ts appends solid monuments on every touched tile, even
        // without a resident model or an OSM/IPR building at this point.
        let monuments = self.sources.map(|s| s.wire_solids(tile)).transpose()?;
        Ok(self
            .tile
            .buildings
            .iter()
            .enumerate()
            .filter(move |(row, b)| {
                b.minh < 3.
                    && (!surveyed || b.no_ipr)
                    && !self.shelter_rows.contains(&(*row as u32))
                    && !self.landmarks.excludes_house(*row as u32)
            })
            .map(|(_, b)| &b.rings)
            .chain(
                self.tile
                    .solid
                    .iter()
                    .enumerate()
                    .filter(move |(row, _)| {
                        // Partial replacements need cell-level exclusion against the
                        // authored model footprint. The bounded scan handles those.
                        surveyed
                            && !self.landmarks.excludes_solid(*row as u32)
                            && self.landmarks.partial_solid_work(tile, *row as u32) == 0
                    })
                    .map(|(_, p)| p),
            )
            .chain(monuments.into_iter().flatten()))
    }
}

pub(super) fn fill<'a>(
    geo: Geo,
    red: Vec<u8>,
    paint: Paint,
    paths: impl Iterator<Item = &'a Polygon> + Clone,
    scratch: usize,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>> {
    let mut count = Counts::default();
    for p in paths.clone() {
        ensure!(!cancelled(), "grid outline cancelled");
        count.polygon(p, geo)?;
    }
    if count.polygons == 0 {
        return Ok(red);
    }
    let bytes = count.polygons * size_of::<canvas_lines::Polygon>()
        + count.contours * size_of::<canvas_lines::Ring>()
        + count.vertices * size_of::<canvas_lines::Point>();
    let scratch_bytes = scratch
        .checked_sub(bytes)
        .context("grid outline path credit")?;
    ensure!(scratch_bytes >= red.len(), "grid outline canvas credit");
    let mut polygons = Vec::new();
    polygons.try_reserve_exact(count.polygons)?;
    ensure!(
        polygons.capacity() == count.polygons,
        "grid outline table credit"
    );
    for p in paths {
        let poly = polygon(p, geo);
        ensure!(
            poly.capacity() == poly.len() && poly.iter().all(|r| r.capacity() == r.len()),
            "grid outline capacity"
        );
        polygons.push(poly);
    }
    let [width, height] = geo.dimensions();
    let limits = Limits::default();
    let work = limits
        .work
        .checked_sub((count.vertices * 2 + count.contours + count.polygons) as u64)
        .context("grid outline work")?;
    Ok(canvas_lines::render_opaque_over(
        width,
        height,
        &[Draw::Fill {
            polygons: &polygons,
            paint,
        }],
        Limits {
            scratch_bytes,
            work,
            ..limits
        },
        Some(red),
    )?
    .red)
}

#[test]
fn survey_presence_clearance_and_mask_coverage() -> Result<()> {
    let square =
        |x: f64| serde_json::json!([[[x, 2.1], [x + 1.23, 2.1], [x + 1.23, 4.4], [x, 4.4]]]);
    let mut tile: TileMetadata = serde_json::from_value(serde_json::json!({
        "i":0,"j":0,"box":[0,0,10,10],"ipr":{"triangles":2,"buildings":1},
        "areas":{"water":[square(0.13)]},
        "buildings":[{"rings":square(2.2)},{"rings":square(4.25),"part":true,"minh":2.99,"noIpr":true},
            {"rings":square(6.11),"minh":3.0,"noIpr":true}]
    }))?;
    let marks = Outcome::default();

    assert_eq!(
        Outlines {
            levels: true,
            tile: &tile,
            landmarks: &marks,
            sources: None,
            shelter_rows: &[]
        }
        .buildings()?
        .count(),
        2
    );
    tile.source_solid_present = true;
    assert_eq!(
        Outlines {
            levels: true,
            tile: &tile,
            landmarks: &marks,
            sources: None,
            shelter_rows: &[]
        }
        .buildings()?
        .count(),
        1
    );
    tile.solid.push(serde_json::from_value(square(8.13))?);
    let geo = Geo {
        size: [10., 10.],
        origin: [0., 0.],
    };
    let monument = square(6.11);
    let bytes = serde_json::to_vec(&serde_json::json!([
        {"name":"monument","tiles":["1_0","0_0"],"home":"1_0","solid":true,"polygons":[monument]},
        {"name":"elsewhere","tiles":["1_0"],"solid":true,"polygons":[square(0.7)]},
        {"name":"visual","tiles":["0_0"],"polygons":[square(2.2)]}
    ]))?;
    let sources = crate::tile_sources::TileSources::decode(Some(&bytes))?;
    let mut cells = [0u8; 400];
    paint_detail(
        geo,
        &mut cells,
        Some(&Outlines {
            levels: true,
            tile: &tile,
            landmarks: &marks,
            sources: Some(&sources),
            shelter_rows: &[],
        }),
        &[],
        &[],
        &[],
        1 << 20,
        &|| false,
    )?;
    let expected = paint(&Input {
        size: geo.size,
        origin: geo.origin,
        areas: Areas {
            water: tile.areas["water"].clone(),
            bridge: vec![],
        },
        roads: Roads { bridge: vec![] },
        levels: true,
        walls: vec![],
        buildings: vec![
            Footprint {
                rings: tile.buildings[1].rings.clone(),
            },
            Footprint {
                rings: tile.solid[0].clone(),
            },
            Footprint {
                rings: serde_json::from_value(monument)?,
            },
        ],
        sheds: vec![],
        passages: vec![],
    })?;
    for (cell, red) in cells.iter().zip(expected.red.rchunks_exact(20).flatten()) {
        assert_eq!(*cell, u8::from(*red > 100));
    }
    Ok(())
}

#[test]
fn unlevelled_bridge_opens_water_and_walls_before_buildings() -> Result<()> {
    let square = |x: f64, width: f64| {
        serde_json::json!([[[x, 1.1], [x + width, 1.1], [x + width, 5.2], [x, 5.2]]])
    };
    let tile: TileMetadata = serde_json::from_value(serde_json::json!({
        "i":0,"j":0,"box":[0,0,10,10],
        "areas":{"water":[square(0.13, 9.5)], "bridge":[square(2.12, 2.6)]},
        "roads":{"bridge":[square(5.15, 2.7)]},
        "buildings":[{"rings":square(5.6, 1.1)}]
    }))?;
    let geo = Geo::from_bounds(tile.r#box);
    let marks = Outcome::default();
    let pts = vec![[0., 3.2], [9., 3.2]];
    let walls = [serde_json::from_value(serde_json::json!({"pts":pts}))?];
    for levels in [false, true] {
        let o = Outlines {
            levels,
            tile: &tile,
            landmarks: &marks,
            sources: None,
            shelter_rows: &[],
        };
        let mut cells = [0u8; 400];
        paint_detail(
            geo,
            &mut cells,
            Some(&o),
            &walls,
            &[],
            &[],
            1 << 20,
            &|| false,
        )?;
        let expected = paint(&Input {
            size: geo.size,
            origin: geo.origin,
            levels,
            areas: Areas {
                water: tile.areas["water"].clone(),
                bridge: tile.areas["bridge"].clone(),
            },
            roads: Roads {
                bridge: tile.roads["bridge"].clone(),
            },
            walls: vec![Wall { pts: pts.clone() }],
            buildings: vec![Footprint {
                rings: tile.buildings[0].rings.clone(),
            }],
            sheds: vec![],
            passages: vec![],
        })?;
        for (cell, red) in cells.iter().zip(expected.red.rchunks_exact(20).flatten()) {
            assert_eq!(*cell, u8::from(*red > 100));
        }
    }
    Ok(())
}

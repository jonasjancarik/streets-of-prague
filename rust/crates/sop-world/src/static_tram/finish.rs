use super::*;
use crate::{ground_subdivision as g, road_height::Side};
struct Source<'a> {
    world: &'a World,
    sides: Option<crate::steps::Sides<'a>>,
    deck: Option<usize>,
    street: bool,
    cancel: &'a dyn Fn() -> bool,
    terrain_fallback_samples: std::cell::Cell<usize>,
}
impl Source<'_> {
    fn height(&self, x: f64, y: f64, side: Side) -> Result<f64> {
        ensure!(!(self.cancel)(), "static tram cancelled");
        let h = if let Some(d) = self.deck {
            let h = self
                .world
                .declared_level_sample(d, x, y)
                .context("static tram missing declared height")?;
            let h = if h.is_nan() {
                self.terrain_fallback_samples
                    .set(self.terrain_fallback_samples.get() + 1);
                self.world.deck_terrain(x, y)
            } else {
                h
            };
            h + 0.12
        } else {
            let side = match side {
                Side::Label(n) => Some(n),
                Side::False => None,
                Side::True => None,
            };
            self.world.tram_ground(x, y, side)
        };
        ensure!(
            h.is_finite(),
            "static tram unready height at {x},{y} deck {:?}",
            self.deck
        );
        Ok(h)
    }
}
impl g::BendSource for Source<'_> {
    type Error = anyhow::Error;
    fn side(&mut self, x: f64, y: f64) -> Result<u8> {
        Ok(self.sides.as_ref().map_or(0, |s| s.at(x, y)))
    }
    fn heights(&mut self, x: f64, y: f64, side: Side) -> Result<[f64; 3]> {
        Ok([
            self.height(x, y, side)?,
            self.world.tram_depth(x, y, true),
            self.world.tram_depth(x, y, false),
        ])
    }
}
impl g::RefinementSource for Source<'_> {
    fn height(&mut self, x: f64, y: f64, side: Option<Side>) -> Result<f64> {
        Source::height(self, x, y, side.unwrap_or(Side::False))
    }
}
impl g::CutSource for Source<'_> {
    type Error = anyhow::Error;
    fn label(&mut self, x: f64, y: f64) -> Result<u8> {
        g::BendSource::side(self, x, y)
    }
}
impl g::DrapeSource for Source<'_> {
    type Error = anyhow::Error;
    fn height(&mut self, x: f64, y: f64, side: Side) -> Result<f64> {
        Source::height(self, x, y, side)
    }
    fn depth(&mut self, x: f64, y: f64) -> Result<f64> {
        Ok(if self.deck.is_some() {
            0.
        } else {
            self.world.tram_depth(x, y, self.street)
        })
    }
}
fn kernel<T, E: std::fmt::Debug>(r: std::result::Result<T, g::Error<E>>) -> Result<T> {
    r.map_err(|e| anyhow::anyhow!("static tram ground finish: {e:?}"))
}
pub(super) fn append(
    out: &mut Prepared,
    world: &World,
    mut geometry: g::Geometry,
    kind: Kind,
    deck: Option<usize>,
    order: i32,
    m: &mut Meter<'_>,
) -> Result<()> {
    if geometry.indices.is_empty() {
        return Ok(());
    }
    for tri in geometry.indices.as_chunks_mut::<3>().0 {
        let a = geometry.positions[tri[0]];
        let b = geometry.positions[tri[1]];
        let c = geometry.positions[tri[2]];
        if (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) < 0. {
            tri.swap(1, 2)
        }
    }
    let t = &world.tiles[0].metadata;
    let sides = if deck.is_none() {
        crate::steps::Sides::new(
            t.terraces.as_deref(),
            t.areas.get("water").map_or(&[], Vec::as_slice),
        )
    } else {
        None
    };
    let limits = g::Limits {
        vertices: 32768,
        indices: 196608,
        bytes: m
            .budget
            .preparation_bytes
            .saturating_sub(out.retained_bytes())
            .saturating_sub(m.external_bytes),
        work: WORK.saturating_sub(m.stats.work),
    };
    ensure!(
        limits.bytes >= geometry.retained_bytes(),
        "static tram existing output overlap"
    );
    let mut source = Source {
        world,
        sides,
        deck,
        street: kind == Kind::Trambed,
        cancel: m.cancel,
        terrain_fallback_samples: std::cell::Cell::new(0),
    };
    let p = if deck.is_some() {
        kernel(g::prepare::<anyhow::Error>(
            geometry,
            2.,
            None::<fn(&[[f64; 3]], usize, usize, f64) -> Result<bool>>,
            limits,
        ))?
    } else {
        kernel(g::prepare_refined(
            geometry,
            g::RefinementSettings {
                bend: g::BendSettings {
                    fine: 8.,
                    flat: 0.,
                    road_boxes: None,
                    has_sides: source.sides.is_some(),
                },
                afloat: false,
                raster: None,
            },
            &mut source,
            limits,
        ))?
    };
    let (p, sides) = if let Some(s) = &source.sides {
        let outlines = s.outlines().map(|(_, p)| p.clone()).collect();
        let cut = kernel(g::prepare_cut(p, outlines, &mut source, limits))?;
        (cut.prepared, Some(cut.sides))
    } else {
        (p, None)
    };
    let conformed = if deck.is_some() {
        g::Conformed { prepared: p, sides }
    } else {
        kernel(g::conform(p, sides, t.r#box, 2., limits))?
    };
    let arrays = kernel(g::pack_draped(conformed, false, &mut source, limits))?;
    m.stats.terrain_fallback_samples += source.terrain_fallback_samples.get();
    m.work(arrays.work)?;
    m.phase(out.retained_bytes() + arrays.peak_bytes)?;
    let mut part = Part {
        vertices: Vec::new(),
        hold: None,
        indices: arrays.indices,
        bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        kind,
        level: deck.map_or(0, |d| t.structures[d].level),
        order,
        top_only: false,
    };
    let n = arrays.positions.len();
    part.vertices.try_reserve_exact(n)?;
    m.phase(
        out.retained_bytes()
            + arrays.positions.capacity() * 12
            + arrays.normals.capacity() * 12
            + arrays.alpha.as_ref().map_or(0, |a| a.capacity() * 4)
            + part.indices.capacity() * 4
            + part.vertices.capacity() * 16,
    )?;
    for (i, p) in arrays.positions.into_iter().enumerate() {
        ensure!(
            p.iter().all(|v| v.is_finite()),
            "static tram finite final position"
        );
        for (a, &v) in p.iter().enumerate() {
            part.bounds[0][a] = part.bounds[0][a].min(v);
            part.bounds[1][a] = part.bounds[1][a].max(v);
        }
        let coordinate = arrays.alpha.as_ref().map_or(0., |v| v[i]);
        ensure!(coordinate.is_finite(), "static tram finite coordinate");
        part.vertices.push(Vertex {
            position: p,
            coordinate,
        });
    }
    ensure!(
        part.indices.iter().all(|i| (*i as usize) < n),
        "static tram actual indices"
    );
    m.stats.vertices += n;
    m.stats.indices += part.indices.len();
    out.parts.push(part);
    ensure!(
        out.retained_bytes() <= OUTPUT_BYTES.min(m.budget.retained_bytes),
        "static tram remaining packet"
    );
    Ok(())
}

use super::*;
use crate::{ground_subdivision as g, road_height::Side};
struct Source<'a> {
    world: &'a World,
    sides: Option<crate::steps::Sides<'a>>,
    deck: Option<usize>,
    street: bool,
    drop:f64,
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
            if self.world.tiles[0].metadata.structures[d].level<0{h+0.05}else{self.world.deck_finish(d,x,y,h)-self.drop}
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
        if self.deck.is_some(){return Ok([self.height(x,y,side)?,0.,0.])}
        Ok([
            self.height(x, y, side)?,
            self.world.tram_depth(x, y, true),
            self.world.tram_depth(x, y, false),
        ])
    }
}
impl g::RefinementSource for Source<'_>{
    fn terrain_detail(&self,x:f64,y:f64)->Option<(bool,bool,u8)>{if self.deck.is_some(){None}else{self.world.terrain_detail(x,y)}}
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
    let vertices = if deck.is_some() && m.native() { usize::from(u16::MAX) + 1 } else { 32768 };
    let limits = g::Limits {
        vertices,
        indices: vertices * 6,
        bytes: m
            .budget
            .preparation_bytes
            .saturating_sub(out.retained_bytes())
            .saturating_sub(m.external_bytes),
        work: m.work_limit().saturating_sub(m.stats.work),
    };
    ensure!(
        limits.bytes >= geometry.retained_bytes(),
        "static tram existing output overlap"
    );
    let mut source = Source {
        world,
        sides,
        deck,
        drop:if kind==Kind::SurveyBase || (kind==Kind::SurveyRoad && order== -599){0.03}else{0.},
        street: kind == Kind::Trambed,
        cancel: m.cancel,
        terrain_fallback_samples: std::cell::Cell::new(0),
    };
    let surveyed=deck.is_some_and(|i|t.structures[i].deck_surface.is_some());
    let p = if deck.is_some() && !surveyed {
        let mut slice = m.stats.work / crate::facade_shade::SLICE_WORK;
        kernel(g::prepare_uniform::<anyhow::Error>(geometry, 2., limits, |work| {
            let at = (m.stats.work + work) / crate::facade_shade::SLICE_WORK;
            if m.native() && at != slice {
                slice = at;
                std::thread::yield_now();
            }
            if (m.cancel)() { Err(g::Error::Cancelled) } else { Ok(()) }
        }))?
    } else {
        kernel(g::prepare_refined(
            geometry,
            g::RefinementSettings {
                bend: g::BendSettings {
                    fine: if surveyed{0.5}else{8.},
                    flat: if surveyed{2.}else{0.},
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
    let n = arrays.positions.len();
    ensure!(n <= limits.vertices, "static tram retained index vertex bound");
    m.phase(out.retained_bytes() + arrays.positions.capacity()*12 + arrays.normals.capacity()*12
        + arrays.alpha.as_ref().map_or(0,|v|v.capacity()*4) + arrays.indices.capacity()*4
        + arrays.indices.len()*2 + n*16 + size_of::<Part>())?;
    let mut indices=Vec::new();
    indices.try_reserve_exact(arrays.indices.len())?;
    m.work(arrays.indices.len() as u64)?;
    for &i in &arrays.indices {
        ensure!((i as usize)<n,"static tram actual index before narrowing");
        indices.push(u16::try_from(i).context("static tram lossless retained index")?);
    }
    #[cfg(test)]
    assert!(indices.iter().zip(&arrays.indices).all(|(&stored,&original)|u32::from(stored)==original),"every actual static-tram index remains exact");
    drop(arrays.indices);
    let mut part = Part {
        vertices: Vec::new(),
        hold: None,
        indices,
        bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        kind,
        charles_setts:0,
        level: deck.map_or(0, |d| t.structures[d].level),
        order,
        top_only: kind.railway(),
    };
    part.vertices.try_reserve_exact(n)?;
    m.phase(
        out.retained_bytes()
            + arrays.positions.capacity() * 12
            + arrays.normals.capacity() * 12
            + arrays.alpha.as_ref().map_or(0, |a| a.capacity() * 4)
            + part.indices.capacity() * 2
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
    if kind == Kind::DeckAsphalt
        && order == -599
        && let Some(deck) = deck
    {
        m.phase(
            out.retained_bytes()
                + part.retained_bytes()
                + arrays.normals.capacity() * 12
                + arrays.alpha.as_ref().map_or(0, |v| v.capacity() * 4)
                + crate::bridge_stone::PREPARATION_BYTES
                + part.indices.len() * 2
                + part.indices.len() / 3,
        )?;
        if let Some(recipe) = crate::bridge_stone::Recipe::prepare(&world.index, t)? {
            let rails = crate::bridge_stone::rails(world, deck, &recipe.bridge)?;
            if !rails.is_empty() {
                let mut flags = Vec::new();
                flags.try_reserve_exact(part.indices.len() / 3)?;
                let mut selected = 0usize;
                for tri in part.indices.as_chunks::<3>().0 {
                    let p = tri.map(|i| part.vertices[i as usize].position);
                    let point = [
                        p.iter().map(|p| f64::from(p[0])).sum::<f64>() / 3.,
                        -p.iter().map(|p| f64::from(p[2])).sum::<f64>() / 3.,
                    ];
                    let walk = crate::bridge_stone::belongs(point, &rails, || m.work(1))?;
                    selected += usize::from(walk) * 3;
                    flags.push(walk);
                }
                if selected > 0 {
                    let mut indices = Vec::new();
                    indices.try_reserve_exact(part.indices.len())?;
                    indices.resize(part.indices.len(), 0);
                    let (mut walk, mut other) = (0, selected);
                    for (tri, selected) in part.indices.as_chunks::<3>().0.iter().zip(flags) {
                        let at = if selected {
                            let p = walk;
                            walk += 3;
                            p
                        } else {
                            let p = other;
                            other += 3;
                            p
                        };
                        indices[at..at + 3].copy_from_slice(tri);
                    }
                    part.indices = indices;
                    part.charles_setts = selected;
                }
            }
        }
    }
    drop(arrays.normals);
    drop(arrays.alpha);
    m.stats.vertices += n;
    m.stats.indices += part.indices.len();
    out.parts.push(part);
    ensure!(
        out.retained_bytes() <= m.output_limit(),
        "static tram remaining packet: actual={} limit={} budget={}", out.retained_bytes(), m.output_limit(), m.budget.retained_bytes
    );
    Ok(())
}

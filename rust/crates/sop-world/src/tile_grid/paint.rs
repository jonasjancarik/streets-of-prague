//! Exact source tileGrid paint recipe. Inputs are the effective worker land
//! inputs, not proof that raw map footprints are already the visible outlines.
use super::{Grid, finish};
use crate::{
    bounded::Polygon,
    canvas_lines::{self, Cap, Draw, Limits, Paint},
    raster::Geo,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
#[derive(Deserialize)]
pub struct Areas {
    #[serde(default)]
    pub water: Vec<Polygon>,
    #[serde(default)]
    pub bridge: Vec<Polygon>,
}
#[derive(Deserialize)]
pub struct Roads {
    #[serde(default)]
    pub bridge: Vec<Polygon>,
}
#[derive(Deserialize)]
pub struct Footprint {
    pub rings: Polygon,
}
#[derive(Deserialize)]
pub struct Wall {
    pub pts: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
pub struct Passage {
    pub pts: Vec<[f64; 2]>,
    pub w: f64,
}
#[derive(Deserialize)]
pub struct Input {
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub areas: Areas,
    pub roads: Roads,
    pub buildings: Vec<Footprint>,
    pub walls: Vec<Wall>,
    pub sheds: Vec<Vec<f64>>,
    pub passages: Vec<Passage>,
    /// Actual worker's leveled-profile flag, not inferred from an empty level list.
    pub levels: bool,
}
#[derive(Default)]
struct Counts {
    polygons: usize,
    contours: usize,
    vertices: usize,
}
impl Counts {
    fn points(&mut self, p: &[[f64; 2]], geo: Geo) -> Result<()> {
        self.vertices = self
            .vertices
            .checked_add(p.len())
            .ok_or_else(|| anyhow::anyhow!("grid vertex overflow"))?;
        self.contours += 1;
        ensure!(
            self.vertices <= 131072 && self.contours <= 16384,
            "grid geometry count budget"
        );
        for &[x, y] in p {
            ensure!(
                [x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6),
                "invalid grid coordinate"
            );
            ensure!(
                geo.px(x, y)
                    .into_iter()
                    .all(|v| v.is_finite() && v.abs() <= 8192.),
                "grid device coordinate budget"
            );
        }
        Ok(())
    }
    fn polygon(&mut self, p: &Polygon, geo: Geo) -> Result<()> {
        self.polygons += 1;
        ensure!(self.polygons <= 4096, "grid polygon budget");
        for r in p {
            self.points(r, geo)?;
        }
        Ok(())
    }
}
fn points(p: &[[f64; 2]], geo: Geo) -> canvas_lines::Ring {
    p.iter()
        .map(|p| geo.px(p[0], p[1]).map(|v| v as f32))
        .collect()
}
fn polygon(p: &Polygon, geo: Geo) -> canvas_lines::Polygon {
    p.iter().map(|r| points(r, geo)).collect()
}
fn shed(s: &[f64]) -> Result<Polygon> {
    ensure!(
        s.len() >= 5 && s[..5].iter().all(|v| v.is_finite() && v.abs() <= 1e6),
        "invalid grid shed"
    );
    let [x, y, h, l, w] = [s[0], s[1], s[2], s[3] / 2., s[4] / 2.];
    let c = h.cos();
    let a = h.sin();
    Ok(vec![
        [[-l, -w], [l, -w], [l, w], [-l, w]]
            .into_iter()
            .map(|[u, v]| [x + u * c - v * a, y + u * a + v * c])
            .collect(),
    ])
}
/// The exact existing Source shed paint pass for a borrowed tile-local base grid.
/// No flood, bridge/water override or synthetic ground is introduced.
pub(crate) fn sheds(rows:&[Vec<f64>],geo:Geo,available:usize,work:u64)->Result<(canvas_lines::Image,usize)>{
 ensure!(geo.valid()&&rows.len()<=4096,"shed source mask scope/count");let [w,h]=geo.dimensions();let cells=w.checked_mul(h).context("shed raster size")?;ensure!(cells<=1024*1024,"shed tile-local raster count");
 let source=rows.len().checked_mul(80).and_then(|n|n.checked_add(512)).context("shed mask input bytes")?;let scratch=cells.checked_mul(2).and_then(|n|n.checked_add(64*1024)).context("shed mask Canvas bound")?;ensure!(source+scratch<=available,"shed source mask before allocation");
 let mut polys=Vec::new();polys.try_reserve_exact(rows.len())?;ensure!(polys.capacity()==rows.len(),"shed exact mask owner");for row in rows{let corners=shed(row)?;polys.push(polygon(&corners,geo));}
 let image=canvas_lines::render_opaque(w,h,&[Draw::Fill{polygons:&polys,paint:Paint::White}],Limits{scratch_bytes:scratch,work:work.min(Limits::default().work),..Limits::default()})?;Ok((image,source+scratch))
}
/// Fresh opaque raw-red Canvas result; threshold and flood are separate. No
/// native tile or moving lease becomes ready merely by constructing these DTOs.
pub fn paint(input: &Input) -> Result<canvas_lines::Image> {
    let geo = Geo {
        size: input.size,
        origin: input.origin,
    };
    ensure!(geo.valid(), "invalid grid geo");
    ensure!(
        input.sheds.len() <= 4096 && input.passages.len() <= 4096 && input.walls.len() <= 16384,
        "grid recipe count budget"
    );
    let mut count = Counts::default();
    for p in &input.areas.water {
        count.polygon(p, geo)?;
    }
    if !input.levels {
        for p in input.areas.bridge.iter().chain(&input.roads.bridge) {
            count.polygon(p, geo)?;
        }
    }
    for b in &input.buildings {
        count.polygon(&b.rings, geo)?;
    }
    for w in &input.walls {
        count.points(&w.pts, geo)?;
    }
    for p in &input.passages {
        ensure!(
            p.w.is_finite() && p.w * 2. > 1. && p.w * 2. <= 32.,
            "unqualified grid passage width"
        );
        count.points(&p.pts, geo)?;
    }
    // One small footprint per shed. Its source cos/sin operation order stays f64
    // until the same final Canvas Float32 conversion as the other shapes.
    let mut sheds = Vec::with_capacity(input.sheds.len());
    for s in &input.sheds {
        let p = shed(s)?;
        count.polygon(&p, geo)?;
        sheds.push(p);
    }
    let water = input
        .areas
        .water
        .iter()
        .map(|p| polygon(p, geo))
        .collect::<Vec<_>>();
    let walls = input
        .walls
        .iter()
        .map(|w| points(&w.pts, geo))
        .collect::<Vec<_>>();
    let bridges = if input.levels {
        Vec::new()
    } else {
        input
            .areas
            .bridge
            .iter()
            .chain(&input.roads.bridge)
            .map(|p| polygon(p, geo))
            .collect()
    };
    let buildings = input
        .buildings
        .iter()
        .map(|b| polygon(&b.rings, geo))
        .collect::<Vec<_>>();
    let sheds = sheds.iter().map(|p| polygon(p, geo)).collect::<Vec<_>>();
    let passages = input
        .passages
        .iter()
        .map(|p| vec![points(&p.pts, geo)])
        .collect::<Vec<_>>();
    let mut draws = Vec::with_capacity(5 + passages.len());
    draws.push(Draw::Fill {
        polygons: &water,
        paint: Paint::White,
    });
    draws.push(Draw::Stroke {
        lines: &walls,
        width: 1.8,
        cap: Cap::Butt,
        paint: Paint::White,
    });
    if !input.levels {
        draws.push(Draw::Fill {
            polygons: &bridges,
            paint: Paint::Black,
        });
    }
    draws.push(Draw::Fill {
        polygons: &buildings,
        paint: Paint::White,
    });
    draws.push(Draw::Fill {
        polygons: &sheds,
        paint: Paint::White,
    });
    for (p, lines) in input.passages.iter().zip(&passages) {
        draws.push(Draw::Stroke {
            lines,
            width: (p.w * 2.) as f32,
            cap: Cap::Square,
            paint: Paint::Black,
        });
    }
    let [w, h] = geo.dimensions();
    canvas_lines::render_opaque(w, h, &draws, Limits::default()).map_err(Into::into)
}
pub fn prepare(input: &Input, edges: &[crate::steps::Edge], seeds: &[[f64; 2]]) -> Result<Grid> {
    let image = paint(input)?;
    finish(
        Geo {
            size: input.size,
            origin: input.origin,
        },
        image.red,
        edges,
        seeds,
    )
}

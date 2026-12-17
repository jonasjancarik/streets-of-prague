//! Source ground.ts deckLayers. Map assembly clips straight road ribbons
//! and supplies the simultaneous slip-road edits before native draping.
use super::*;
type Point = [f64; 2];
type Line = Vec<Point>;
#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Surface {
    Clipped { cut: Vec<crate::bounded::Polygon> },
    Ribbon { pts: Line, sides: Line },
}
#[derive(Debug, serde::Deserialize)]
pub(crate) struct Streets {
    pub level: i32,
    pub divided: bool,
    road: Vec<Surface>,
    kerbs: Vec<Line>,
    wedges: Vec<Line>,
    bars: Vec<Line>,
    dashed: Vec<Line>,
    solid: Vec<Line>,
}
impl Streets {
    pub fn validate(&self) -> Result<()> {
        let line = |l: &Line| {
            l.len() <= 8192 && l.iter().flatten().all(|p| p.is_finite() && p.abs() < 1e6)
        };
        ensure!(
            self.road.len() <= 1024 && self.level > 0,
            "invalid source bridge level"
        );
        for surface in &self.road {
            match surface {
                Surface::Clipped { cut } => {
                    ensure!(cut.iter().flatten().all(line), "clipped deck contour")
                }
                Surface::Ribbon { pts, sides } => ensure!(
                    line(pts)
                        && pts.len() >= 2
                        && pts.len() == sides.len()
                        && line(sides)
                        && sides.iter().flatten().all(|v| v.abs() < 100.),
                    "deck sides"
                ),
            }
        }
        ensure!(
            self.wedges
                .iter()
                .all(|l| line(l) && l.len() >= 4 && l.len().is_multiple_of(2)),
            "deck wedge"
        );
        for lines in [&self.kerbs, &self.bars, &self.dashed, &self.solid] {
            ensure!(
                lines.len() <= 8192 && lines.iter().all(line),
                "deck markings"
            );
        }
        Ok(())
    }
    pub(super) fn surface(
        &self,
        out: &mut Prepared,
        world: &Arc<World>,
        i: usize,
        order: &mut i32,
        m: &mut Meter<'_>,
    ) -> Result<()> {
        for road in &self.road {
            let (g, kind) = match road {
                Surface::Clipped { cut } => (geometry::polygons(cut, m)?, Kind::SurveyRoad),
                Surface::Ribbon { pts, sides } => {
                    (geometry::ribbon(pts, sides, m)?, Kind::DeckAsphalt)
                }
            };
            finish::append(out, world, g, kind, Some(i), *order, m)?;
            *order += 1;
        }
        for strip in &self.wedges {
            let n = strip.len();
            m.work(n as u64)?;
            m.phase(out.retained_bytes() + n * 48)?;
            let mut g = geometry::Geometry::default();
            g.positions.try_reserve_exact(n)?;
            g.indices.try_reserve_exact((n - 2) * 3)?;
            g.positions.extend(strip.iter().map(|&[x, y]| [x, 0., -y]));
            for k in (2..n).step_by(2) {
                g.indices.extend([k - 2, k - 1, k + 1, k - 2, k + 1, k])
            }
            finish::append(out, world, g, Kind::DeckAsphalt, Some(i), *order, m)?;
            *order += 1;
        }
        if !self.divided {
            let lines = self.kerbs.iter().map(Vec::as_slice).collect::<Vec<_>>();
            m.external_bytes += lines.capacity() * size_of::<&[Point]>();
            let g = geometry::ribbons(&lines, &[[-0.125, 0.125]], false, m)?;
            finish::append(out, world, g, Kind::DeckKerb, Some(i), *order, m)?;
            m.external_bytes -= lines.capacity() * size_of::<&[Point]>();
            *order += 1;
        }
        Ok(())
    }
    pub(super) fn paint(
        &self,
        out: &mut Prepared,
        world: &Arc<World>,
        i: usize,
        mut order: i32,
        m: &mut Meter<'_>,
    ) -> Result<()> {
        if !self.bars.is_empty() {
            paint::append(out, world, &self.bars, (false, 0.38), i, order, m)?;
            order += 1;
        }
        m.stats.paint_dashed += self.dashed.len();
        m.stats.paint_solid += self.solid.len();
        paint::append(out, world, &self.dashed, (true, 0.13), i, order, m)?;
        paint::append(out, world, &self.solid, (false, 0.13), i, order + 1, m)
    }
}

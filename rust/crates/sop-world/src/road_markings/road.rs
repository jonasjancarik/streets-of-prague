//! Whole Source road markings, reusing actual World terrain/declared levels and paint finish.
use super::paint::{self, Edge};
use crate::{
    MaterialFamily, Mesh,
    bounded::World,
    render_roles::Role,
    sports_ground::{self, Layer},
    tile_sources::TileSources,
};
use anyhow::{Context, Result, ensure};
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub requested: bool,
    pub dashed: usize,
    pub solid: usize,
    pub arrows: usize,
    pub parking: [usize; 4],
    pub levels: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub bytes: usize,
    pub work: u64,
    pub phase_bytes: usize,
    pub source_bytes: usize,
    pub turn_digest: [u8; 32],
}
const WORK: u64 = 20_000_000;
const OUTPUT: usize = 4 * 1024 * 1024;
struct Builder<'a> {
    world: &'a World,
    available: usize,
    base: usize,
    cancel: &'a dyn Fn() -> bool,
    mesh: Mesh,
    stats: Stats,
}
impl Builder<'_> {
    fn layer(
        &mut self,
        geometry: crate::ground_subdivision::Geometry,
        lines: Option<(&[Vec<[f64; 2]>], f64)>,
        level: Option<usize>,
        family: MaterialFamily,
        color: [u8; 3],
    ) -> Result<()> {
        if geometry.indices.is_empty() {
            return Ok(());
        }
        let prior = crate::pavement_laying::mesh_bytes(&self.mesh);
        let available = self
            .available
            .checked_sub(self.base + prior)
            .context("road paint live source/output")?;
        ensure!(
            geometry.retained_bytes() <= available,
            "road paint initial geometry credit"
        );
        let role = match family {
            MaterialFamily::LanePaint|MaterialFamily::HatchPaint|MaterialFamily::TaperPaint|MaterialFamily::CyclePaint => Role::RoadLanePaint,
            MaterialFamily::ParkingPaint => Role::RoadParkingPaint,
            MaterialFamily::ArrowPaint => Role::RoadArrowPaint,
            _ => anyhow::bail!("road paint family"),
        };
        let (mut mesh, info) = sports_ground::finish(
            self.world,
            geometry,
            Layer {
                stats: Default::default(),
                work_limit: WORK - self.stats.work,
                hold: lines,
                street: true,
                level,
                family,
                role,
            },
            available,
            OUTPUT
                .checked_sub(prior)
                .context("road paint remaining output")?,
            self.cancel,
        )?;
        self.stats.work = self
            .stats
            .work
            .checked_add(info.work)
            .context("road paint whole finish work")?;
        ensure!(self.stats.work <= WORK, "road paint complete work");
        self.stats.phase_bytes = self
            .stats
            .phase_bytes
            .max(self.base + prior + info.phase_bytes);
        for p in &mut mesh.vertices {
            p.color = color.map(crate::linear);
        }
        self.stats.triangles += mesh.vertices.len() / 3;
        self.stats.vertices += mesh.vertices.len();
        let peak = crate::utility_covers::append_prepaid(
            &mut self.mesh,
            mesh,
            self.available - self.base - prior,
        )?;
        self.stats.phase_bytes = self.stats.phase_bytes.max(self.base + prior + peak);
        ensure!(
            crate::pavement_laying::mesh_bytes(&self.mesh) <= OUTPUT,
            "road paint complete output"
        );
        Ok(())
    }
    fn geometry(
        &self,
        lines: &[Vec<[f64; 2]>],
        width: f64,
    ) -> Result<crate::ground_subdivision::Geometry> {
        let count = sports_ground::count(lines)?;
        let bytes = count
            .segments
            .checked_mul(4 * 24 + 6 * std::mem::size_of::<usize>())
            .and_then(|n| n.checked_add(1024))
            .context("paint input bytes")?;
        ensure!(
            self.base + crate::pavement_laying::mesh_bytes(&self.mesh) + bytes <= self.available,
            "paint geometry before allocation"
        );
        sports_ground::geometry_width(lines, width)
    }
    fn survey(&mut self,s:&super::StreetPaint)->Result<()> {
        use MaterialFamily::*;
        for (paths,width,family) in [(&s.hatching,0.32,HatchPaint),(&s.bars,0.30,TaperPaint),(&s.lines,0.13,LanePaint),(&s.symbols,0.078,CyclePaint)] {
            self.stats.solid+=paths.len();
            // The hold search visits the original lines of each layer.
            if !paths.is_empty(){
                let geometry=self.geometry(paths,width)?;
                self.layer(geometry,Some((paths,width)),None,family,[239,237,228])?;
            }
        }
        for (polys,colour) in [(&s.red,[178,76,60]),(&s.arrows,[239,237,228])]{
            if polys.is_empty(){continue;}
            let mut corners=0usize;
            for p in polys{
                ensure!(!(self.cancel)()&&!p.is_empty(),"street paint cancellation or empty polygon");
                for ring in p{
                    corners=corners.checked_add(ring.len()).context("street paint vertices")?;
                    ensure!(corners<=131072 && ring.iter().flatten().all(|v|v.is_finite()&&v.abs()<=1e7),"street paint coordinate bound");
                }
            }
            ensure!(self.base+crate::pavement_laying::mesh_bytes(&self.mesh)+corners*128+65536<=self.available,"surveyed street paint allocation");
            self.layer(super::polygons(polys)?,None,None,ArrowPaint,colour)?;
        }
        self.stats.arrows+=s.arrows.len();
        Ok(())
    }
    fn finish(&mut self, out: paint::Output, level: Option<usize>) -> Result<()> {
        self.stats.work = self
            .stats
            .work
            .checked_add(out.work)
            .context("paint source work")?;
        ensure!(self.stats.work <= WORK, "paint source complete work");
        self.stats.phase_bytes = self.stats.phase_bytes.max(self.base + out.peak);
        self.stats.dashed += out.dashed.len();
        self.stats.solid += out.solid.len();
        self.stats.arrows += out.arrows.len();
        for (i, lines) in out.bays.iter().enumerate() {
            self.stats.parking[i] += lines.len();
        }
        for (lines, dash, family, width, color) in [
            (
                &out.dashed,
                Some((3., 6.)),
                MaterialFamily::LanePaint,
                0.13,
                [239, 237, 228],
            ),
            (
                &out.solid,
                None,
                MaterialFamily::LanePaint,
                0.13,
                [239, 237, 228],
            ),
            (
                &out.bays[0],
                None,
                MaterialFamily::ParkingPaint,
                0.12,
                // Residents' blue, bleached by a few summers.
                [58, 98, 152],
            ),
            (
                &out.bays[1],
                Some((1., 1.)),
                MaterialFamily::ParkingPaint,
                0.12,
                [239, 237, 228],
            ),
            (
                &out.bays[2],
                Some((1., 1.)),
                MaterialFamily::ParkingPaint,
                0.12,
                [239, 237, 228],
            ),
            (
                &out.bays[3],
                None,
                MaterialFamily::ParkingPaint,
                0.12,
                [239, 237, 228],
            ),
        ] {
            if lines.is_empty() {
                continue;
            }
            if let Some((on, off)) = dash {
                let (dashes, work, peak) = paint::dash(
                    lines,
                    on,
                    off,
                    WORK - self.stats.work,
                    paint::SCRATCH
                        .checked_sub(out.peak)
                        .context("paint retained source scratch")?,
                    self.cancel,
                )?;
                self.stats.work += work;
                self.stats.phase_bytes = self.stats.phase_bytes.max(self.base + out.peak + peak);
                ensure!(
                    self.base + out.peak + peak <= self.available,
                    "paint dashed temporary before geometry"
                );
                let g = self.geometry(&dashes, width)?;
                self.layer(g, Some((lines, width)), level, family, color)?;
            } else {
                let g = self.geometry(lines, width)?;
                self.layer(g, Some((lines, width)), level, family, color)?;
            }
        }
        if !out.arrows.is_empty() {
            let corners = out
                .arrows
                .iter()
                .flat_map(|p| p.iter())
                .map(Vec::len)
                .sum::<usize>();
            ensure!(
                self.base + crate::pavement_laying::mesh_bytes(&self.mesh) + corners * 128 + 65536
                    <= self.available,
                "arrow polygons before allocation"
            );
            let p = crate::drape::Geometry::polygons(&out.arrows)?;
            self.layer(
                crate::ground_subdivision::Geometry {
                    positions: p.points.into_iter().map(|p| [p[0], 0., -p[1]]).collect(),
                    indices: p.indices,
                    extra: None,
                },
                None,
                level,
                MaterialFamily::ArrowPaint,
                [239, 237, 228],
            )?;
        }
        Ok(())
    }
}
pub(crate) fn prepare(
    world: &World,
    sources: &TileSources,
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<(Mesh, Stats)> {
    ensure!(
        world.tiles.len() == 1 && !cancel(),
        "road paint actual owner/cancel"
    );
    let turns = sources
        .paint_turns
        .as_deref()
        .context("road paint turn source not authenticated")?;
    let t = &world.tiles[0].metadata;
    let points = t.drive.iter().try_fold(
        t.rails.iter().flatten().map(|r| r.pts.len()).sum::<usize>(),
        |s, e| {
            s.checked_add(e.pts.len() + e.levels.as_ref().map_or(0, |l| l.len() * 4) + 8)
                .context("paint source points")
        },
    )?;
    ensure!(points <= 65536, "paint complete source count");
    let base = points
        .checked_mul(512)
        .and_then(|n| n.checked_add(paint::SCRATCH + 65536))
        .context("paint source preallocation")?;
    ensure!(
        base <= available,
        "paint actual source scratch before allocation"
    );
    let mut original = Vec::new();
    original.try_reserve_exact(t.drive.len())?;
    let mut clipped = Vec::new();
    clipped.try_reserve_exact(points)?;
    for e in &t.drive {
        original.push(Edge {
            raw: e,
            pts: e.pts.clone(),
        });
        for span in crate::roads::by_level(e) {
            if !crate::roads::lower_ground(e,span.level) {
                continue;
            }
            for pts in crate::roads::clip_line(&span.pts, t.r#box) {
                ensure!(clipped.len() < points, "paint source clipped count");
                clipped.push(Edge { raw: e, pts });
            }
        }
    }
    let trams = t
        .rails
        .iter()
        .flatten()
        .filter(|r| r.kind == "tram")
        .map(|r| r.pts.clone())
        .collect::<Vec<_>>();
    let source_work = points as u64 * 8;
    ensure!(source_work <= WORK, "paint clipping work");
    let mut b = Builder {
        world,
        available,
        base,
        cancel,
        mesh: Mesh::default(),
        stats: Stats {
            requested: true,
            work: source_work,
            source_bytes: base,
            turn_digest: sources.paint_turns_digest,
            ..Default::default()
        },
    };
    let empty = Vec::new();
    let out = paint::prepare(
        paint::Input {
            surveyed:t.native_paint.is_some(),
            clipped: &clipped,
            original: &original,
            trams: &trams,
            turns,
            mapped: t.areas.get("parking").unwrap_or(&empty),
            sections: &t.sections,
            crossings: &t.crossings,
            box_: t.r#box,
        },
        WORK - b.stats.work,
        cancel,
    )?;
    b.finish(out, None)?;
    if let Some(survey)=&t.native_paint{b.survey(survey)?;}
    let (lines, work) = world.tram_level_lines((WORK - b.stats.work) as usize)?;
    b.stats.work += work as u64;
    for level in 0..t.structures.len() {
        // Existing static_tram/decks owns genuine bridge paint and deck-track classification.
        if t.structures[level].kind != crate::levels::Kind::Tunnel {
            continue;
        }
        let mut edges = Vec::new();
        edges.try_reserve_exact(lines.len())?;
        for l in &lines {
            if l.level == level {
                edges.push(Edge {
                    raw: &t.drive[l.source],
                    pts: l.pts.clone(),
                });
            }
        }
        if edges.is_empty() {
            continue;
        }
        let out = paint::prepare(
            paint::Input {
                surveyed:false,
                clipped: &edges,
                original: &[],
                trams: if t.structures[level].kind == crate::levels::Kind::Tunnel {
                    &[]
                } else {
                    &trams
                },
                turns: &[],
                mapped: &[],
                sections: &[],
                crossings: &[],
                box_: t.r#box,
            },
            WORK - b.stats.work,
            cancel,
        )?;
        b.stats.levels += 1;
        b.finish(out, Some(level))?;
    }
    b.stats.bytes = crate::pavement_laying::mesh_bytes(&b.mesh);
    Ok((b.mesh, b.stats))
}

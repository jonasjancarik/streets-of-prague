//! Read-only actual current tram picture for Source lamps.ts. No new actor,
//! support, light resource or model placement is constructed here.
use super::*;
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct FittedLight {
    /// Genuine three.js world coordinates from the accepted front shell.
    pub lenses: [[f64; 3]; 2],
    pub heading: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct LightPicture {
    pub sequence: u64,
    pub kind: usize,
    pub fitted: Option<FittedLight>,
}
impl Frame {
    fn light_picture(&self, source: &PreparedTrams, id: u64) -> Result<Option<LightPicture>> {
        let Some(front) = self.input.iter().find(|i| {
            i.id == id && i.part == 0 && matches!(i.surface, Surface::Body | Surface::Compact)
        }) else {
            return Ok(None);
        };
        let kind = source
            .metadata
            .kinds
            .get(front.kind)
            .context("tram light actual kind")?;
        if kind.sections.iter().enumerate().any(|(part, _)| {
            !self.input.iter().any(|i| {
                i.id == id
                    && i.kind == front.kind
                    && i.part == part
                    && matches!(i.surface, Surface::Body | Surface::Compact)
            })
        }) {
            return Ok(None);
        }
        let fitted = if front.surface == Surface::Body {
            kind.sections.first().and_then(|s| s.headlamp).map(|p| {
                let m = glam::DMat4::from_cols_array_2d(&front.model);
                FittedLight {
                    lenses: [1., -1.].map(|side| {
                        m.transform_point3(glam::dvec3(p[0], p[1], p[2] * side))
                            .to_array()
                    }),
                    // The accepted producer is Source Euler YZX; projecting its
                    // X axis recovers shell.rotation.y without losing its pitch.
                    heading: (-m.x_axis.z).atan2(m.x_axis.x),
                }
            })
        } else {
            None
        };
        ensure!(
            fitted.is_none_or(
                |f| f.heading.is_finite() && f.lenses.into_iter().flatten().all(f64::is_finite)
            ),
            "finite actual tram optic transform"
        );
        Ok(Some(LightPicture {
            sequence: self.status.sequence,
            kind: front.kind,
            fitted,
        }))
    }
}
impl Renderer {
    pub fn tram_light_picture(
        &self,
        source: &PreparedTrams,
        id: u64,
    ) -> Result<Option<LightPicture>> {
        self.trams_admission(source)?;
        self.tram_service
            .as_ref()
            .unwrap()
            .frame
            .light_picture(source, id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "actual installed canonical tram model/anchor/current-picture CPU check"]
    fn actual_tram_anchor_current_picture_and_compact_fallback() -> Result<()> {
        let path = std::env::var("SOP_TRAM_LIGHT_CACHE")
            .context("set actual canonical tram cache path")?;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let cache = std::fs::read(path)?;
        ensure!(
            cache.len() <= sop_world::models::tram_service::MAX_CACHE_BYTES,
            "bounded actual bank"
        );
        let source = PreparedTrams::decode(
            &cache,
            &std::fs::read(root.join("trams.glb"))?,
            &std::fs::read(root.join("car-drivers.glb"))?,
        )?;
        let mut frame = Frame::new();
        for (kind, k) in source.metadata.kinds.iter().enumerate() {
            let matrix = glam::DMat4::from_translation(glam::dvec3(3., 5., -7.))
                * glam::DMat4::from_rotation_y(0.7)
                * glam::DMat4::from_rotation_z(0.04);
            let mut rows: Vec<_> = k
                .sections
                .iter()
                .enumerate()
                .map(|(part, s)| Instance {
                    id: 7,
                    route: 0,
                    kind,
                    part,
                    draw: s.body,
                    surface: Surface::Body,
                    model: matrix.to_cols_array_2d(),
                    opening: 0.,
                    destination: 0,
                })
                .collect();
            frame.prepare(&source, &rows)?;
            let light = frame
                .light_picture(&source, 7)?
                .context("actual full current tram picture")?;
            assert!(frame.light_picture(&source, 8)?.is_none());
            let anchor = k.sections[0]
                .headlamp
                .context("actual front optical metadata")?;
            let fitted = light.fitted.context("actual fitted optics")?;
            assert!((fitted.heading - 0.7).abs() < 1e-12);
            for (i, side) in [1., -1.].into_iter().enumerate() {
                assert_eq!(
                    fitted.lenses[i],
                    matrix
                        .transform_point3(glam::dvec3(anchor[0], anchor[1], side * anchor[2]))
                        .to_array()
                );
            }
            if rows.len() > 1 {
                frame.prepare(&source, &rows[..1])?;
                assert!(
                    frame.light_picture(&source, 7)?.is_none(),
                    "incomplete actor must not authorize lamps"
                );
            }
            for r in &mut rows {
                r.surface = Surface::Compact;
                r.draw = k.sections[r.part].compact;
            }
            frame.prepare(&source, &rows)?;
            assert!(frame.light_picture(&source, 7)?.unwrap().fitted.is_none());
            frame.prepare(&source, &[])?;
            assert!(frame.light_picture(&source, 7)?.is_none());
            eprintln!(
                "actual {:?} sections={} fittedAnchor={anchor:?}",
                k.name,
                k.sections.len()
            );
        }
        Ok(())
    }
}

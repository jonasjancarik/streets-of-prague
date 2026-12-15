//! Whole resolved Source label artwork through the existing painted material.
//! No font/glyph library, texture, layout/frame contract or runtime font engine.
use super::*;
use crate::AssetSource;
use glam::DVec3;
mod plaque;
mod street;
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    font_sha256: String,
    source_sha256: String,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artwork {
    version: u32,
    role: String,
    text: String,
    source_sha256: String,
    font_sha256: String,
    em: f64,
    bounds: [f64; 4],
    contours: Vec<Vec<[f64; 2]>>,
}
#[derive(Clone, Copy)]
pub struct PaintVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}
pub struct Draw {
    panel_start: usize,
    #[cfg(test)]
    scan_all_cells: bool,
    pub vertices: Vec<PaintVertex>,
    pub texts: Vec<String>,
    pub work: usize,
    pub peak_bytes: usize,
}
/// Native opaque vector paint needs distinct f32 depth planes. Source canvas
/// colors are flat; preserve their order without letting distant map-coordinate
/// rounding collapse consecutive layers onto the same enamel surface.
fn paint_layer_step(at: DVec3, n: DVec3, authored: f64) -> f64 {
    let axis = (0..3)
        .max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
        .unwrap();
    // A one-metre envelope includes every actual panel corner and bowed face.
    let coordinate = (at[axis].abs() + 1.) as f32;
    let ulp = f64::from(coordinate.next_up() - coordinate);
    authored.max(2. * ulp / n[axis].abs())
}
fn color(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| {
        let c = f64::from((hex >> s) & 255) / 255.;
        (if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }) as f32
    })
}
fn in_ring(p: &[[f64; 2]], q: [f64; 2]) -> bool {
    let mut inside = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[j];
        if (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}
impl Artwork {
    async fn fetch(source: &impl AssetSource, role: &str, text: &str) -> Result<Self> {
        let mut key = role.as_bytes().to_vec();
        key.push(0);
        key.extend(text.as_bytes());
        let hash = crate::asset_hash::sha256(&key)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let raw = source
            .read(&format!("native-frontage-art/{hash}.json"))
            .await?;
        ensure!(raw.len() <= 512 * 1024, "whole label artwork byte cap");
        let art: Self = serde_json::from_slice(&raw)?;
        let profile: BTreeMap<String, Profile> = serde_json::from_slice(include_bytes!(
            "../../../../assets/frontage-art-profile-v1.json"
        ))?;
        let expected = profile.get(role).context("Source artwork font role")?;
        ensure!(
            art.version == 1
                && art.role == role
                && art.text == text
                && art.em == 64.
                && art.font_sha256 == expected.font_sha256
                && art.source_sha256 == expected.source_sha256,
            "actual whole-label font/source/text identity"
        );
        ensure!(
            art.bounds.iter().all(|n| n.is_finite())
                && art.bounds[2] > 0.
                && art.bounds[3] > 0.
                && art.contours.len() <= 512
                && art.contours.iter().map(Vec::len).sum::<usize>() <= 16384
                && art
                    .contours
                    .iter()
                    .all(|r| r.len() >= 3 && r.iter().flatten().all(|p| p.is_finite())),
            "actual whole-label contour admission"
        );
        Ok(art)
    }
    fn triangulate(&self) -> Result<Vec<[[f64; 2]; 3]>> {
        let mut out = Vec::new();
        let mut parent = vec![None; self.contours.len()];
        let areas = self
            .contours
            .iter()
            .map(|p| {
                p.iter()
                    .enumerate()
                    .map(|(i, a)| {
                        let b = p[(i + 1) % p.len()];
                        a[0] * b[1] - b[0] * a[1]
                    })
                    .sum::<f64>()
                    .abs()
            })
            .collect::<Vec<_>>();
        for (i, p) in self.contours.iter().enumerate() {
            parent[i] = (0..self.contours.len())
                .filter(|&j| areas[j] > areas[i] && in_ring(&self.contours[j], p[0]))
                .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        }
        for (i, outer) in self.contours.iter().enumerate() {
            let mut depth = 0;
            let mut p = parent[i];
            while let Some(j) = p {
                depth += 1;
                ensure!(depth <= self.contours.len(), "whole label contour cycle");
                p = parent[j];
            }
            if depth % 2 != 0 {
                continue;
            }
            let mut points = outer.clone();
            let mut holes = Vec::new();
            for (j, inner) in self.contours.iter().enumerate() {
                if parent[j] == Some(i) {
                    holes.push(points.len());
                    points.extend_from_slice(inner);
                }
            }
            let flat = points.iter().flatten().copied().collect::<Vec<_>>();
            for t in earcutr::earcut(&flat, &holes, 2)?.as_chunks::<3>().0 {
                ensure!(out.len() < 16384, "actual label triangle bound");
                out.push(t.map(|j| points[j]));
            }
        }
        Ok(out)
    }
}
impl Draw {
    fn push(
        &mut self,
        points: &[[f64; 2]],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        depth: f64,
        paint: u32,
    ) -> Result<()> {
        ensure!(
            self.vertices.len() + points.len() <= 32768,
            "whole label painted vertex cap"
        );
        let color = color(paint);
        for p in points {
            self.vertices.push(PaintVertex {
                position: (at + right * p[0] + DVec3::Y * p[1] + n * depth)
                    .to_array()
                    .map(|n| n as f32),
                normal: n.to_array().map(|n| n as f32),
                color,
            });
        }
        Ok(())
    }
    fn polygon(
        &mut self,
        points: &[[f64; 2]],
        at: DVec3,
        n: DVec3,
        right: DVec3,
        depth: f64,
        paint: u32,
    ) -> Result<()> {
        let flat = points.iter().flatten().copied().collect::<Vec<_>>();
        for tri in earcutr::earcut(&flat, &[], 2)?.as_chunks::<3>().0 {
            let mut p = tri.map(|j| points[j]);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area < 0. {
                p.swap(1, 2);
            }
            self.push(&p, at, n, right, depth, paint)?;
        }
        Ok(())
    }
    fn house_panel(
        &mut self,
        at: DVec3,
        n: DVec3,
        right: DVec3,
        text: &str,
        red: bool,
        art: &Artwork,
    ) -> Result<()> {
        let wide = tables().door_plates[0];
        let tall = 0.17;
        let shape = |inset: f64| {
            let l = (inset / 256. - 0.5) * wide;
            let r = (0.5 - inset / 256.) * wide;
            let bottom = (inset / 174. - 0.5) * tall;
            let mut p = vec![[l, bottom], [r, bottom]];
            if red {
                p.extend([
                    [r, (0.5 - inset / 174.) * tall],
                    [l, (0.5 - inset / 174.) * tall],
                ]);
            } else {
                let end = 30. + inset;
                for i in 0..=16 {
                    let t = i as f64 / 16.;
                    let x = (1. - t).powi(2) * (256. - inset)
                        + 2. * (1. - t) * t * 128.
                        + t * t * inset;
                    let y = (1. - t).powi(2) * end
                        + 2. * (1. - t) * t * (-14. + inset * 1.6)
                        + t * t * end;
                    p.push([(x / 256. - 0.5) * wide, (0.5 - y / 174.) * tall]);
                }
            }
            p
        };
        let layer = paint_layer_step(at, n, 0.0001);
        self.polygon(&shape(2.), at, n, right, 0.009, 0xf1ede4)?;
        self.polygon(
            &shape(13.),
            at,
            n,
            right,
            0.009 + layer,
            if red { 0xb3261e } else { 0x1d3f8c },
        )?;
        let font = if text.chars().count() > 4 { 92. } else { 112. };
        let sx = (wide / 256. * font / 64.).min(wide * (216. / 256.) / art.bounds[2]);
        let sy = tall / 174. * font / 64.;
        let cx = art.bounds[0] + art.bounds[2] * 0.5;
        let cy = art.bounds[1] + art.bounds[3] * 0.5;
        let down = if red { 6. } else { 18. };
        for tri in art.triangulate()? {
            let mut p = tri.map(|p| [(p[0] - cx) * sx, -(p[1] - cy) * sy - down / 174. * tall]);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area < 0. {
                p.swap(1, 2);
            }
            self.push(&p, at, n, right, 0.009 + 2. * layer, 0xf6f3ec)?;
        }
        self.work += art.contours.iter().map(Vec::len).sum::<usize>() * art.contours.len()
            + self.vertices.len();
        self.texts.push(text.to_string());
        Ok(())
    }
}
pub async fn prepare(
    source: &impl AssetSource,
    w: &Wall,
    geometry: &crate::building_stone::CompleteFacade,
    labels: &mut labels::Resolved,
) -> Result<Draw> {
    let mut out = Draw {
        panel_start: 0,
        #[cfg(test)]
        scan_all_cells: false,
        vertices: Vec::new(),
        texts: Vec::new(),
        work: 0,
        peak_bytes: 0,
    };
    ensure!(
        labels.streets.len() <= 4
            && labels.streets.iter().all(|s| s.key.len() <= 256
                && s.name.len() <= 160
                && s.caption.as_ref().is_some_and(|s| s.len() <= 160)),
        "complete street offer metadata envelope"
    );
    let n = DVec3::from_array(w.normal.map(f64::from));
    let right = DVec3::new(n.z, 0., -n.x);
    if !geometry.plaque_mounts().is_empty() {
        let [x, _, z] = w.bounds[0].map(f64::from);
        let seed = (x * 7. + z * 13.).abs().round();
        let outward = DVec3::new(n.x, 0., n.z);
        for (k, mount) in geometry.plaque_mounts().iter().enumerate() {
            let at = DVec3::from_array(mount.map(f64::from));
            out.plaque(at, outward, right, (seed + k as f64) % 2. != 0.)?;
        }
    }
    for house in &labels.houses {
        let at = DVec3::from_array(geometry.door_plates()[house.mount].map(f64::from));
        let both = !house.cp.is_empty() && !house.co.is_empty();
        let [_, low, high] = tables().door_plates;
        let step = (high - low - 0.17) * 0.5;
        for (text, red) in [(&house.cp, true), (&house.co, false)] {
            if text.is_empty() {
                continue;
            }
            let art = Artwork::fetch(source, "house", text).await?;
            let art_bytes = size_of::<Artwork>()
                + art.contours.capacity() * size_of::<Vec<[f64; 2]>>()
                + art
                    .contours
                    .iter()
                    .map(|r| r.capacity() * 16)
                    .sum::<usize>();
            out.house_panel(
                at + DVec3::Y
                    * if both {
                        if red { step } else { -step }
                    } else {
                        0.
                    },
                n,
                right,
                text,
                red,
                &art,
            )?;
            out.peak_bytes = out.peak_bytes.max(
                out.vertices.capacity() * size_of::<PaintVertex>()
                    + art_bytes
                    + 512 * 1024
                    + 16384 * 48,
            );
        }
    }
    for offer in &mut labels.streets {
        let caption = offer
            .caption
            .as_ref()
            .context("actual street caption absent")?;
        let text = offer.name.to_uppercase() + "\n" + &caption.to_uppercase();
        let art = Artwork::fetch(source, "street", &text).await?;
        let at = DVec3::from_array(geometry.plate_mounts()[offer.mount].map(f64::from));
        let start = out.vertices.len();
        out.street_panel(at, n, right, &art)?;
        offer.vertices = out.vertices.len() - start;
        out.texts.push(text);
        let bytes = size_of::<Artwork>()
            + art.contours.capacity() * size_of::<Vec<[f64; 2]>>()
            + art
                .contours
                .iter()
                .map(|r| r.capacity() * 16)
                .sum::<usize>();
        out.peak_bytes = out.peak_bytes.max(
            out.vertices.capacity() * size_of::<PaintVertex>() + bytes + 512 * 1024 + 16384 * 48,
        );
    }
    ensure!(
        out.work <= WORK && out.vertices.len().is_multiple_of(3),
        "whole label work/complete triangles"
    );
    Ok(out)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
#[ignore = "requires SOP_NATIVE_DATA with generated Prague street artwork"]
fn long_prague_street_panel_uses_production_caption_and_complete_mesh() -> Result<()> {
    use std::{future::Future, task::{Context, Poll, Waker}};
    struct Bank(std::path::PathBuf);
    impl AssetSource for Bank {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(path))?)
        }
    }
    let data = Bank(std::env::var("SOP_NATIVE_DATA")?.into());
    let text = "NÁMĚSTÍ PROTIFAŠISTICKÝCH BOJOVNÍKŮ\nUHŘÍNĚVES – PRAHA 10";
    let mut fetch = std::pin::pin!(Artwork::fetch(&data, "street", text));
    let Poll::Ready(art) = fetch.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
        anyhow::bail!("disk read yielded");
    };
    let art = art?;
    assert_eq!(art.contours.iter().map(Vec::len).sum::<usize>(), 3403);
    let mut panel = Draw { panel_start: 0, scan_all_cells: false, vertices: Vec::new(), texts: Vec::new(), work: 0, peak_bytes: 0 };
    panel.street_panel(DVec3::ZERO, DVec3::Z, DVec3::X, &art)?;
    assert!(panel.vertices.len().is_multiple_of(3));
    assert!(panel.vertices.iter().filter(|v| v.color == color(0xfff5e7)).count() > 9000);
    assert!(panel.vertices.iter().all(|v| v.position.iter().chain(&v.normal).all(|x| x.is_finite())));
    let mut reference = Draw {panel_start:0,scan_all_cells:true,vertices:Vec::new(),texts:Vec::new(),work:0,peak_bytes:0};
    reference.street_panel(DVec3::ZERO, DVec3::Z, DVec3::X, &art)?;
    assert_eq!(reference.vertices.len(),panel.vertices.len());
    for (a,b) in reference.vertices.iter().zip(&panel.vertices) {
        assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));
        assert_eq!(a.normal.map(f32::to_bits),b.normal.map(f32::to_bits));
        assert_eq!(a.color.map(f32::to_bits),b.color.map(f32::to_bits));
    }
    assert!(panel.work < reference.work);
    eprintln!("{} street vertices, {} -> {} work",panel.vertices.len(),reference.work,panel.work);
    panel.street_panel(DVec3::X, DVec3::Z, DVec3::X, &art)?;
    assert_eq!(panel.vertices.len(),2 * reference.vertices.len());
    Ok(())
}

//! Native Source poster base. Web Mercator tiles are sampled into the game's
//! local projection on a worker. No network, UI or GPU ownership in this module.
use super::LocalProjection;
use crate::countryside::{
    archive,
    vector::{Point, Tile},
};
use anyhow::{Result, ensure};
use std::f64::consts::PI;
mod paint;
use paint::Canvas;
pub use paint::labels::{Fonts, STACKS};
pub const MAX_TILE: usize = 2 * 1024 * 1024;
const BASE_PIXELS: usize = 4096 * 2160;
pub const MAX_PIXELS: usize = 8192 * 4320;
// A low-DPR UHD view just above an integer zoom can span 17 by 10
// source tiles plus projection skew. Bound the total independently.
pub const MAX_TILES: usize = 256;
const SOURCE_MAX_ZOOM: f64 = 14.;
pub const WORKER_BYTES: usize = 112 * 1024 * 1024;
pub const PAPER: [u8; 4] = [236, 228, 214, 255];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub centre: Point,
    pub size: [u32; 2],
    pub pixels_per_metre: f64,
    pub dpr: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Key(pub u8, pub u32, pub u32);
impl Key {
    fn point(self, [u, v]: Point) -> Point {
        let n = f64::from(1u32 << self.0);
        [
            (f64::from(self.1) + u) * 360. / n - 180.,
            (PI * (1. - 2. * (f64::from(self.2) + v) / n))
                .sinh()
                .atan()
                .to_degrees(),
        ]
    }
}
pub struct Plan {
    pub view: View,
    pub zoom: f64,
    pub tiles: Vec<Key>,
    projection: LocalProjection,
}
impl Plan {
    /// The original worker quote already includes one 4K RGBA canvas.
    /// Additional pixels and concurrent encoded replies are prepaid.
    pub fn worker_bytes(&self, extra_requests: usize) -> usize {
        let [w, h] = self.view.size;
        let pixels = (w as usize).saturating_mul(h as usize).min(MAX_PIXELS);
        WORKER_BYTES + pixels.saturating_sub(BASE_PIXELS)*4
            + extra_requests.min(2) * (MAX_TILE + 128*1024)
    }

    pub fn new(projection: &LocalProjection, view: View) -> Result<Self> {
        let [w, h] = view.size;
        ensure!(
            w > 0
                && h > 0
                && w <= 8192
                && h <= 8192
                && (w * h) as usize <= MAX_PIXELS
                && (0.5..=2.).contains(&view.dpr)
                && view.pixels_per_metre.is_finite()
                && view.pixels_per_metre > 0.,
            "poster viewport"
        );
        let ll = |x: f64, y: f64| {
            projection.to_lon_lat(
                view.centre[0] + x / view.pixels_per_metre,
                view.centre[1] - y / view.pixels_per_metre,
            )
        };
        let [lon, lat] = ll(0., 0.)?;
        let zoom =
            (view.pixels_per_metre / view.dpr * 40_075_016.685_578_49 * lat.to_radians().cos()
                / 512.)
                .log2();
        ensure!((0. ..=26.).contains(&zoom), "poster zoom");
        let z = zoom.floor().min(SOURCE_MAX_ZOOM) as u8;
        let n = 1u32 << z;
        let xyz = |[lon, lat]: Point| -> Result<[u32; 2]> {
            ensure!(
                lat.abs() < 85.05113 && lon.abs() <= 180.,
                "poster outside web Mercator"
            );
            let index = |v: f64| ((v * f64::from(n)).floor() as u32).min(n - 1);
            Ok([
                index((lon + 180.) / 360.),
                index((1. - lat.to_radians().tan().asinh() / PI) * 0.5),
            ])
        };
        let centre = xyz([lon, lat])?;
        let (mut lo, mut hi) = (centre, centre);
        for x in [-0.5, 0., 0.5] {
            for y in [-0.5, 0., 0.5] {
                let corner = xyz(ll(f64::from(w) * x, f64::from(h) * y)?)?;
                for i in 0..2 {
                    lo[i] = lo[i].min(corner[i]);
                    hi[i] = hi[i].max(corner[i]);
                }
            }
        }
        let count = (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1);
        ensure!(count as usize <= MAX_TILES, "poster tile count {count}");
        let mut tiles = Vec::with_capacity(count as usize);
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                tiles.push(Key(z, x, y));
            }
        }
        tiles.sort_by_key(|k| k.1.abs_diff(centre[0]) + k.2.abs_diff(centre[1]));
        Ok(Self {
            view,
            zoom,
            tiles,
            projection: projection.clone(),
        })
    }
    fn pixel(&self, key: Key, uv: Point) -> Result<Point> {
        let [lon, lat] = key.point(uv);
        let [x, y] = self.projection.to_local(lon, lat)?;
        let v = self.view;
        Ok([
            f64::from(v.size[0]) * 0.5 + (x - v.centre[0]) * v.pixels_per_metre,
            f64::from(v.size[1]) * 0.5 - (y - v.centre[1]) * v.pixels_per_metre,
        ])
    }
}
#[derive(Default)]
pub struct Names {
    streets: Vec<(Box<str>, std::sync::Arc<[Point]>)>,
    label_path_bytes: usize,
    places: Vec<(Box<str>, Point)>,
    bytes: usize,
}
impl Names {
    fn add_street(&mut self, name: &str, line: &[Point]) -> Result<()> {
        let charge = name.len() + std::mem::size_of_val(line) + 2 * size_of::<usize>();
        ensure!(
            self.streets.len() < 32768 && self.bytes + charge <= 8 * 1024 * 1024,
            "poster hit geometry budget"
        );
        self.streets.push((name.into(), line.into()));
        self.bytes += charge;
        Ok(())
    }
    pub fn streets(&self) -> impl Iterator<Item = (&str, &[Point])> {
        self.streets
            .iter()
            .map(|(name, line)| (name.as_ref(), line.as_ref()))
    }
    pub fn places(&self) -> impl Iterator<Item = (&str, Point)> {
        self.places.iter().map(|(name, at)| (name.as_ref(), *at))
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
            + self.streets.capacity() * std::mem::size_of::<(Box<str>, std::sync::Arc<[Point]>)>()
            + self.places.capacity() * std::mem::size_of::<(Box<str>, Point)>()
            + self.places.iter().map(|(n, _)| n.len()).sum::<usize>()
    }
}
pub struct Sheet {
    pub names: Names,
    pub view: View,
    pub rgba: Vec<u8>,
    pub features: usize,
    pub labels: usize,
    pub tiles: usize,
}
pub struct Builder {
    plan: Plan,
    canvas: Canvas,
    next: usize,
    candidates: Vec<paint::labels::Candidate>,
    names: Names,
}
impl Builder {
    pub fn new(plan: Plan) -> Self {
        let canvas = Canvas::new(plan.view.size);
        Self {
            plan,
            canvas,
            next: 0,
            candidates: Vec::new(),
            names: Names::default(),
        }
    }
    pub fn add(&mut self, key: Key, bytes: &[u8]) -> Result<()> {
        ensure!(
            self.plan.tiles.get(self.next) == Some(&key),
            "poster tile ownership"
        );
        ensure!(bytes.len() <= MAX_TILE, "poster payload limit");
        let raw;
        let data = if bytes.starts_with(&[31, 139]) {
            raw = archive::gunzip_limited(bytes, MAX_TILE + 262144)?;
            &raw[..]
        } else {
            bytes
        };
        let tile = Tile::decode(data)?;
        self.canvas.paint(&self.plan, key, &tile)?;
        paint::labels::collect(
            &mut self.candidates,
            &mut self.names,
            &self.plan,
            key,
            &tile,
        )?;
        self.next += 1;
        Ok(())
    }
    pub fn font_pages(&self) -> Result<Vec<(usize, usize)>> {
        paint::labels::needed(&self.candidates)
    }
    pub fn finish(mut self, fonts: &Fonts) -> Result<Sheet> {
        ensure!(self.next == self.plan.tiles.len(), "incomplete poster");
        let labels = paint::labels::draw(
            &mut self.canvas,
            &mut self.candidates,
            &mut self.names,
            fonts,
            self.plan.view.dpr,
            self.plan.zoom,
        )?;
        Ok(Sheet {
            names: self.names,
            labels,
            view: self.plan.view,
            rgba: self.canvas.rgba,
            features: self.canvas.features,
            tiles: self.next,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let projection = LocalProjection::new([14.2, 49.9, 14.7, 50.2]).unwrap();
        let k = Key(14, 8847, 5551);
        let [lon, lat] = k.point([0.5, 0.5]);
        let centre = projection.to_local(lon, lat).unwrap();
        Plan::new(
            &projection,
            View {
                centre,
                size: [768, 768],
                pixels_per_metre: 0.55,
                dpr: 1.,
            },
        )
        .unwrap()
    }
    #[test]
    fn large_poster_quotes_pixels_and_parallel_transport_before_allocation() {
        let projection = LocalProjection::new([14.2, 49.9, 14.7, 50.2]).unwrap();
        let mut view = plan().view;
        view.size = [7680,4320];
        view.pixels_per_metre = 0.335;
        let p = Plan::new(&projection,view).unwrap();
        assert!(p.tiles.len()>64);
        assert_eq!(p.worker_bytes(0), WORKER_BYTES+4*(7680*4320-BASE_PIXELS));
        assert!(p.worker_bytes(2)>=p.worker_bytes(0)+2*MAX_TILE);
        view.size = [8192,4321];
        assert!(Plan::new(&projection,view).is_err());
    }
    #[test]
    fn exact_prague_tile_and_stale_or_truncated_inputs() {
        let p = plan();
        assert_eq!(p.tiles, [Key(14, 8847, 5551)]);
        let mut b = Builder::new(p);
        assert!(b.add(Key(14, 8847, 5550), &[]).is_err());
        assert!(b.add(Key(14, 8847, 5551), &[26, 127]).is_err());
        assert!(b.finish(&Fonts::default()).is_err());
    }
    #[test]
    #[ignore = "actual OpenFreeMap tile from Source endpoint"]
    fn real_poster() {
        let p = plan();
        let k = p.tiles[0];
        let mut b = Builder::new(p);
        let bytes = std::fs::read(std::env::var("SOP_TEST_POSTER_TILE").unwrap()).unwrap();
        b.add(k, &bytes).unwrap();
        let pages = b.font_pages().unwrap();
        eprintln!("Source glyph pages {pages:?}");
        let mut fonts = Fonts::default();
        let base = std::env::var("SOP_TEST_POSTER_TILE")
            .unwrap()
            .replace("14-8847-5551.pbf", "");
        // Use the production request list, including punctuation and
        // symbols outside the first two pages. Every page remains required.
        for &(face, page) in &pages {
            let stack = STACKS[face].to_lowercase();
            let bytes = std::fs::read(format!("{base}{stack}-{page}.pbf")).unwrap();
            fonts.decode(face, page, &bytes).unwrap();
        }
        assert!(pages.iter().all(|&(f, p)| fonts.loaded(f, p)));
        eprintln!("Preloaded font charge {}", fonts.retained_bytes());
        let sheet = b.finish(&fonts).unwrap();
        eprintln!("Source labels {}", sheet.labels);
        assert!(sheet.labels > 10);
        assert!(sheet.names.streets().any(|(s, _)| s == "Lidická"));
        assert!(sheet.names.places().any(|(s, _)| s == "Smíchov"));
        let painted = sheet.rgba.chunks_exact(4).filter(|c| *c != PAPER).count();
        eprintln!(
            "Source tile {k:?} features {} painted {painted}",
            sheet.features
        );
        assert!(sheet.features > 100 && painted > 10000);
        if let Ok(path) = std::env::var("SOP_TEST_POSTER_OUTPUT") {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, &sheet.rgba))
                .unwrap();
        }
    }
}

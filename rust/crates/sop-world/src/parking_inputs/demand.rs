//! Source parkingDemand.ts. Original ordered 3x3 building inputs are supplied
//! by the authenticated parking neighborhood, before landmark masking.
use super::Building;
use crate::source_math::hypot2;
use anyhow::{Result, ensure};
use std::{collections::BTreeSet, mem::size_of};
#[derive(Clone, Copy)]
enum Use {
    Flats,
    Terrace,
    Houses,
    Work,
}
#[derive(Clone, Copy)]
struct Entry {
    cell: [i64; 2],
    point: [f64; 2],
    floor: f64,
    use_of: Use,
    reach: f64,
}
pub struct Demand {
    entries: Vec<Entry>,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Floors {
    pub flats: f64,
    pub terrace: f64,
    pub houses: f64,
    pub work: f64,
}
fn use_of(kind: &str, h: f64) -> Option<Use> {
    if matches!(
        kind,
        "garage"
            | "garages"
            | "shed"
            | "roof"
            | "barn"
            | "farm_auxiliary"
            | "greenhouse"
            | "kiosk"
            | "carport"
            | "service"
            | "houseboat"
            | "ruins"
            | "bridge"
            | "pavilion"
            | "church"
            | "chapel"
            | "cathedral"
            | "toilets"
    ) {
        return None;
    }
    if matches!(kind, "apartments" | "dormitory") {
        return Some(Use::Flats);
    }
    if matches!(
        kind,
        "office"
            | "commercial"
            | "retail"
            | "supermarket"
            | "industrial"
            | "warehouse"
            | "civic"
            | "school"
            | "kindergarten"
            | "hospital"
            | "university"
            | "college"
            | "government"
            | "public"
            | "hotel"
            | "sports_centre"
            | "sports_hall"
            | "stadium"
            | "laboratory"
            | "transportation"
            | "train_station"
            | "hangar"
    ) {
        return Some(Use::Work);
    }
    let house = matches!(
        kind,
        "house"
            | "detached"
            | "semidetached_house"
            | "bungalow"
            | "terrace"
            | "cabin"
            | "allotment_house"
            | "farm"
            | "hut"
    );
    if house && h < 10. {
        return Some(Use::Houses);
    }
    Some(if matches!(kind, "residential" | "yes") || house {
        if h >= 12. {
            Use::Flats
        } else if h >= 9. {
            Use::Terrace
        } else {
            Use::Houses
        }
    } else if h < 9. {
        Use::Houses
    } else {
        Use::Terrace
    })
}
impl Demand {
    /// `available` is the caller's held cold permit. The original source rings
    /// and text are borrowed; only compact occupancy entries escape preparation.
    pub fn prepare<'a>(
        buildings: impl Iterator<Item = &'a Building> + Clone,
        available: usize,
    ) -> Result<Self> {
        let count = buildings.clone().count();
        let bound = count
            .checked_mul(2 * size_of::<Entry>() + 128)
            .and_then(|n| n.checked_add(size_of::<Self>()))
            .ok_or_else(|| anyhow::anyhow!("parking demand preparation overflow"))?;
        ensure!(bound <= available, "parking prepaid demand index");
        let mut entries = Vec::new();
        entries.try_reserve_exact(count)?;
        let mut seen = BTreeSet::new();
        for b in buildings {
            ensure!(
                [b.h, b.minh].into_iter().all(f64::is_finite),
                "parking demand finite source height"
            );
            if let Some(id) = b.id.as_deref().filter(|s| !s.is_empty())
                && !seen.insert(id)
            {
                continue;
            }
            let Some(use_of) = use_of(&b.kind, b.h) else {
                continue;
            };
            let ring = b
                .rings
                .first()
                .ok_or_else(|| anyhow::anyhow!("parking demand source ring absent"))?;
            ensure!(
                !ring.is_empty()
                    && ring
                        .iter()
                        .flatten()
                        .all(|n| n.is_finite() && n.abs() <= 1e6),
                "parking demand source ring"
            );
            let (mut a, mut cx, mut cy) = (0., 0., 0.);
            let mut j = ring.len() - 1;
            for (i, p) in ring.iter().enumerate() {
                let q = ring[j];
                let cross = q[0] * p[1] - p[0] * q[1];
                a += cross;
                cx += (q[0] + p[0]) * cross;
                cy += (q[1] + p[1]) * cross;
                j = i;
            }
            let area = a.abs() / 2.;
            if area < 1e-6 {
                continue;
            }
            let point = [cx / (3. * a), cy / (3. * a)];
            entries.push(Entry {
                cell: point.map(|v| (v / 50.).floor() as i64),
                point,
                floor: area * (b.h / 3.).round().max(1.),
                use_of,
                reach: area.sqrt() / 2.,
            });
        }
        // Same Source i-then-j cell queries; stable within-cell addition order.
        entries.sort_by_key(|e| e.cell);
        let result = Self { entries };
        ensure!(
            result.retained_bytes() <= available,
            "parking actual demand capacity"
        );
        Ok(result)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.entries.capacity() * size_of::<Entry>()
    }
    pub fn floors(&self, point: [f64; 2]) -> Result<Floors> {
        ensure!(
            point.into_iter().all(|v| v.is_finite() && v.abs() <= 1e6),
            "parking actual demand query"
        );
        let lo = point.map(|v| ((v - 100.) / 50.).floor() as i64);
        let hi = point.map(|v| ((v + 100.) / 50.).floor() as i64);
        let mut out = Floors::default();
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                let start = self.entries.partition_point(|e| e.cell < [i, j]);
                for e in self.entries[start..]
                    .iter()
                    .take_while(|e| e.cell == [i, j])
                {
                    if hypot2(e.point[0] - point[0], e.point[1] - point[1]) < 60. + e.reach {
                        *match e.use_of {
                            Use::Flats => &mut out.flats,
                            Use::Terrace => &mut out.terrace,
                            Use::Houses => &mut out.houses,
                            Use::Work => &mut out.work,
                        } += e.floor;
                    }
                }
            }
        }
        Ok(out)
    }
}
pub fn occupancy(f: Floors, night: bool, lot: bool) -> f64 {
    let total = f.flats + f.terrace + f.houses + f.work;
    if total <= 0. {
        return if lot { 0.08 } else { 0. };
    }
    let rate = (f.flats * 0.88
        + f.terrace * 0.65
        + f.houses * 0.3
        + f.work * if night { 0.3 } else { 0.7 })
        / total;
    let occupied = rate * (total / 13000.).powf(0.3).min(1.15);
    (if lot {
        (occupied * 1.35).max(0.08)
    } else {
        occupied
    })
    .min(1.)
}

//! Actual map-wide signals.json. Successful empty data differs from unavailable
//! or rejected data. Native installation must check the actual map-index owner.
use crate::{MapIndex, asset_hash::sha256};
use anyhow::{Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
use sop_core::{
    network::GraphBudget,
    signals::{CarSignal, Catalogue, Definitions, Junction, Limits, WalkHead, WalkSignal},
};
use std::{fmt, mem::size_of, sync::Arc};
const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 16384;
const MAX_VALUES: usize = 5 * 65536;
const MAX_PREP: usize = 32 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    junctions: Vec<[f64; 3]>,
    #[serde(deserialize_with = "entries")]
    edges: Vec<(String, Numbers)>,
    #[serde(default, deserialize_with = "entries")]
    walk: Vec<(String, Numbers)>,
    // Source uses these depths only when drawing road paint. The car
    // stop in edges already includes each box, including mapped shifts.
    #[serde(default, rename = "boxes", deserialize_with = "box_depths")]
    _boxes: (),
}
fn box_depths<'de, D: Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    struct Depths;
    impl<'de> Visitor<'de> for Depths {
        type Value = ();
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("cycle box depth by street edge")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            let mut count = 0;
            while let Some((id, depth)) = a.next_entry::<String, f64>()? {
                count += 1;
                if count > MAX_ENTRIES || id.is_empty() || id.len() > 256 || !depth.is_finite() || depth <= 0. {
                    return Err(serde::de::Error::custom("invalid signal cycle box"));
                }
            }
            Ok(())
        }
    }
    d.deserialize_map(Depths)
}
struct Numbers(Vec<f64>);
impl<'de> Deserialize<'de> for Numbers {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Numbers;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("bounded finite source signal row")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Numbers, A::Error> {
                let mut out = Vec::new();
                while let Some(n) = a.next_element::<f64>()? {
                    if out.len() >= MAX_VALUES || !n.is_finite() {
                        return Err(serde::de::Error::custom("signal row count/number"));
                    }
                    out.push(n);
                }
                Ok(Numbers(out))
            }
        }
        d.deserialize_seq(V)
    }
}
fn entries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, Numbers)>, D::Error> {
    struct V;
    impl<'de> Visitor<'de> for V {
        type Value = Vec<(String, Numbers)>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("bounded source signal edge object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some(key) = a.next_key::<String>()? {
                if out.len() >= MAX_ENTRIES || key.is_empty() || key.len() > 256 {
                    return Err(serde::de::Error::custom("signal edge count/text"));
                }
                out.push((key, a.next_value()?));
            }
            Ok(out)
        }
    }
    d.deserialize_map(V)
}
fn preflight(bytes: &[u8]) -> Result<usize> {
    ensure!(bytes.len() <= MAX_JSON, "signal JSON byte cap");
    let (mut text, mut escaped, mut depth, mut containers, mut string_bytes) =
        (false, false, 0usize, 0usize, 0usize);
    for &b in bytes {
        if text {
            string_bytes += 1;
            ensure!(string_bytes <= 1024, "signal string token cap");
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                text = false;
            }
        } else if b == b'"' {
            text = true;
            string_bytes = 0;
        } else if b == b'[' || b == b'{' {
            depth += 1;
            containers += 1;
            ensure!(
                depth <= 16 && containers <= 65536,
                "signal JSON structure cap"
            );
        } else if b == b']' || b == b'}' {
            depth = depth.saturating_sub(1);
        }
    }
    let overlap = bytes
        .len()
        .checked_mul(16)
        .and_then(|b| b.checked_add(containers.checked_mul(128)?))
        .ok_or_else(|| anyhow::anyhow!("signal preparation overflow"))?;
    // Prove raw/parse overlap plus the maximum admitted typed table fits BEFORE
    // decoding either. The final getter reports the smaller actual table charge.
    ensure!(
        overlap
            .checked_add(Limits::default().bytes)
            .is_some_and(|n| n <= MAX_PREP),
        "signal JSON logical preparation cap"
    );
    Ok(overlap)
}
fn index(n: f64) -> Result<usize> {
    ensure!(
        n >= 0. && n.fract() == 0. && n <= u32::MAX as f64,
        "signal integer index"
    );
    Ok(n as usize)
}
fn phase(n: f64) -> Result<u8> {
    ensure!(n == 0. || n == 1., "signal phase");
    Ok(n as u8)
}
pub struct Source {
    index: Arc<MapIndex>,
    budget: GraphBudget,
    catalogue: Catalogue,
    hash: [u8; 32],
    preparation: usize,
}
impl Source {
    /// Existing raw/parse/maximum typed-output overlap, certified before any
    /// decoder allocation. The retained Catalogue has its own Graph allocation.
    pub fn preparation_bound(bytes:&[u8])->Result<usize>{
        preflight(bytes)?.checked_add(Limits::default().bytes).ok_or_else(||anyhow::anyhow!("signal preparation bound overflow"))
    }
    pub fn decode(index_owner: Arc<MapIndex>, bytes: &[u8], budget: &GraphBudget) -> Result<Self> {
        let bound=Self::preparation_bound(bytes)?;
        let overlap=bound.checked_sub(Limits::default().bytes).ok_or_else(||anyhow::anyhow!("signal preparation bound changed"))?;
        let raw: Raw = serde_json::from_slice(bytes)?;
        ensure!(raw.junctions.len() <= 4096, "signal junction count");
        let mut d = Definitions::default();
        d.junctions.try_reserve_exact(raw.junctions.len())?;
        for [g0, g1, offset] in raw.junctions {
            d.junctions.push(Junction {
                green: [g0, g1],
                offset,
            });
        }
        d.cars.try_reserve_exact(raw.edges.len())?;
        for (edge, Numbers(v)) in raw.edges {
            ensure!(
                v.len() >= 3 && (v.len() - 3) % 2 == 0,
                "car signal source row shape"
            );
            let mut poles = Vec::new();
            poles.try_reserve_exact((v.len() - 3) / 2)?;
            for p in v[3..].as_chunks::<2>().0 {
                poles.push(*p);
            }
            d.cars.push(CarSignal {
                edge,
                stop: v[0],
                junction: index(v[1])?,
                phase: phase(v[2])?,
                poles,
            });
        }
        d.walks.try_reserve_exact(raw.walk.len())?;
        for (edge, Numbers(v)) in raw.walk {
            ensure!(v.len() % 5 == 0, "walk signal source row shape");
            let mut heads = Vec::new();
            heads.try_reserve_exact(v.len() / 5)?;
            for &[j, p, x, y, degrees] in v.as_chunks::<5>().0 {
                heads.push(WalkHead {
                    junction: index(j)?,
                    phase: phase(p)?,
                    point: [x, y],
                    heading: degrees * std::f64::consts::PI / 180. + std::f64::consts::PI,
                });
            }
            d.walks.push(WalkSignal { edge, heads });
        }
        let catalogue = Catalogue::prepare(budget, d, Limits::default())?;
        let preparation = overlap
            .checked_add(catalogue.retained_bytes())
            .ok_or_else(|| anyhow::anyhow!("signal preparation overflow"))?;
        ensure!(preparation <= bound && bound <= MAX_PREP, "signal decode/output prepaid overlap cap");
        Ok(Self {
            index: index_owner,
            budget: budget.clone(),
            catalogue,
            hash: sha256(bytes),
            preparation,
        })
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        Arc::ptr_eq(&self.index, index)
    }
    pub fn uses_budget(&self, budget: &GraphBudget) -> bool {
        self.budget.same_owner(budget)
    }
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Own bytes only. The already-retained map index is not charged twice.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Catalogue>() + self.catalogue.retained_bytes()
    }
    /// Conservative logical raw/parse/typed-output overlap, not process RSS.
    pub fn preparation_bytes(&self) -> usize {
        self.preparation
    }
}

#[cfg(test)]
mod cycle_boxes {
    use super::Raw;
    #[test]
    fn stop_is_already_shifted_in_the_survey() {
        let map = r#"{"junctions":[[17,20,3]],"edges":{"a":[9,0,1]},"boxes":{"a":4}}"#;
        let raw: Raw = serde_json::from_str(map).unwrap();
        assert_eq!(raw.edges[0].1.0, [9.,0.,1.]);
        assert!(serde_json::from_str::<Raw>(&map.replace(":4}",":-4}")).is_err());
        assert!(serde_json::from_str::<Raw>(&map.replace("boxes","unknown")).is_err());
    }
}

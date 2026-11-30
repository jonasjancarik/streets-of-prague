//! Actual source Object.keys order, retained before roads enter a sorted lookup.
//! This receipt certifies names/order only, not effective geometry or world readiness.
use crate::bounded::Polygon;
use anyhow::{Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{self, IgnoredAny, MapAccess, Visitor},
};
use std::{collections::BTreeMap, fmt};
const MAX_KEYS: usize = 128;
const MAX_MEMBERS: usize = 4096;
const MAX_KEY_BYTES: usize = 128;
const MAX_JSON_BYTES: usize = 64 * 1024 * 1024;
#[derive(Debug)]
pub struct RoadOrder {
    keys: Vec<String>,
}
fn array_index(key: &str) -> Option<u32> {
    let n = key.parse::<u32>().ok()?;
    (n != u32::MAX && n.to_string() == key).then_some(n)
}
impl<'de> Deserialize<'de> for RoadOrder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct Keys;
        impl<'de> Visitor<'de> for Keys {
            type Value = RoadOrder;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("source road object")
            }
            fn visit_map<M: MapAccess<'de>>(
                self,
                mut map: M,
            ) -> std::result::Result<Self::Value, M::Error> {
                let mut keys = Vec::<String>::new();
                let mut members = 0;
                while let Some(key) = map.next_key::<String>()? {
                    members += 1;
                    if members > MAX_MEMBERS || key.len() > MAX_KEY_BYTES {
                        return Err(de::Error::custom("source road key budget"));
                    }
                    // JSON.parse replaces a duplicate property's value without
                    // moving its first insertion position. Geometry is ignored
                    // here; the typed map reader owns the final values.
                    if !keys.contains(&key) {
                        if keys.len() == MAX_KEYS {
                            return Err(de::Error::custom("source road class budget"));
                        }
                        keys.try_reserve(1).map_err(de::Error::custom)?;
                        keys.push(key);
                    }
                    map.next_value::<IgnoredAny>()?;
                }
                // Stable ordering: canonical array indices first, then ordinary
                // string keys in insertion order. 2^32-1 is not an array index.
                keys.sort_by_key(|key| array_index(key).map_or((1, 0), |n| (0, n)));
                Ok(RoadOrder { keys })
            }
        }
        deserializer.deserialize_map(Keys)
    }
}
impl RoadOrder {
    /// Plain original/effective worker JSON. Decompression and encoded/decoded
    /// byte ownership belong to the caller; never reserialize a sorted map here.
    pub fn decode_json(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_JSON_BYTES,
            "source road-order JSON byte budget"
        );
        #[derive(Deserialize)]
        struct Envelope {
            roads: RoadOrder,
        }
        Ok(serde_json::from_slice::<Envelope>(bytes)?.roads)
    }
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &str> {
        self.keys.iter().map(String::as_str)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.keys.capacity() * std::mem::size_of::<String>()
            + self.keys.iter().map(String::capacity).sum::<usize>()
    }
    /// Lookup geometry may be stored in a BTreeMap, but iteration uses source
    /// names. Any changed/missing class requires a fresh effective-input receipt.
    pub fn ordered<'a>(
        &'a self,
        roads: &'a BTreeMap<String, Vec<Polygon>>,
    ) -> Result<impl ExactSizeIterator<Item = (&'a str, &'a [Polygon])> + 'a> {
        ensure!(
            self.keys.len() == roads.len() && self.keys.iter().all(|k| roads.contains_key(k)),
            "source road order does not match effective geometry classes"
        );
        Ok(self
            .keys
            .iter()
            .map(move |k| (k.as_str(), roads[k].as_slice())))
    }
}

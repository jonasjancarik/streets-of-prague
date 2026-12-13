//! Source-compatible save validation with lossless raw payloads and host-independent slots.
pub mod graphics;
mod json;
pub mod live;
pub mod damage;
pub mod four_wheel;
pub mod constructor;
pub mod cycle;
mod lossless;
pub use lossless::{
    Check, DecodeError, DecodeLimits, GeographicPosition, RawObject, SaveData, SavePatch, check,
    decode, decode_with_limits, encode, upgrade,
};
#[cfg(not(target_arch = "wasm32"))]
mod native;
pub mod preferences;
pub mod radio_preferences;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{FileStorage, MAX_STORED_BYTES, export_new_file};
pub const VERSION: u32 = 2;
const HAND_PREFIX: &str = "save:hand:";

/// Browser-shaped synchronous key/value boundary. Native files and browser
/// localStorage implement this separately; read failures never delete a slot.
pub trait Storage {
    type Error;
    fn length(&self) -> Result<usize, Self::Error>;
    fn key(&self, index: usize) -> Result<Option<String>, Self::Error>;
    fn get_item(&self, key: &str) -> Result<Option<String>, Self::Error>;
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), Self::Error>;
    fn remove_item(&mut self, key: &str) -> Result<(), Self::Error>;
}
pub fn key(slot: &str) -> String {
    format!("save:{slot}")
}
pub fn new_slot(at_millis: u64) -> String {
    format!("hand:{at_millis}")
}
pub fn read_save(store: &impl Storage, slot: &str, area: &str) -> Option<SaveData> {
    let raw = store.get_item(&key(slot)).ok().flatten()?;
    if raw.is_empty() {
        return None;
    }
    match check(&raw, area) {
        Check::Ok(data) => Some(data),
        _ => None,
    }
}
pub fn unreadable(store: &impl Storage, slot: &str, area: &str) -> bool {
    store
        .get_item(&key(slot))
        .ok()
        .flatten()
        .is_some_and(|raw| matches!(check(&raw, area), Check::Unreadable))
}
pub fn write_save(store: &mut impl Storage, slot: &str, data: &SaveData) -> bool {
    encode(data).is_ok_and(|raw| store.set_item(&key(slot), &raw).is_ok())
}
pub fn clear_save(store: &mut impl Storage, slot: &str) -> bool {
    store.remove_item(&key(slot)).is_ok()
}
#[derive(Clone, Debug, PartialEq)]
pub struct ListedSave {
    pub slot: String,
    pub data: Option<SaveData>,
}
pub fn list_saves(store: &impl Storage, area: &str) -> Vec<ListedSave> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let Ok(length) = store.length() else {
            break;
        };
        if i >= length {
            break;
        }
        let Ok(k) = store.key(i) else {
            break;
        };
        i += 1;
        let Some(k) = k.filter(|k| k.starts_with(HAND_PREFIX)) else {
            continue;
        };
        let Ok(raw) = store.get_item(&k) else {
            break;
        };
        match check(raw.as_deref().unwrap_or(""), area) {
            Check::OtherArea => {}
            Check::Ok(data) => out.push(ListedSave {
                slot: k["save:".len()..].into(),
                data: Some(data),
            }),
            Check::Unreadable => out.push(ListedSave {
                slot: k["save:".len()..].into(),
                data: None,
            }),
        }
    }
    out.sort_by(|a, b| {
        b.data
            .as_ref()
            .map_or(0., SaveData::at)
            .total_cmp(&a.data.as_ref().map_or(0., SaveData::at))
    });
    out
}

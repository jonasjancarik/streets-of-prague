//! Actual source saved-car fields, separate from transient Physics/roll state.
use anyhow::{Context, Result, ensure};
use serde::de::{IgnoredAny, SeqAccess, Visitor};
use serde_json::{json, value::RawValue};
use super::{RawObject, SaveData, SavePatch};
use sop_core::damage::{Blow, CAPACITY, DentState};

fn first(raw: &RawValue) -> Result<Vec<Box<RawValue>>> {
    struct First;
    impl<'de> Visitor<'de> for First {
        type Value = Vec<Box<RawValue>>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("source blows array")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::with_capacity(CAPACITY);
            for _ in 0..CAPACITY {
                let Some(value) = seq.next_element::<Box<RawValue>>()? else {
                    return Ok(out);
                };
                out.push(value);
            }
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            Ok(out)
        }
    }
    let mut de = serde_json::Deserializer::from_str(raw.get());
    let out = serde::Deserializer::deserialize_seq(&mut de, First)?;
    de.end()?;
    Ok(out)
}
fn optional_number(object: &RawObject, key: &str, default: f64) -> Result<f64> {
    match object.get(key) {
        None => Ok(default),
        Some(v) if v.get() == "null" => Ok(default),
        Some(v) => number(v, key),
    }
}
fn number(raw: &RawValue, name: &str) -> Result<f64> {
    let value: f64 = serde_json::from_str(raw.get())
        .with_context(|| format!("saved blow {name} is not numeric"))?;
    ensure!(value.is_finite(), "saved blow {name} is not finite");
    Ok(value)
}
fn flag(raw: Option<&RawValue>) -> Result<bool> {
    match raw.map(RawValue::get) {
        None | Some("null" | "false") => Ok(false),
        Some("true") => Ok(true),
        _ => anyhow::bail!("saved blow flag is unsupported"),
    }
}
fn normalized(raw: &RawValue) -> Result<Blow> {
    let object = RawObject::parse(raw)?;
    let required = |key| {
        number(
            object
                .get(key)
                .with_context(|| format!("saved blow {key} is absent"))?,
            key,
        )
    };
    let dx = required("dx")?;
    let landed = flag(object.get("landed"))?;
    let most = if landed {
        0.4
    } else {
        0.3 + (0.4 - 0.3) * dx * dx
    };
    Ok(Blow {
        x: required("x")?,
        y: optional_number(&object, "y", 0.5)?,
        z: required("z")?,
        dx,
        dy: optional_number(&object, "dy", 0.)?,
        dz: required("dz")?,
        depth: 0_f64.max(most.min(required("depth")?)),
        r: required("r")?,
        landed,
    })
}
/// Worker preparation: source first8, y/dy nullish defaults and depth clamp.
/// Unsupported geometry/armour never mutates a game or original document.
pub fn read(data: &SaveData) -> Result<DentState> {
    let raw = data.field_raw(&["car"])?.context("saved car is absent")?;
    let car = RawObject::parse(&raw)?;
    let ram = flag(car.get("ram"))?;
    ensure!(
        !ram||data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v=="police")),
        "saved ram geometry is not prepared; original retained"
    );
    let broken = optional_number(&car, "broken", 0.)?;
    ensure!(
        broken.fract() == 0. && (0. ..=15.).contains(&broken),
        "saved broken lamp mask is unsupported; original retained"
    );
    let blows = car.get("blows").filter(|v| v.get() != "null");
    let prepared = blows
        .map(|raw| {
            first(raw)?
                .iter()
                .map(|r| normalized(r))
                .collect::<Result<Vec<_>>>()
        })
        .transpose()?;
    let mut state = DentState::from_saved(prepared.as_deref(), broken as u8, ram).map_err(|e| {
        anyhow::anyhow!("saved dent geometry is unsupported: {e:?}; original retained")
    })?;
    // main.ts restores blows first (even an empty array), otherwise
    // Car.uncrush replays the old six levels through the ordinary dent path.
    if blows.is_none() && let Some(raw) = car.get("crush") {
        let levels: [f64; 6] = serde_json::from_str(raw.get()).context("saved crush levels")?;
        let key: String = serde_json::from_str(car.get("type").context("saved crush type")?.get())?;
        if !matches!(key.as_str(), "bike" | "moto") {
            let [length,width] = sop_core::vehicle::saved_body_dimensions(&key)
                .context("saved crush body dimensions unavailable")?;
            let (l,w) = (length / 2.,width / 2.);
            let points = [(l,w*0.6),(l,-w*0.6),(-l,w*0.6),(-l,-w*0.6),(0.,w),(0.,-w)];
            for (level,(along,left)) in levels.into_iter().zip(points) {
                if level > 0. {
                    state.dent(length,width,along,left,level.min(3.),None)
                        .map_err(|e|anyhow::anyhow!("saved crush geometry: {e:?}"))?;
                }
            }
        }
    }
    Ok(state)
}
/// Same-car source blow objects have stable slots: source deepens an existing
/// object (nearest at cap8), and appends only below cap. Keep its opaque fields
/// through those exact mutations. New-car capture provides fresh objects.
pub fn patch(data: SaveData, state: &DentState) -> Result<SaveData> {
    let raw = data
        .field_raw(&["car"])?
        .context("captured car is absent")?;
    let car = RawObject::parse(&raw)?;
    let old = car
        .get("blows")
        .filter(|v| v.get() != "null")
        .map(first)
        .transpose()?
        .unwrap_or_default();
    let mut output = Vec::with_capacity(state.blows().len());
    for (i, blow) in state.blows().iter().enumerate() {
        let fresh = RawValue::from_string("{}".into())?;
        let object = RawObject::parse(old.get(i).map_or(&*fresh, |v| &**v))?;
        let old_landed = flag(object.get("landed"))?;
        let mut fields = Vec::with_capacity(9);
        for (key, value) in [
            ("x", blow.x),
            ("y", blow.y),
            ("z", blow.z),
            ("dx", blow.dx),
            ("dy", blow.dy),
            ("dz", blow.dz),
            ("depth", blow.depth),
            ("r", blow.r),
        ] {
            fields.push(SavePatch::set(&[key], json!(value)));
        }
        if old_landed != blow.landed {
            fields.push(SavePatch::set(&["landed"], json!(blow.landed)));
        }
        output.push(object.patched(fields)?);
    }
    Ok(data.patched([
        SavePatch::set(&["car", "broken"], json!(state.broken())),
        SavePatch::from_raw(&["car", "blows"], &serde_json::to_string(&output)?),
        SavePatch::set(&["car", "ram"], json!(state.ram())),
    ])?)
}

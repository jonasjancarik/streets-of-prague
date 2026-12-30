//! One cold Native adapter over the actual shared Source car shader. Portable
//! shader builders and their GL300 path remain unchanged.
use anyhow::{Context, Result, ensure};
use std::borrow::Cow;
pub(crate) const WGSL: &str = include_str!("probe.wgsl");
const LAMPS: &str = concat!(
    include_str!("../street_lamps/gloss.wgsl"),
    "\n",
    include_str!("lamps.wgsl")
);
const NO_LAMPS: &str =
    "fn probe_lamps(r:vec3<f32>,world:vec3<f32>,spread:f32)->vec3<f32>{return vec3(0.);}\n";
const SOURCE_LIMIT: usize = crate::shadow_quality::SHADER_CPU_BYTES;
#[derive(Clone, Copy)]
struct Edit {
    at: usize,
    end: usize,
    text: &'static str,
}
pub(crate) const CPU_BYTES: usize = SOURCE_LIMIT
    + WGSL.len()
    + LAMPS.len()
    + 256
    + 16 * std::mem::size_of::<Option<Edit>>()
    + std::mem::size_of::<String>();
pub(crate) fn installed<'a>(source: Cow<'a, str>) -> Result<Cow<'a, str>> {
    const COAT: &str =
        "fn car_coat(c:vec3<f32>,n:vec3<f32>,v:vec3<f32>,lamp:vec3<f32>,area:f32)->vec3<f32>{";
    if !source.contains(COAT) {
        return Ok(source);
    }
    ensure!(
        !source.contains("BEGIN_NATIVE_CAR_PROBE") && source.len() <= SOURCE_LIMIT,
        "Native car probe cold shader envelope/owner"
    );
    let mut edits: [Option<Edit>; 16] = [None; 16];
    let mut len = 0;
    let mut push = |at, end, text| -> Result<()> {
        ensure!(
            len < edits.len(),
            "bounded genuine Source car probe edit census"
        );
        edits[len] = Some(Edit { at, end, text });
        len += 1;
        Ok(())
    };
    let mut calls = 0;
    for (at, _) in source.match_indices("car_coat(") {
        if source[..at].ends_with("fn ") {
            continue;
        }
        ensure!(calls < 8, "bounded genuine Source car coat call census");
        calls += 1;
        let end = call_end(&source, at + "car_coat".len())?;
        let call = &source[at..=end];
        let world = if call.ends_with("f32(in.car_area))") || call.ends_with("f32(in.car_area%16u))") {
            ",in.world"
        } else if call.ends_with("f32(i.car_area))") || call.ends_with("f32(i.area))") {
            ",i.world"
        } else {
            anyhow::bail!("Source car probe call world-position contract moved: {call}")
        };
        push(end, end, world)?;
    }
    // Tram and funicular panes use carStreet directly, without carCoat.
    const RAIL: &str = "car_street_soft(reflect(-v,n),1.,0.)";
    if let Some(at) = source.find(RAIL) {
        ensure!(calls == 0 && source.matches(RAIL).count() == 1, "rail glass probe consumer");
        let end = at + RAIL.len() - 1;
        push(end, end, ",i.world")?;
        calls += 1;
    }
    // The painted parts of a tram mirror the street through one softer lookup.
    const COACH: &str = "car_street_soft(reflect(-v,n),1.,soft)";
    if let Some(at) = source.find(COACH) {
        ensure!(source.matches(COACH).count() == 1, "tram paint probe consumer");
        let end = at + COACH.len() - 1;
        push(end, end, ",at")?;
    }
    ensure!(
        calls > 0,
        "Source car probe has no actual material consumer"
    );
    let at = source
        .find("car_street_soft(reflect(-v,n),area,")
        .context("Source coat street lookup moved")?;
    let end = call_end(&source, at + "car_street_soft".len())?;
    push(end, end, ",world")?;
    for (old, new) in [
        (
            COAT,
            "fn car_coat(c:vec3<f32>,n:vec3<f32>,v:vec3<f32>,lamp:vec3<f32>,area:f32,world:vec3<f32>)->vec3<f32>{",
        ),
        (
            "fn car_street_soft(r:vec3<f32>,area:f32,soft:f32)->vec3<f32>{",
            "fn car_street_soft(r:vec3<f32>,area:f32,soft:f32,world:vec3<f32>)->vec3<f32>{",
        ),
        (
            "let c=select(made,strip,car_environment.control.x>.5);",
            "let c0=select(made,strip,car_environment.control.x>.5);let c=source_car_probe(c0,r,world);",
        ),
    ] {
        ensure!(
            source.matches(old).count() == 1,
            "Native Source probe shader contract moved: {old}"
        );
        let at = source.find(old).unwrap();
        push(at, at + old.len(), new)?;
    }
    const SKY_ACTIVE:&str="fn source_coach_probe_active()->bool{return false;}";
    if let Some(at)=source.find(SKY_ACTIVE){push(at,at+SKY_ACTIVE.len(),"fn source_coach_probe_active()->bool{return car_probe.at.w>=.5;}")?;}
    edits[..len].sort_unstable_by_key(|e| e.as_ref().unwrap().at);
    // The lean car profiles do not bind the close-shadow atlas. Keep their
    // projection and coat roughness without importing any new resources.
    let lamps = if source.contains("var lamp_close:texture_depth_2d;") {
        LAMPS
    } else {
        NO_LAMPS
    };
    let bytes = edits[..len]
        .iter()
        .fold(source.len() + WGSL.len() + lamps.len(), |bytes, e| {
            let e = e.unwrap();
            bytes + e.text.len() - (e.end - e.at)
        });
    ensure!(
        bytes <= SOURCE_LIMIT + WGSL.len() + LAMPS.len() + 256,
        "Source probe output shader envelope"
    );
    let mut out = String::new();
    out.try_reserve_exact(bytes)?;
    ensure!(out.capacity() == bytes, "Source probe exact shader storage");
    let mut from = 0;
    for edit in edits[..len].iter().flatten() {
        ensure!(edit.at >= from, "Source probe overlapping shader edits");
        out.push_str(&source[from..edit.at]);
        out.push_str(edit.text);
        from = edit.end;
    }
    out.push_str(&source[from..]);
    out.push_str(lamps);
    out.push_str(WGSL);
    debug_assert_eq!(out.len(), bytes);
    Ok(Cow::Owned(out))
}
fn call_end(source: &str, open: usize) -> Result<usize> {
    ensure!(
        source.as_bytes().get(open) == Some(&b'('),
        "Source probe call opening"
    );
    let mut depth = 0u32;
    for (i, b) in source.bytes().enumerate().skip(open) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => {}
        }
    }
    anyhow::bail!("Source probe unterminated material call")
}

//! Identity of the paint actually decoded by the fallback hatch renderer.
use anyhow::{Context, Result, ensure};

/// Source THREE.Color.getHexString conversion of the shared authored Paint and
/// DoorPaint linear factors. This qualifies only the fallback hatch/no variant;
/// it does not infer an imported model, recolour geometry or admit formed paint.
pub fn fallback_hatch_paint(bytes: &[u8]) -> Result<String> {
    let doc = super::decoder::load(bytes)?;
    let nodes: Vec<_> = doc.nodes().collect();
    let mut parents = vec![None; nodes.len()];
    for n in &nodes {
        for child in n.children() {
            ensure!(parents[child.index()].is_none(), "multiple hatch parents");
            parents[child.index()] = Some(n.index());
        }
    }
    let selected = |i: usize| -> Result<bool> {
        let mut at = Some(i);
        for _ in 0..=nodes.len() {
            let Some(i) = at else { return Ok(false) };
            if matches!(nodes[i].name(), Some("hatch" | "hatch_street_trim")) {
                return Ok(true);
            }
            at = parents[i];
        }
        anyhow::bail!("cyclic hatch hierarchy")
    };
    let mut paint = None;
    let mut found_body = false;
    let mut found_door = false;
    for node in &nodes {
        if !selected(node.index())? {
            continue;
        }
        let Some(mesh) = node.mesh() else { continue };
        for primitive in mesh.primitives() {
            let material = primitive.material();
            match material.name() {
                Some("Paint") => found_body = true,
                Some("DoorPaint") => found_door = true,
                _ => continue,
            }
            let c = material.pbr_metallic_roughness().base_color_factor();
            ensure!(
                c.iter().all(|n| n.is_finite()) && c[3] == 1.,
                "invalid hatch paint"
            );
            ensure!(paint.is_none_or(|p| p == c), "hatch has inconsistent paint");
            paint = Some(c);
        }
    }
    ensure!(found_body && found_door, "fallback hatch paint not present");
    let c = paint.context("fallback hatch paint")?;
    let channel = |v: f32| -> u32 {
        let v = f64::from(v);
        let s = if v < 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(0.41666) - 0.055
        };
        (s.clamp(0., 1.) * 255.).round() as u32
    };
    Ok(format!(
        "#{:02x}{:02x}{:02x}",
        channel(c[0]),
        channel(c[1]),
        channel(c[2])
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn shipped_fallback_paint_matches_actual_three_get_hex_string() {
        // GLTFLoader selected hatch materials: nine Paint/DoorPaint primitives;
        // all actual THREE.Color.getHexString results are a03f3f.
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let bytes=std::fs::read(public.join("cars.glb")).expect("actual public/cars.glb fixture");
        assert_eq!(super::fallback_hatch_paint(&bytes).unwrap(), "#a03f3f");
    }
}

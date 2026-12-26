use super::*;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

fn print(font: &FontRef<'_>, name: &str, word: i64, trade: &str, closes: f64) -> Vec<u8> {
    let hash = name.encode_utf16().fold(word as u32, |h, c| {
        h.wrapping_mul(31).wrapping_add(c as u32)
    });
    let palette = match trade {
        "SMĚNÁRNA" => 2,
        "LÉKÁRNA" => 6,
        "BAR" | "PIVNICE" if hash % 2 == 0 => 4,
        _ => [0, 1, 3, 5][hash as usize % 4],
    };
    let (board, ink, glow, back) = match palette {
        6 => ([0, 132, 61], [255, 255, 255], 240, 128),
        0 => ([31, 58, 43], [217, 191, 122], 128, 0),
        1 => ([79, 26, 31], [239, 230, 207], 128, 0),
        2 => ([255, 210, 0], [17, 17, 17], 240, 128),
        3 => ([11, 78, 162], [255, 255, 255], 240, 128),
        4 => ([20, 20, 20], [255, 62, 165], 255, 0),
        _ => ([27, 38, 64], [255, 255, 255], 204, 0),
    };
    let mut pixels = vec![255u8; 512 * 128 * 4];
    let (day, night) = pixels.split_at_mut(512 * 64 * 4);
    for p in day.chunks_exact_mut(4) {
        p[..3].copy_from_slice(&board);
    }
    for p in night.chunks_exact_mut(4) {
        p[..3].fill(back);
    }
    // The left gutter stores closing time in five-byte-value increments per hour.
    let hour = if closes >= 0. {
        closes
    } else {
        match trade {
            "BAR" => 26.,
            "PIVNICE" => 25.,
            "RESTAURACE" | "BISTRO" | "SMĚNÁRNA" => 23.,
            "KAVÁRNA" | "ZMRZLINA" => 21.,
            "LÉKÁRNA" => 19.,
            _ => 18.5,
        }
    };
    for y in 0..64 {
        for x in 0..4 {
            let i = (y * 512 + x) * 4;
            day[i..i + 3].copy_from_slice(&[(hour * 5.).round() as u8, 0, 0]);
        }
    }
    let text = name.to_uppercase();
    let base = font.as_scaled(52.);
    let width = text
        .chars()
        .map(|c| base.h_advance(font.glyph_id(c)))
        .sum::<f32>();
    let scale = PxScale {
        x: 52. * (464. / width.max(1.)).min(1.),
        y: 52.,
    };
    let font = font.as_scaled(scale);
    let mut x = (512. - width * scale.x / 52.) * 0.5;
    for c in text.chars() {
        let id = font.glyph_id(c);
        let g = id.with_scale_and_position(
            scale,
            point(x, 32. + (font.ascent() + font.descent()) * 0.5),
        );
        x += font.h_advance(id);
        if let Some(outline) = font.outline_glyph(g) {
            let b = outline.px_bounds();
            outline.draw(|u, v, a| {
                let (x, y) = (b.min.x as i32 + u as i32, b.min.y as i32 + v as i32);
                if !(8..504).contains(&x) || !(2..62).contains(&y) {
                    return;
                }
                let i = (y * 512 + x) as usize * 4;
                for k in 0..3 {
                    day[i + k] = (day[i + k] as f32 * (1. - a) + ink[k] as f32 * a).round() as u8;
                    night[i + k] = (night[i + k] as f32 * (1. - a) + glow as f32 * a).round() as u8;
                }
            });
        }
    }
    // Halve the two 64-row panels in place down to a single row each.
    let mut start = 0;
    for level in 0..6 {
        let (w, h) = (512 >> level, 128 >> level);
        let next = pixels.len();
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                for c in 0..4 {
                    let p = start + 4 * (y * w + x) + c;
                    let sum = [0, 4, w * 4, w * 4 + 4]
                        .iter()
                        .map(|&d| pixels[p + d] as u16)
                        .sum::<u16>();
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        start = next;
    }
    pixels
}
pub fn run(path: &Path) -> Result<()> {
    let data: V = read(path)?;
    let table: V = serde_json::from_str(include_str!("../../../assets/close-facade-data-v1.json"))?;
    let dir = path
        .parent()
        .context("shop directory")?
        .join("native-frontage-art");
    fs::create_dir_all(&dir)?;
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)?;
    let mut seen = HashSet::new();
    for (i, row) in data["shops"]
        .as_array()
        .context("shops")?
        .iter()
        .enumerate()
    {
        let Some(name) = row[5]
            .as_u64()
            .and_then(|n| data["names"][n as usize].as_str())
        else {
            continue;
        };
        let Some(trade) = row[4]
            .as_u64()
            .and_then(|n| data["trades"][n as usize].as_str())
        else {
            continue;
        };
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let word = table["trades"][trade][1].as_i64().unwrap_or(-1);
        let closes = row[6].as_f64().unwrap_or(-1.);
        if name.is_empty() || !seen.insert((name.clone(), word, closes.to_bits())) {
            continue;
        }
        let pixels = print(
            &font,
            &name,
            word,
            table["words"]
                .get(word as usize)
                .and_then(V::as_str)
                .unwrap_or_default(),
            closes,
        );
        ensure!(pixels.len() == 349504, "shop mip layout");
        let mut z = ZlibEncoder::new(
            sop_world::asset_hash::sha256(&pixels).to_vec(),
            Compression::fast(),
        );
        z.write_all(&pixels)?;
        write(&dir.join(format!("{}.bin", i + 1)), &z.finish()?)?;
    }
    Ok(())
}
#[test]
fn czech_label_has_ink_and_closing_time() {
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).unwrap();
    let p = print(&font, "Lékárna U Tří růží", 2, "", 25.);
    assert_eq!(p.len(), 349504);
    assert_eq!(p[(32 * 512 + 1) * 4], 125);
    assert!(
        p[512 * 64 * 4..512 * 128 * 4]
            .chunks_exact(4)
            .any(|x| x[0] > 150)
    );
}

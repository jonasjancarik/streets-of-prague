//! Local, explicit diagnostic capsule. No HTTP, browser Origin or save codec.
use anyhow::{Result, ensure};
use std::io::Write;
pub const MAX_EDGE: u32 = 1280;
pub const MAX_PIXELS: usize = 16 * 1024 * 1024;
pub const MAX_PNG: usize = 8 * 1024 * 1024;
pub const MAX_CAPSULE: usize = 12 * 1024 * 1024;
pub const PAGE: &str = "https://play.streetsofprague.com/?menu&native-feedback";
#[derive(Default)]
pub struct State {
    pub exported: bool,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
}
/// Same framebuffer, reduced only for the diagnostic attachment. No camera,
/// actor, render pass or Source clock is created or changed by this encoder.
pub fn picture(pixels: &[u8], width: u32, height: u32, out: &mut Vec<u8>) -> Result<()> {
    ensure!(
        width > 0
            && height > 0
            && (width as usize)
                .checked_mul(height as usize)
                .filter(|n| *n <= MAX_PIXELS)
                .and_then(|n| n.checked_mul(4))
                == Some(pixels.len()),
        "Native feedback actual RGBA extent"
    );
    let scale = f64::from(MAX_EDGE) / f64::from(width.max(height));
    let scale = scale.min(1.);
    let w = (f64::from(width) * scale).floor().max(1.) as u32;
    let h = (f64::from(height) * scale).floor().max(1.) as u32;
    let mut reduced = Vec::new();
    reduced.try_reserve_exact(w as usize * h as usize * 4)?;
    for y in 0..h {
        for x in 0..w {
            let sx = u64::from(x) * u64::from(width) / u64::from(w);
            let sy = u64::from(y) * u64::from(height) / u64::from(h);
            let i = (sy as usize * width as usize + sx as usize) * 4;
            reduced.extend_from_slice(&pixels[i..i + 4]);
        }
    }
    struct Bounded<'a>(&'a mut Vec<u8>);
    impl Write for Bounded<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > MAX_PNG.saturating_sub(self.0.len()) {
                return Err(std::io::Error::other("Native feedback PNG bound"));
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    out.clear();
    out.try_reserve_exact(MAX_PNG)?;
    let mut encoder = png::Encoder::new(Bounded(out), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&reduced)?;
    writer.finish()?;
    Ok(())
}
// Match src/nativeFeedback.ts before creating the destination file. Map
// metadata can contain controls even when the JSON itself is well formed.
fn report_text(text: &str) -> bool {
    text.encode_utf16().take(4001).count() <= 4000
        && !text.bytes().any(|b| matches!(b, 0..=8 | 11..=12 | 14..=31))
}
fn report_picture(png: &[u8]) -> bool {
    if !(33..=MAX_PNG).contains(&png.len())
        || !png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        || png[24..29] != [8, 6, 0, 0, 0]
    {
        return false;
    }
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    (1..=MAX_EDGE).contains(&width) && (1..=MAX_EDGE).contains(&height)
}
pub fn capsule(context: &str, scenario: &str, png: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        context.starts_with("Streets of Prague Native")
            && report_text(context)
            && report_text(scenario),
        "Native feedback explicit diagnostic text bound"
    );
    ensure!(report_picture(png), "Native feedback actual PNG");
    let mut screenshot = String::new();
    screenshot.try_reserve_exact(22 + png.len().div_ceil(3) * 4)?;
    screenshot.push_str("data:image/png;base64,");
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for c in png.chunks(3) {
        let a = c[0];
        let b = c.get(1).copied().unwrap_or(0);
        let d = c.get(2).copied().unwrap_or(0);
        for n in [
            B[(a >> 2) as usize],
            B[(((a & 3) << 4) | (b >> 4)) as usize],
            if c.len() > 1 {
                B[(((b & 15) << 2) | (d >> 6)) as usize]
            } else {
                b'='
            },
            if c.len() > 2 {
                B[(d & 63) as usize]
            } else {
                b'='
            },
        ] {
            screenshot.push(char::from(n));
        }
    }
    let bytes = serde_json::to_vec(
        &serde_json::json!({"format":"sop-native-feedback/1","context":context,"scenario":scenario,"screenshot":screenshot}),
    )?;
    ensure!(bytes.len() <= MAX_CAPSULE, "Native feedback capsule bound");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_report_respects_import_text_and_picture_limits() {
        let context = "Streets of Prague Native\nPraha";
        let mut png = Vec::new();
        picture(&[0, 0, 0, 255], 1, 1, &mut png).unwrap();
        assert!(capsule(context, &"😀".repeat(2000), &png).is_ok());
        assert!(capsule(context, &"😀".repeat(2001), &png).is_err());
        for ch in '\0'..='\u{1f}' {
            let allowed = matches!(ch, '\t' | '\r' | '\n');
            assert_eq!(capsule(context, &ch.to_string(), &png).is_ok(), allowed);
            assert_eq!(capsule(&format!("{context}{ch}"), "", &png).is_ok(), allowed);
        }
        for offset in [16, 20] {
            for value in [0, MAX_EDGE + 1, u32::MAX] {
                let mut changed = png.clone();
                changed[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
                assert!(capsule(context, "", &changed).is_err());
            }
        }
        for offset in (0..16).chain(24..29) {
            let mut changed = png.clone();
            changed[offset] ^= 1;
            assert!(capsule(context, "", &changed).is_err());
        }
        assert!(capsule(context, "", &png[..32]).is_err());
    }
    #[test]
    fn actual_hd_pixels_reduce_to_importable_rgba_png_and_native_only_capsule() {
        let pixels = [231, 32, 17, 255].repeat(1920 * 1080);
        let mut png = Vec::new();
        picture(&pixels, 1920, 1080, &mut png).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(&png))
            .read_info()
            .unwrap();
        assert_eq!((reader.info().width, reader.info().height), (1280, 720));
        assert_eq!(reader.info().color_type, png::ColorType::Rgba);
        let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut decoded).unwrap();
        assert_eq!(info.buffer_size(), 1280 * 720 * 4);
        assert_eq!(&decoded[..4], &pixels[..4]);
        let bytes = capsule(
            "Streets of Prague Native fixture",
            "Native scene diagnostic: current camera",
            &png,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 4);
        assert_eq!(value["format"], "sop-native-feedback/1");
        assert!(
            value["screenshot"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,iVBORw0KGgo")
        );
        assert!(capsule("browser scene", "wrong origin", &png).is_err());
        assert!(
            capsule(
                &format!("Streets of Prague Native{}", "😀".repeat(2001)),
                "",
                &png
            )
            .is_err()
        );
        assert!(picture(&[], u32::MAX, u32::MAX, &mut Vec::new()).is_err());
        assert_eq!(PAGE, sop_app::credits::Destination::Feedback.url());
    }
}

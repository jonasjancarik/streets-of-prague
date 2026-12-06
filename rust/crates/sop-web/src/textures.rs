//! Source savedHalf is a page/module-start constant, never a live preference.
use sop_render::texture_resolution::ImageQuality;
use std::sync::OnceLock;
pub(super) const PAGE_CPU_BYTES: usize = std::mem::size_of::<OnceLock<ImageQuality>>();
static PAGE_QUALITY: OnceLock<ImageQuality> = OnceLock::new();
pub(super) fn at_start(source: bool) -> ImageQuality {
    // Base has no Source Cache/image policy owner; it stays actual Full and
    // must not freeze/overwrite the later proper Source game's page policy.
    if !source {
        return ImageQuality::Full;
    }
    *PAGE_QUALITY.get_or_init(|| {
        let store = crate::host::WebStorage(
            web_sys::window().and_then(|w| w.local_storage().ok().flatten()),
        );
        ImageQuality::from_half(
            sop_app::persistence::graphics::GraphicsPrefs::load(&store).textures_at_start(),
        )
    })
}
pub(super) fn captured() -> Option<ImageQuality> {
    PAGE_QUALITY.get().copied()
}

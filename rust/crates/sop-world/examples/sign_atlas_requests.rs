//! Build-time local-reference requests from real immutable committed packets.
//! No game, renderer, native font readiness or runtime JavaScript invocation.
#[path = "../tests/support/atlas_packet.rs"]
mod atlas_packet;
use sop_world::sign_placement::geometry::{
    NeverCancel,
    atlas::{AtlasLimits, AtlasRequest, PROFILE_BYTES},
};
fn main() {
    let directory =
        std::path::PathBuf::from(std::env::args().nth(1).expect("explicit output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut f = atlas_packet::Fixture::new();
    let base = f.packet("?noparkingsigns");
    let grown = f.packet("");
    for (name, p) in [("base", &base), ("grown", &grown)] {
        let request = AtlasRequest::prepare(p, AtlasLimits::default(), &NeverCancel)
            .unwrap()
            .unwrap();
        std::fs::write(directory.join(format!("{name}.req")), request.descriptor()).unwrap();
        println!(
            "{name}: {} descriptor bytes, {} names, {:?}",
            request.descriptor().len(),
            p.data().traffic_atlas().unwrap().names().len(),
            request.profile().scope()
        );
    }
    std::fs::write(directory.join("local-profile.json.gz"), PROFILE_BYTES).unwrap();
    drop(base);
    drop(grown);
    f.release();
}

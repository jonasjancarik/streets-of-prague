//! Write the optional static shop textures beside a packaged native game.
use anyhow::{Context, Result, ensure};
use sop_render::native_display::ShopTextures;
use std::{fs::File, io::Write, path::PathBuf};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(args.next().context("expected the native game directory")?);
    ensure!(
        dir.is_dir() && args.next().is_none(),
        "expected one existing directory"
    );
    let path = dir.join(ShopTextures::FILE);
    let bytes = ShopTextures::bake()?;
    File::create_new(&path)
        .with_context(|| format!("create {}", path.display()))?
        .write_all(&bytes)?;
    println!("Wrote {} bytes to {}", bytes.len(), path.display());
    Ok(())
}

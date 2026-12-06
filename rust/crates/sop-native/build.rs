//! Stamp the source actually being compiled; no runtime checkout inference.
use std::{env, path::Path, process::Command};
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).ok())
        .flatten()
        .map(|s| s.trim().to_owned())
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}
fn main() {
    let root = std::path::PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // Changes to the actual compiled crates also invalidate an old dirty stamp.
    for path in [
        "src",
        "build.rs",
        "Cargo.toml",
        "../sop-core/src",
        "../sop-app/src",
        "../sop-world/src",
        "../sop-physics/src",
        "../sop-render/src",
        "../../assets",
        "../../vendor/naga",
        "../../../src",
        "../../Cargo.lock",
        "../../Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    for key in ["HEAD", "index"] {
        if let Some(path) = git(&root, &["rev-parse", "--git-path", key]) {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
    }
    if let Some(path) = git(&root, &["rev-parse", "--git-common-dir"]) {
        println!(
            "cargo:rerun-if-changed={}",
            root.join(path).join("refs").display()
        );
    }
    let native = env::var("CARGO_PKG_VERSION").unwrap();
    let stamp = git(&root, &["describe", "--tags", "--always", "--dirty"])
        .zip(git(&root, &["rev-parse", "HEAD"]))
        .zip(git(
            &root,
            &["status", "--porcelain", "--untracked-files=no"],
        ))
        .filter(|((game, commit), _)| {
            token(game) && commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())
        });
    let (game, commit, dirty) = if let Some(((game, commit), status)) = stamp {
        (
            format!("\"{game}\""),
            format!("\"{}\"", commit.to_ascii_lowercase()),
            if status.is_empty() { "false" } else { "true" },
        )
    } else {
        ("null".into(), "null".into(), "null")
    };
    let json = format!(
        "{{\"format\":\"sop-native-build/1\",\"product\":\"Streets of Prague Native\",\"native\":\"{native}\",\"game\":{game},\"commit\":{commit},\"dirty\":{dirty}}}"
    );
    println!("cargo:rustc-env=SOP_NATIVE_BUILD_JSON={json}");
    println!(
        "cargo:rustc-env=SOP_NATIVE_BUILD_GAME={}",
        game.trim_matches('"')
    );
    println!(
        "cargo:rustc-env=SOP_NATIVE_BUILD_COMMIT={}",
        commit.trim_matches('"')
    );
    println!("cargo:rustc-env=SOP_NATIVE_BUILD_DIRTY={dirty}");
    println!(
        "cargo:rustc-env=SOP_NATIVE_VERSION_TEXT={native} (game {}; source {}; dirty {dirty})",
        game.trim_matches('"'),
        commit.trim_matches('"')
    );
}

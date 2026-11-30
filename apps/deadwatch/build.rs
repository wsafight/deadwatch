use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn sources(root: &Path, output: &mut Vec<PathBuf>, extensions: &[&str]) {
    for entry in fs::read_dir(root).expect("source directory") {
        let path = entry.expect("source entry").path();
        if path.is_dir() {
            sources(&path, output, extensions);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| extensions.contains(&ext))
        {
            output.push(path);
        }
    }
}
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let workspace = root.join("../..");
    let mut paths = vec![
        workspace.join("Cargo.lock"),
        workspace.join("Cargo.toml"),
        root.join("Cargo.toml"),
        root.join("build.rs"),
    ];
    let mut source_roots = vec![root.join("src")];
    for name in [
        "survivors_core",
        "survivors_gameplay",
        "survivors_presentation",
        "survivors_ui",
        "survivors_tools",
    ] {
        let package = workspace.join("crates").join(name);
        paths.push(package.join("Cargo.toml"));
        source_roots.push(package.join("src"));
    }
    for dir in source_roots {
        println!("cargo:rerun-if-changed={}", dir.display());
        sources(&dir, &mut paths, &["rs"]);
    }
    paths.sort();
    let mut hash = blake3::Hasher::new();
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        hash.update(&fs::read(path).expect("replay fingerprint input"));
    }
    hash.update(env::var("PROFILE").unwrap().as_bytes());
    hash.update(env::var("TARGET").unwrap().as_bytes());
    let mut features: Vec<_> = env::vars()
        .filter(|(name, _)| name.starts_with("CARGO_FEATURE_"))
        .collect();
    features.sort();
    for (name, value) in features {
        hash.update(name.as_bytes());
        hash.update(value.as_bytes());
    }
    println!(
        "cargo:rustc-env=REPLAY_BUILD_ID={}",
        hash.finalize().to_hex()
    );
    println!(
        "cargo:rustc-env=CAPTURE_PROFILE={}",
        env::var("PROFILE").unwrap()
    );
    let assets = root.join("assets/models");
    println!("cargo:rerun-if-changed={}", assets.display());
    let mut files = Vec::new();
    sources(&assets, &mut files, &["glb", "png", "jpg"]);
    files.sort();
    let mut content = blake3::Hasher::new();
    for path in files {
        content.update(&fs::read(path).expect("asset fingerprint input"));
    }
    println!(
        "cargo:rustc-env=CAPTURE_ASSET_ID={}",
        content.finalize().to_hex()
    );
}

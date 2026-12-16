use sha2::{Digest, Sha256};
use std::{env, fs, io::Read, path::PathBuf, time::Duration};

const VERSION: &str = "2026.12.0";

// Digests of the release assets, including the archive on macOS.
// https://github.com/cloudflare/cloudflared/releases/tag/2026.12.0
fn asset(os: &str, arch: &str) -> (&'static str, &'static str) {
    match (os, arch) {
        ("windows", "x86_64") => (
            "windows-amd64.exe",
            "d0e5ea55d46d0d28e5b55029f5a960b08751594634eb75e43652aeeb0082bcba",
        ),
        ("linux", "x86_64") => (
            "linux-amd64",
            "55a73f40dfac9bee4a3bde83d8e8ff9364ba35816c4921adca949dc4fb9ba3ef",
        ),
        ("linux", "aarch64") => (
            "linux-arm64",
            "113022beb797eb4bb1fa4a32f451aac7ea013dbfad1a55ee22b59c424bf2d373",
        ),
        ("macos", "x86_64") => (
            "darwin-amd64.tgz",
            "09d1bf18ac1659e14d008e4111be2e312b0227173ace39f96219c8e1fa3bf5a7",
        ),
        ("macos", "aarch64") => (
            "darwin-arm64.tgz",
            "898c3fbb9660b56c1badc03e9cb978e9c503c206dc9ce611126da681de726d60",
        ),
        _ => panic!("Unsupported cloudflared target: {os}/{arch}"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let (name, digest) = asset(
        &env::var("CARGO_CFG_TARGET_OS")?,
        &env::var("CARGO_CFG_TARGET_ARCH")?,
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let cache = out.join(format!("cloudflared-{VERSION}-{name}"));
    let bytes = match fs::read(&cache) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let url = format!("https://github.com/cloudflare/cloudflared/releases/download/{VERSION}/cloudflared-{name}");
            let mut response = ureq::get(&url)
                .config()
                .timeout_global(Some(Duration::from_secs(180)))
                .build()
                .call()?;
            response
                .body_mut()
                .with_config()
                .limit(100_000_000)
                .read_to_vec()?
        }
        Err(e) => return Err(e.into()),
    };
    if format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err(format!("cloudflared checksum mismatch for {name}").into());
    }
    if !cache.exists() {
        fs::write(cache, &bytes)?;
    }
    let binary = out.join("cloudflared");
    if name.ends_with(".tgz") {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
        for entry in archive.entries()? {
            let entry = entry?;
            if entry.header().entry_type().is_file() && entry.path()?.ends_with("cloudflared") {
                let mut executable = Vec::new();
                entry.take(100_000_000).read_to_end(&mut executable)?;
                fs::write(binary, executable)?;
                return Ok(());
            }
        }
        return Err("Missing cloudflared executable in release archive".into());
    }
    fs::write(binary, bytes)?;
    Ok(())
}

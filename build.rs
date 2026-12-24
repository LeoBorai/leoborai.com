//! Compiles the front-end assets so no Node/npm/dx tooling is needed.
//!
//! 1. Tailwind CSS (below).
//! 2. The `web/` crate: built for `wasm32-unknown-unknown`, then turned into an ES
//!    module + `.wasm` by the pinned `wasm-bindgen` CLI, checksum-verified. Outputs
//!    `$OUT_DIR/web.js` and `$OUT_DIR/web_bg.wasm`, embedded by `main.rs`.
//!    Requires `rustup target add wasm32-unknown-unknown`.
//!
//! Tailwind:
//!
//! Downloads the pinned, checksum-verified Tailwind standalone binary (it
//! bundles the `forms` and `typography` plugins), runs it over `assets/app.css`
//! and writes the minified result to `$OUT_DIR/app.css`, which `main.rs`
//! embeds with `include_str!`.
//!
//! Set `TAILWINDCSS_BIN` to use a local binary instead of downloading.

use std::env;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

const VERSION: &str = "4.3.3";

/// Must match the `wasm-bindgen` crate version pinned in `web/Cargo.toml`.
const WASM_BINDGEN_VERSION: &str = "0.2.130";

/// Target triple of the release asset for the host.
fn wasm_bindgen_triple() -> &'static str {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    match (os.as_str(), arch.as_str()) {
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        other => panic!("no wasm-bindgen binary for {other:?}; set WASM_BINDGEN_BIN"),
    }
}

/// Downloads `url`, then verifies it against the checksum the release publishes at
/// `checksums_url` (`sha256sum` format; the line whose file name is `name`).
///
/// The digest is computed here, not hardcoded. Note both files come from the same
/// release, so this catches corruption and partial downloads, not a compromised release.
fn fetch_verified(url: &str, checksums_url: &str, name: &str) -> Vec<u8> {
    println!("cargo:warning=downloading {url}");

    let get = |url: &str| {
        let mut body = Vec::new();
        ureq::get(url)
            .call()
            .unwrap_or_else(|e| panic!("failed to download {url}: {e}"))
            .into_body()
            .into_reader()
            .read_to_end(&mut body)
            .unwrap_or_else(|e| panic!("failed to read {url}: {e}"));
        body
    };

    let body = get(url);
    let checksums = String::from_utf8(get(checksums_url)).expect("checksums are not UTF-8");
    let expected = checksums
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, file)| file.trim().trim_start_matches('*').rsplit('/').next() == Some(name))
        .map(|(sha, _)| sha.trim().to_ascii_lowercase())
        .unwrap_or_else(|| panic!("no checksum for {name} at {checksums_url}"));

    let digest = format!("{:x}", Sha256::digest(&body));
    assert_eq!(digest, expected, "checksum mismatch for {name}");
    body
}

fn download_wasm_bindgen(out_dir: &Path) -> PathBuf {
    let triple = wasm_bindgen_triple();
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let bin = out_dir.join(format!("wasm-bindgen-{WASM_BINDGEN_VERSION}-{triple}{exe}"));

    if bin.exists() {
        return bin;
    }

    let name = format!("wasm-bindgen-{WASM_BINDGEN_VERSION}-{triple}");
    let file = format!("{name}.tar.gz");
    let url = format!(
        "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/{WASM_BINDGEN_VERSION}/{file}"
    );
    let body = fetch_verified(&url, &format!("{url}.sha256sum"), &file);
    let wanted = format!("{name}/wasm-bindgen{exe}");
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(Cursor::new(body)));

    for entry in archive.entries().expect("reading wasm-bindgen archive") {
        let mut entry = entry.expect("reading wasm-bindgen archive entry");
        if entry
            .path()
            .expect("entry path")
            .to_string_lossy()
            .replace('\\', "/")
            == wanted
        {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let tmp = bin.with_extension("part");
            fs::write(&tmp, bytes).unwrap();

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).unwrap();
            }

            fs::rename(&tmp, &bin).unwrap();
            return bin;
        }
    }
    panic!("{wanted} not found in {name}.tar.gz");
}

/// Compiles `web/` to wasm and runs wasm-bindgen over it.
fn build_wasm(manifest_dir: &Path, out_dir: &Path) {
    let target_dir = out_dir.join("web-target");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());

    let status = Command::new(cargo)
        .current_dir(manifest_dir)
        .args([
            "build",
            "--release",
            "--locked",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .arg("--manifest-path")
        .arg(manifest_dir.join("web/Cargo.toml"))
        .arg("--target-dir")
        .arg(&target_dir)
        // don't leak the host build's settings into the wasm build
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_BUILD_TARGET")
        .env_remove("CARGO_TARGET_DIR")
        .status()
        .expect("failed to run cargo for web/");
    assert!(
        status.success(),
        "building web/ failed; is the wasm target installed? run: rustup target add wasm32-unknown-unknown"
    );

    let bindgen = match env::var_os("WASM_BINDGEN_BIN") {
        Some(path) => PathBuf::from(path),
        None => download_wasm_bindgen(out_dir),
    };
    let gen_dir = out_dir.join("web-bindgen");
    let _ = fs::remove_dir_all(&gen_dir);

    let status = Command::new(&bindgen)
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--out-name",
            "web",
            "--out-dir",
        ])
        .arg(&gen_dir)
        .arg(target_dir.join("wasm32-unknown-unknown/release/web.wasm"))
        .status()
        .unwrap_or_else(|e| panic!("failed to run {}: {e}", bindgen.display()));
    assert!(status.success(), "wasm-bindgen failed");

    fs::copy(gen_dir.join("web.js"), out_dir.join("web.js")).unwrap();
    fs::copy(gen_dir.join("web_bg.wasm"), out_dir.join("web_bg.wasm")).unwrap();
}

/// (target os, target arch) -> release asset
fn asset() -> &'static str {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    match (os.as_str(), arch.as_str()) {
        ("linux", "x86_64") => "tailwindcss-linux-x64",
        ("linux", "aarch64") => "tailwindcss-linux-arm64",
        ("macos", "aarch64") => "tailwindcss-macos-arm64",
        ("macos", "x86_64") => "tailwindcss-macos-x64",
        ("windows", "x86_64") => "tailwindcss-windows-x64.exe",
        other => panic!("no Tailwind standalone binary for {other:?}; set TAILWINDCSS_BIN"),
    }
}

fn download(out_dir: &Path) -> PathBuf {
    let name = asset();
    let bin = out_dir.join(format!("tw-{VERSION}-{name}"));

    if bin.exists() {
        return bin;
    }

    let base = format!("https://github.com/tailwindlabs/tailwindcss/releases/download/v{VERSION}");
    let body = fetch_verified(
        &format!("{base}/{name}"),
        &format!("{base}/sha256sums.txt"),
        name,
    );

    let tmp = bin.with_extension("part");
    fs::write(&tmp, &body).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fs::rename(&tmp, &bin).unwrap();
    bin
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=web/src");
    println!("cargo:rerun-if-changed=web/Cargo.toml");
    println!("cargo:rerun-if-changed=web/Cargo.lock");
    println!("cargo:rerun-if-env-changed=TAILWINDCSS_BIN");
    println!("cargo:rerun-if-env-changed=WASM_BINDGEN_BIN");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    build_wasm(&manifest_dir, &out_dir);
    let bin = match env::var_os("TAILWINDCSS_BIN") {
        Some(path) => PathBuf::from(path),
        None => download(&out_dir),
    };

    let status = Command::new(&bin)
        .current_dir(env::var("CARGO_MANIFEST_DIR").unwrap())
        .args(["-i", "assets/app.css", "-o"])
        .arg(out_dir.join("app.css"))
        .arg("--minify")
        .status()
        .unwrap_or_else(|e| panic!("failed to run {}: {e}", bin.display()));

    assert!(status.success(), "tailwindcss failed");
}

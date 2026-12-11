//! The C header, `include/mitsuami/mitsuami_extras.h`, is generated from
//! this crate's source by cbindgen, so it can't drift from the ABI: this
//! test fails when it's stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes it,
//! as it accepts snapshots. It includes mitsuami's header, which sits next
//! to it once installed, for `MitsuamiStr` and `MITSUAMI_API`.

use std::path::Path;

const GUARD: &str = "MITSUAMI_EXTRAS_H";

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = dir.join("include/mitsuami/mitsuami_extras.h");
    let text = generate(dir);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    if old == text {
        println!("header: up to date");
        return;
    }
    let update = std::env::var("MITSUAMI_UPDATE_SNAPSHOTS").is_ok_and(|v| v == "1" || v == "true");
    if update {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        println!("header: wrote {}", path.display());
    } else {
        eprintln!(
            "header: {} is stale; `MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test -p mitsuami-extras-ffi --test header` writes it",
            path.display()
        );
        std::process::exit(1);
    }
}

fn generate(dir: &Path) -> String {
    let mut config = cbindgen::Config {
        language: cbindgen::Language::C,
        cpp_compat: true,
        include_guard: Some(GUARD.into()),
        // Quoted, so it's found next to this header wherever both are.
        includes: vec!["mitsuami.h".into()],
        no_includes: true,
        usize_is_size_t: true,
        documentation_style: cbindgen::DocumentationStyle::Doxy,
        header: Some(
            "/* mitsuami-extras' C ABI. Generated from mitsuami-extras-ffi's source by its tests/header.rs: don't edit. */"
                .into(),
        ),
        ..Default::default()
    };
    config.function.prefix = Some("MITSUAMI_API".into());
    // mitsuami's types come from its header; only this crate's go here.
    config.parse.parse_deps = false;
    let mut out = Vec::new();
    cbindgen::Builder::new()
        .with_config(config)
        .with_crate(dir)
        .generate()
        .expect("cbindgen generates the header")
        .write(&mut out);
    String::from_utf8(out).unwrap()
}

//! `MIMI_ROP_extras` grows only as mitsuami's C API may (mitsuami-ffi's
//! `DESIGN.md` §15): its registry fragment breaks nothing its baseline
//! (`registry/baseline/`) promised. Before 1.0 the baseline is a snapshot,
//! and a break is accepted on purpose with `MITSUAMI_ACCEPT_ABI_BREAK=1`,
//! which writes the fragment as it is over it; from 1.0 it's the last
//! release's. `tests/header.rs` holds the fragment to the source.

use std::path::Path;

use mitsuami_ffi_gen::compat::breaks;

#[test]
fn the_registry_breaks_nothing_its_baseline_promised() {
    let registry = Path::new(env!("CARGO_MANIFEST_DIR")).join("registry");
    let current = registry.join("mimi_rop_extras.xml");
    let baseline = registry.join("baseline/mimi_rop_extras.xml");
    if std::env::var("MITSUAMI_ACCEPT_ABI_BREAK").is_ok_and(|v| v == "1") {
        std::fs::copy(&current, &baseline).unwrap();
        return;
    }
    let promised = std::fs::read_to_string(&baseline).unwrap();
    let current = std::fs::read_to_string(&current).unwrap();
    let problems = breaks(&promised, &current).unwrap();
    assert!(
        problems.is_empty(),
        "MIMI_ROP_extras breaks what its baseline promised:\n{}\n\nBefore 1.0 a break may be meant: \
         MITSUAMI_ACCEPT_ABI_BREAK=1 makes the registry as it is the baseline.",
        problems.join("\n")
    );
}

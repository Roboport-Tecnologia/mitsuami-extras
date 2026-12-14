//! The extension's C header (`include/mitsuami/mitsuami_rop_extras.h`) and
//! registry fragment (`registry/mimi_rop_extras.xml`) are generated from
//! its source by mitsuami-ffi-gen, against the core's registry as the
//! generator holds it: this fails when either is stale, and
//! `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library::plugin(env!("CARGO_MANIFEST_DIR")));
}

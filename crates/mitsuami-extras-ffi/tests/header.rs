//! The extension's C header (`include/mitsuami/mitsuami_rop_extras.h`) and
//! registry fragment (`registry/mimi_rop_extras.xml`) are generated from
//! its source, against mitsuami-ffi's, by mitsuami-ffi-gen: this fails
//! when either is stale, and `MITSUAMI_UPDATE_SNAPSHOTS=1` writes them.

fn main() {
    mitsuami_ffi_gen::generate(&mitsuami_ffi_gen::Library {
        dir: env!("CARGO_MANIFEST_DIR").into(),
        core: Some(env!("MITSUAMI_FFI_DIR").into()),
    });
}

# mitsuami-extras

Widgets for mitsuami that some platforms have no native control for. The
main repository (`../mitsuami`, published as `mitsuami`) only shares
widgets every platform has natively; these are the rest.

- `docs/ARCHITECTURE.md` says what belongs here and how each platform's
  render is chosen (native, ad hoc, composed, drawn), with a section per
  widget saying what each platform shows and why.
- Each widget is a mitsuami custom widget (mitsuami's `docs/ARCHITECTURE.md`
  §7.3). Follow mitsuami's `CLAUDE.md` for conventions, testing, and
  type-checking the other platforms from macOS. Tests are headless unless
  `MITSUAMI_NATIVE=1`. On Linux, build and test the two-toolkit build:
  `-F mitsuami/gtk-kde,mitsuami-test/gtk-kde,mitsuami-ffi/gtk-kde`, run
  with `MITSUAMI_BACKEND=gtk` and again with `=kirigami`
  (`docs/ARCHITECTURE.md` §3). The crates keep depending on mitsuami's
  default (GTK alone): extras is a library, and the app picks.
- The widgets depend on `mitsuami-widgets` (views, no core), and use
  `mitsuami_widgets::prelude`; their tests use `mitsuami`. The plug-in
  also depends on `mitsuami-model`, `mitsuami-sys` and `mitsuami-calls`
  (and its tests on `mitsuami-ffi`). All come from git, mitsuami's `c-api`
  branch, until 3.0 is released, even those 3.0 publishes: a patch
  doesn't reach an app that takes extras from git. Patches hold the
  tests' `mitsuami` and `mitsuami-test` on the same commit. If a widget
  needs something mitsuami lacks, add it there first: once it's pushed to
  `c-api`, move `Cargo.lock` to it, every mitsuami crate on one commit.
  `docs/ARCHITECTURE.md` §6 lists what changes at 3.0.
- `crates/mitsuami-extras-ffi` is `MIMI_ROP_extras`, an extension to
  mitsuami's C API (`docs/ARCHITECTURE.md` §4): a plug-in, a library of
  its own, which libmitsuami installs beside itself and loads as an app
  runs. It links no core: it builds `crates/mitsuami-extras`' views on a
  `Ui` over the C API's calls (mitsuami-calls), so a widget is written
  once. A widget picks its render by `ui.toolkit()`, never `platform!`,
  as the plug-in runs on whichever library loads it. Its header and
  registry fragment are generated: after changing the API, run
  `MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test -p mitsuami-extras-ffi --test header`.
  That needs clang-format 23.1.5 exactly, on the `PATH` or named by
  `CLANG_FORMAT`; without it the test skips the header and still passes.
- `tests/compat.rs` fails when the registry breaks what its baseline
  (`registry/baseline/`) promised. Until 1.0 a break can be meant: accept
  it with `MITSUAMI_ACCEPT_ABI_BREAK=1 cargo test -p mitsuami-extras-ffi
  --test compat`, never just to make the test pass.

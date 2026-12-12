# mitsuami-extras

Widgets for mitsuami that some platforms have no native control for. The
main repository (`../mitsuami`, published as `mitsuami`) only shares
widgets every platform has natively; these are the rest.

- `docs/ARCHITECTURE.md` says what belongs here and how each platform's
  render is chosen (native, ad hoc, composed, drawn), with a section per
  widget saying what each platform shows and why.
- Each widget is a mitsuami custom widget (mitsuami's `docs/ARCHITECTURE.md`
  §7.3). Follow mitsuami's `CLAUDE.md` for conventions, testing, and
  type-checking the other platforms from macOS.
- Depends on the published `mitsuami`, and on `mitsuami-ffi`, which isn't
  published, from git: mitsuami's `c-api` branch until it's released, then
  the release's tag. Patches hold `mitsuami` and `mitsuami-test` on the
  same commit. If a widget needs something
  mitsuami lacks, add it there first; until mitsuami publishes it, the
  workspace builds against the sibling checkout (`../mitsuami`).
- `crates/mitsuami-extras-ffi` is `MIMI_ROP_extras`, an extension to
  mitsuami's C API (`docs/ARCHITECTURE.md` §4), built into a library that
  lists it (libmitsuami, with its `extras` feature). Its header and
  registry fragment are generated: after changing the API, run
  `MITSUAMI_UPDATE_SNAPSHOTS=1 cargo test -p mitsuami-extras-ffi --test header`.

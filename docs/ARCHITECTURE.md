# Architecture

## 1. What goes here

mitsuami shares a widget only if every platform has a native control for it
(mitsuami's `docs/ARCHITECTURE.md` §1). Apps still need the others: a date
picker, a calendar, an expander, a code view. This repository is where
they're defined, and where we decide what each platform shows. It has two
so far (§5).

- **A widget native everywhere belongs in mitsuami,** not here. Check
  AppKit, WinUI 3, GTK 4 and Kirigami first. mitsuami's fifth backend,
  Win32, is experimental, and what it lacks doesn't decide.
- **A widget with a render of its own on some platform is a mitsuami custom
  widget** (mitsuami §7.3): one shared definition (props, events, semantics,
  accessibility actions) and one render per platform. One that mitsuami's
  widgets can build is a plain view, which picks what to build by
  `ui.toolkit()`. Both widgets here are views.

## 2. Choosing each platform's render

For each platform, use the first that exists:

1. **Native:** the platform's own control (`native::<W>()`).
2. **Ad hoc:** built from the platform's widgets the way its own apps build
   it, e.g. GNOME Software's and Discover's star ratings (`ad_hoc::<W>()`).
   Name the apps it follows.
3. **Composed** from mitsuami's widgets, so it still uses native controls.
4. **Drawn,** with mitsuami's `Canvas` in semantic colours, only for what
   native controls can't build.

Native always wins, as in mitsuami: what a platform shows follows that
platform, not the other platforms' look. Each widget's section below says,
per platform, which render it uses and why.

## 3. Testing

As in mitsuami: no unit tests, integration tests in
`crates/mitsuami-extras/tests` written with `mitsuami-test`, run headless and
natively (`MITSUAMI_NATIVE=1`); without it, every test is headless, on
Linux too. Tests assert what every platform does, and say where platforms
differ. A test that depends on the render asks the toolkit as the widget
does (`ui.toolkit()`; the plug-in's tests, `mimiGetToolkit`), never
`platform!`: headless has no toolkit of its own, and its `Ui` says the
target's.

On Linux the tests run on the two-toolkit build, whose host has GTK and
Kirigami and picks one as it starts: `cargo test --workspace -F
mitsuami/gtk-kde,mitsuami-test/gtk-kde,mitsuami-ffi/gtk-kde`, once with
`MITSUAMI_BACKEND=gtk` and once with `MITSUAMI_BACKEND=kirigami` (unset:
Kirigami in a Plasma session, else GTK), headless and with
`MITSUAMI_NATIVE=1`. Features of the dev-dependencies say it, as a
feature can't switch them; the crates themselves keep mitsuami's default,
GTK alone, as an app picks its toolkits. `mimiGetToolkit` follows the
toolkit the host runs, so the plug-in renders as that one does (on
Kirigami, `MIMI_TOOLKIT_QT`: Qt's own placeholder). `kde` in place of
`gtk-kde` builds Kirigami alone. On Windows, Win32 replaces WinUI the
same way: `-F mitsuami/win32,mitsuami-test/win32,mitsuami-ffi/win32`.

## 4. C API extension

`crates/mitsuami-extras-ffi` is `MIMI_ROP_extras`, an extension to
mitsuami's C API (mitsuami-ffi's `DESIGN.md` §10), number 1 of the
reserved ones, whose functions are suffixed `ROP`, Roboport's vendor tag.
It's a plug-in: a library of its own (`libmitsuami_extras`), which a
library that has the C API loads as the app runs, from
`mitsuami/extensions` beside it, a folder of `MIMI_EXTENSION_PATH`, or
where the app says (`mimiLoadExtensionLibrary`). So whoever installs
libmitsuami chooses whether extras comes with it, and nothing is rebuilt
either way. libmitsuami builds and installs it beside itself, unless its
`extras` option is off. An app enables it by name in its instance's create info;
its functions are `MIMI_ERROR_FUNCTION_UNSUPPORTED` until then.

Two copies of mitsuami in one process would be two cores, so the plug-in
has none. Its widgets are `crates/mitsuami-extras`' own views, built on a
`Ui` whose operations are the C API's calls (mitsuami-calls; mitsuami-ffi's
`DESIGN.md` §14, "The seam"): their nodes are made with `mimiCreateNode`,
so the core's functions size, place and destroy them and the app hears
their events. That's why `crates/mitsuami-extras` depends on
mitsuami-widgets, which has what views are written with and no core, and
not on `mitsuami`. It also chooses a platform's render by the `Ui`'s
toolkit (`ui.toolkit()`), not at compile time: the plug-in is built once,
and the toolkit is that of whichever library loads it. The C functions
hold what a view's builder takes (the text, the placeholder, the error)
in signals, which their setters set, and give the app's `userData` to the
nodes they return. Each column's effects live in a scope of their own,
which ends with the column, as its listener (`mimiAddNodeListener`) hears.
Each instance has one `Ui` over the calls, made as it first builds, which
goes as the instance ends (the extension's `instance_ending`, before its
nodes go); the plug-in says so to the instance's debug messenger,
verbosely (`MIMI-ROP-extras-instance-ending`).
A widget the calls can't carry says so (`MIMI-calls-gap`, through the
debug messenger), and the tests check that none does.

Its tests (`tests/ffi.rs`) are a host: mitsuami and its C API, with the
test kit, which builds the plug-in, loads it and takes its functions
from an instance that enabled it. Built on the calls, they last passed
natively and headless on GTK and Kirigami (Linux) and AppKit (macOS 26),
all on 2026-12-28, and natively on WinUI and Win32 (Windows 11,
2026-12-28; headless on 2026-12-15 and 2026-12-20).
The runs of 2026-12-28, here and in §5, are of `1aafde1`, on mitsuami's
c-api `990f09cd`. Before the calls, libmitsuami's packaging test ran its
C and C++ wrappers' against the installed plug-in on GTK, and as an
extension built into the library they passed natively on AppKit
(2026-12-13) and WinUI (2026-12-12).

Until mitsuami 3.0 is released, the crates extras depends on come from
git, mitsuami's `c-api` branch. Patches wouldn't do for them: a patch is
the workspace's own, and an app that takes extras from git wouldn't have
it, so it would look for them on crates.io. The tests' `mitsuami` and its
test kit are patched to the same commit: without that, the git crates'
copies would be second copies in the host. §6 says what changes at 3.0.

Its C header, `include/mitsuami/mitsuami_rop_extras.h`, and registry
fragment, `registry/mimi_rop_extras.xml`, are generated from the crate's
source by mitsuami-ffi-gen, against the core's registry as the generator
holds it (`tests/header.rs`, which fails when either is stale); the
header includes `mitsuami.h`, which sits next to it once installed. The
library an app links hasn't the plug-in's symbols, so the header gives C
each function as an inline call found through the instance, and bindings
take them from `mimiGetInstanceProcAddr`. `links = "mitsuami-extras"`
publishes both folders to what packages the plug-in
(`DEP_MITSUAMI_EXTRAS_INCLUDE`, `DEP_MITSUAMI_EXTRAS_REGISTRY`); a
library that only builds it beside itself, as libmitsuami does, finds
the crate's folder with `cargo metadata`, as Cargo passes those to
crates that link it.

The API grows by the core's rules (mitsuami-ffi's `DESIGN.md` §15):
`tests/compat.rs` fails when the fragment breaks what its baseline,
`registry/baseline/mimi_rop_extras.xml`, promised. Until 1.0 the baseline
is a snapshot, and a break is made on purpose:
`MITSUAMI_ACCEPT_ABI_BREAK=1 cargo test -p mitsuami-extras-ffi --test compat`
makes the fragment as it is the baseline. From 1.0 it's the last
release's, written as the release is made.

## 5. Widgets

### 5.1 TextAreaWithPlaceholder

A text area with a placeholder on every platform, as SourceGit's commit
message has one.

| Platform | Render | Why |
|---|---|---|
| WinUI | native: `TextBox.PlaceholderText` | XAML's text box has one. |
| Kirigami | native: `QQC2.TextArea.placeholderText` | Qt's text area has one. |
| AppKit | composed: a hint over the first line | `NSTextView` has no placeholder in its public API (a private `placeholderString`, not used); AppKit apps draw the hint over the text view. |
| GTK | composed: a hint over the first line | `GtkTextView` has none; GTK apps lay a label over it in an overlay, with `can-target` off. |
| Win32 | composed: a hint over the first line | An edit control's cue banner (`EM_SETCUEBANNER`) shows on a single-line edit only, not a multi-line one. |

- **The hint** is a `Text` in `Color::Placeholder` at the text area's
  `text_area_insets`, in a container clicks pass through
  (`click_through`), hidden while the area has text. It wraps inside the
  area's width.
- **The area is the app's** `TextArea`, bound to the signal the widget
  takes, so the hint follows it; it grows to fill the column the widget
  is, which the app sizes.
- **C API:** `mimiCreateTextAreaROP` gives the column and the text area,
  each with its own `userData`; the value and the placeholder are set
  through extras' functions (so the hint follows them), the rest on the
  text area with the core's. The area holds the placeholder on every
  toolkit (where the toolkit's doesn't show it, AppKit's, GTK's and
  Win32's, it's kept, not shown), so it reads
  back as its `MIMI_TEXT_PROPERTY_PLACEHOLDER`, which the setter mirrors.
- **Example:** `cargo run -p mitsuami-extras --example text_area`: an empty
  commit message whose placeholder the app can change and clear back to, a
  note that starts with text, and a read-only area.
- **Where it has run:** headless and AppKit (last on 2026-12-28, macOS 26,
  the plug-in's on the calls: `tests/text_area.rs`: the hint shows and
  goes, a click on it reaches the area, and it starts where typed text
  does, from captures; `mitsuami-extras-ffi`'s `tests/ffi.rs`). A click on
  the hint reaching the text ran by hand in the example on AppKit (the
  maintainer, 2026-10-25). WinUI natively (last on 2026-12-28, Windows 11,
  the plug-in's on the calls; headless on 2026-12-15:
  `tests/text_area.rs`, where XAML's own placeholder is read back, and
  `mitsuami-extras-ffi`'s `tests/ffi.rs`); that it shows was not checked
  by eye. Win32 natively (last on 2026-12-28, Windows 11, the plug-in's on
  the calls too; headless on 2026-12-20): the hint shows and goes, a click
  on it reaches the area, and it starts where typed text does
  (`lines_up_with_typed_text`). Natively and headless on Kirigami and GTK
  (last on 2026-12-28, Linux; the plug-in's too, on the calls): Qt's own
  placeholder is read back, and GTK's hint shows and goes and passes
  clicks, but starts 3 points above where typed text does (23 against 26,
  `lines_up_with_typed_text`, which failed in 16 of 17 native runs on
  2026-12-28), as it did before the calls: GTK's `text_area_insets` don't
  place it yet.

### 5.2 FieldWithError

A field with the message of what's wrong with it under it, shown while
there is one, as SourceGit's popups check their fields as they're typed.

| Platform | Render | Why |
|---|---|---|
| GTK | composed: a caption under the field | GNOME marks the entry red (`error` style, from mitsuami's `Prop::Error`) and its apps put the message in a label by it. |
| AppKit | composed: a caption under the field | `NSTextField` has no error state; macOS forms show the message by the field. |
| WinUI | composed: a caption under the field | WinUI 3 dropped XAML's input validation; Fluent forms show the message under the field. |
| Kirigami | composed: a caption under the field | Qt Quick's fields have no error state; KDE forms show the message by the field. |
| Win32 | composed: a caption under the field | An edit control has no error state; Windows forms show the message by the field. |

- **The field is marked by mitsuami,** not here: the app gives it the same
  error (`TextInput::error`, `Prop::Error`), which sets the platform's
  error state where it has one, and what assistive technology reads.
- **The message** is a `Text` in `TextStyle::Caption` and `Color::Error`,
  under the field, hidden while there's no error. The content can be a
  row with the field and its buttons: the message goes under the row.
- **C API:** `mimiCreateFieldWithErrorROP` holds a node the app made (the
  field, or its row) in the column, and marks `field`;
  `mimiSetFieldErrorROP` sets the error (NULL or empty: none) on both.
- **Example:** `cargo run -p mitsuami-extras --example field_with_error`:
  an "Add remote" form checked as it's typed, a URL field in a row with a
  button, and Add off until both are right.
- **Where it has run:** AppKit (last on 2026-12-28, macOS 26), WinUI and
  Win32 (last on 2026-12-28, Windows 11), GTK and Kirigami (last on
  2026-12-28, Linux), the plug-in's on the calls on all five, and headless
  (`tests/field_with_error.rs`); the composition is mitsuami's widgets
  alone, so it type-checks wherever mitsuami does.

## 6. At mitsuami 3.0

extras is unreleased, and builds against 3.0's branch. When 3.0.0 is on
crates.io, with the C API's crates (`mitsuami-sys`, `mitsuami-calls`,
`mitsuami-ffi` and `mitsuami-ffi-gen`), these change together:

- **`Cargo.toml`:** the mitsuami crates go from `git` and `branch` to caret
  versions, and the patches and the comments about them go.
- **`README.md`:** the status, and the dependencies under "In Rust" (marked
  with a `3.0:` comment): versions, and no branches. The link to what
  mitsuami needs leaves `c-api`.
- **This document:** §4's paragraph on git, and this section.
- **`CLAUDE.md`:** what it says of git and the `c-api` branch.

Whether `mitsuami-extras-ffi` is published too isn't decided. libmitsuami
builds it from git.

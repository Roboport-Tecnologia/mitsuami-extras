# mitsuami-extras

Widgets for [mitsuami](https://github.com/Roboport-Tecnologia/mitsuami) that
some platforms have no native control for.

mitsuami only ships a widget if every platform has a native control for it.
Apps need some of the others too, and those live here. Each one is the
platform's own control where there is one. Elsewhere it's put together from
native controls, the way that platform's apps do it.

| Widget | What it is | On each platform |
|---|---|---|
| `TextAreaWithPlaceholder` | A text area that shows a hint while it's empty | WinUI and Kirigami: the text area's own placeholder. AppKit, GTK and Win32: a label over the first line, which clicks go through |
| `FieldWithError` | A field with the message of what's wrong with it, shown under it while there is one | A caption in the error colour, on all of them. No platform has a control for it |

You can use them from Rust, as a crate, or from C, C++, C#, Python and Go,
through a plug-in for mitsuami's C API.

## Status

Not released. The crate isn't on crates.io, and it builds against mitsuami
3.0's development branch, `c-api`, so for now you take both from git. The
API can still change. The first release waits for mitsuami 3.0.0.

Both widgets, and the plug-in, have run natively on AppKit, WinUI, Win32,
GTK and Kirigami. One thing is wrong: on GTK the text area's hint usually
starts 3 points above where the typed text does.
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) §5 says what ran, where and
when.

## In Rust

<!-- 3.0: versions from crates.io, not branches. docs/ARCHITECTURE.md §6. -->

```toml
[dependencies]
mitsuami = { git = "https://github.com/Roboport-Tecnologia/mitsuami", branch = "c-api" }
mitsuami-extras = { git = "https://github.com/Roboport-Tecnologia/mitsuami-extras", branch = "c-header" }
```

Take mitsuami from that branch, not from crates.io. extras is built on the
branch's crates, and its widgets don't fit an app on another copy of them.
It needs Rust 1.95, and what
[mitsuami needs](https://github.com/Roboport-Tecnologia/mitsuami/tree/c-api#getting-started-in-rust)
on each platform.

```rust
use mitsuami::prelude::*;
use mitsuami_extras::{FieldWithError, TextAreaWithPlaceholder};

fn page() -> impl View {
    let name = signal(String::new());
    let message = signal(String::new());
    let error = move || name.with(|n| n.contains(' ').then(|| "No spaces in a name".to_string()));
    Column::new().padding(Spacing::Xl).gap(Spacing::Md).children((
        FieldWithError::new(TextInput::new().a11y_label("Name").bind(name).error(error), error),
        TextAreaWithPlaceholder::new(TextArea::new().a11y_label("Message").bind(message), message, "Commit message")
            .column(|c| c.height(120)),
    ))
}

fn main() {
    App::new().window("Extras", WindowSize::FitHeight(480.0), page).run();
}
```

The field gets the error too, so the platform can mark it: GTK turns it
red. Both widgets are columns, sized and placed with `column`.

## In other languages

The plug-in is `MIMI_ROP_extras`, a library of its own
(`libmitsuami_extras.so`, `libmitsuami_extras.dylib` or
`mitsuami_extras.dll`).
[libmitsuami](https://github.com/Roboport-Tecnologia/libmitsuami) builds it
and installs it beside itself, in `mitsuami/extensions`, unless its `extras`
option is off (`-DMITSUAMI_EXTRAS=OFF`, `-Dextras=false` or
`make EXTRAS=0`). An app enables it by name as it starts, and gets the
widgets as its language writes them:

| Language | Text area | Field |
|---|---|---|
| C | `mimiCreateTextAreaROP`, or the helper `mimiTextAreaROP` | `mimiCreateFieldWithErrorROP`, or the helper `mimiFieldWithErrorROP` |
| C++ | `mimi::TextAreaROP` | `mimi::FieldWithErrorROP` |
| C#, with [mitsuamia](https://github.com/Roboport-Tecnologia/mitsuamia) | `Mitsuamia.Extras.TextArea` | `Mitsuamia.Extras.FieldWithError` |
| Python, with [pymitsuami](https://github.com/Roboport-Tecnologia/pymitsuami) | `mitsuami.extras.TextArea` | `mitsuami.extras.FieldWithError` |
| Go, with [gomitsuami](https://github.com/Roboport-Tecnologia/gomitsuami) | `extras.NewTextArea` | `extras.NewFieldWithError` |

In C, with libmitsuami's helpers, once the instance has
`MIMI_ROP_EXTRAS_EXTENSION_NAME` in its `enabledExtensionNames`:

```c
#include <mitsuami/mitsuami_rop_extras_helpers.h>

static void build(MimiNode column) {
  MimiNode area; /* the text area itself, for its other properties */
  MimiNode notes = mimiTextAreaROP(column, "Notes", .area = &area, .grow = 1);
  mimiSetTextAreaValueROP(notes, "Some text");

  MimiNode name = mimiTextInput(column, "Name");
  MimiNode field = mimiFieldWithErrorROP(column, .content = name, .field = name);
  mimiSetFieldErrorROP(field, "A name is required");
}
```

Set the text, the placeholder and the error with extras' functions, not the
core's, so the hint and the message follow them.

The API's header is
[`mitsuami_rop_extras.h`](crates/mitsuami-extras-ffi/include/mitsuami/mitsuami_rop_extras.h).
To generate a binding, use the registry fragment,
[`mimi_rop_extras.xml`](crates/mitsuami-extras-ffi/registry/mimi_rop_extras.xml).
libmitsuami installs both.

## Examples

```sh
cargo run -p mitsuami-extras --example text_area
cargo run -p mitsuami-extras --example field_with_error
```

On Linux they run on GTK. For Kirigami, add `-F mitsuami/kde`.

## Working on it

```sh
cargo test --workspace                      # headless
MITSUAMI_NATIVE=1 cargo test --workspace    # on this platform's controls
```

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) says which widgets belong
here, how each platform's version is chosen, how the plug-in works, and how
to test Kirigami and Win32.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

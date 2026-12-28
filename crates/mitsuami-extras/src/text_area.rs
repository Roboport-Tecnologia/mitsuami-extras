//! A text area with a placeholder on every platform: the platform's own
//! where its text area has one (Qt's `TextArea`, XAML's `TextBox`), and
//! elsewhere a hint laid over the first line in the placeholder colour,
//! which clicks pass through, as AppKit, GTK and Win32 apps add one
//! (macOS's text view has none in its public API, GTK's text view none at
//! all, and a Win32 edit control's cue banner shows on one line only).

use mitsuami_widgets::prelude::*;

/// A [`TextArea`] with a placeholder it shows while it's empty, on every
/// platform. The area is the app's, bound to `value`: the hint follows it.
///
/// ```
/// use mitsuami::prelude::*;
/// use mitsuami_extras::TextAreaWithPlaceholder;
///
/// fn commit_message() -> impl View {
///     let message = signal(String::new());
///     TextAreaWithPlaceholder::new(TextArea::new().bind(message), message, "Commit message")
///         .column(|c| c.height(120))
/// }
/// ```
///
/// It's a column holding the area, which grows to fill it, so its size is
/// set on it as on any container.
pub struct TextAreaWithPlaceholder {
    area: TextArea,
    value: Signal<String>,
    placeholder: Value<String>,
    column: Container,
}

impl TextAreaWithPlaceholder {
    /// `area` with `placeholder` shown while `value` is empty. Bind the
    /// area to the same `value`. The placeholder replaces the area's own.
    pub fn new(area: TextArea, value: Signal<String>, placeholder: impl IntoValue<String>) -> TextAreaWithPlaceholder {
        TextAreaWithPlaceholder { area, value, placeholder: placeholder.into_value(), column: Column::new() }
    }

    /// Changes the column it's in: its size, its place in its parent.
    pub fn column(mut self, f: impl FnOnce(Container) -> Container) -> TextAreaWithPlaceholder {
        self.column = f(self.column);
        self
    }
}

/// Whether the toolkit's text area shows a placeholder itself. Asked of
/// the `Ui`: a plug-in's is the host's, whichever toolkit it was built for.
fn native(ui: &Ui) -> bool {
    !matches!(ui.toolkit(), Toolkit::AppKit | Toolkit::Gtk | Toolkit::Win32)
}

impl View for TextAreaWithPlaceholder {
    fn build(self, ui: &Ui) -> NodeId {
        let TextAreaWithPlaceholder { area, value, placeholder, column } = self;
        // The area holds its placeholder on every toolkit, where an app (or
        // a binding, which reads it back) finds it; where the toolkit's own
        // doesn't show one (AppKit, GTK, Win32), it's kept, not shown.
        let area = area.placeholder(placeholder.clone()).grow(1.0);
        if native(ui) {
            return column.child(area).build(ui);
        }
        // The hint starts where the area's first line does, and leaves its
        // trailing edge alone, so a long one wraps inside it.
        let insets = ui.metrics().text_area_insets;
        let hint = Column::new()
            .absolute()
            .top(insets.top)
            .start(insets.left)
            .end(insets.right)
            .click_through(true)
            // Read in place: it runs as each key is typed.
            .hidden(move || !value.with(String::is_empty))
            .child(Text::new(placeholder).color(Color::Placeholder));
        column.children((area, hint)).build(ui)
    }
}

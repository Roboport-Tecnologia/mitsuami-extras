//! Widgets for mitsuami that some platforms have no native control for.
//!
//! Each one is the platform's own control where it has one, and elsewhere
//! built the way that platform's apps build it. `docs/ARCHITECTURE.md` has,
//! per widget, what each platform shows and why.
//!
//! - [`TextAreaWithPlaceholder`]: a text area that shows a hint while it's
//!   empty.
//! - [`FieldWithError`]: a field with the message of what's wrong with it
//!   under it.
//!
//! They're views, for an app on the same mitsuami as this crate. Apps in
//! other languages get them from `mitsuami-extras-ffi`, a plug-in for
//! mitsuami's C API.

mod field_with_error;
mod text_area;

pub use field_with_error::FieldWithError;
pub use text_area::TextAreaWithPlaceholder;

//! mitsuami-extras' widgets as `MIMI_ROP_extras`, an extension to
//! mitsuami's C API (mitsuami-ffi's `DESIGN.md` §10): a library that lists
//! it (`mitsuami_ffi::extensions![mitsuami_extras_ffi]`, as libmitsuami
//! does) has its functions, which an app gets once its instance enables
//! it. Its controls are mitsuami nodes, built in the same `Ui`, so the
//! core's functions place, size and destroy them and hear their events.
//! Written with `mitsuami_ffi::extend` alone, as a third party's would be.

// The C names: mimiCreateTextAreaROP, userData.
#![allow(non_snake_case)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};

use mitsuami::core::{NodeId, Prop, Ui, View, WidgetKind};
use mitsuami::prelude::*;
use mitsuami::reactive::{Owner, on_cleanup};
use mitsuami_extras::{FieldWithError, TextAreaWithPlaceholder};
use mitsuami_ffi::extend::{self, Error, Extension, Result};
use mitsuami_ffi::{MimiFlags64, MimiInstance, MimiNode, MimiResult, MimiStructureType};

/// The extension, as the library lists it.
pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_extras",
    version: 1,
    number: 1,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiCreateTextAreaROP),
        mitsuami_ffi::function!(mimiSetTextAreaValueROP),
        mitsuami_ffi::function!(mimiSetTextAreaPlaceholderROP),
        mitsuami_ffi::function!(mimiCreateFieldWithErrorROP),
        mitsuami_ffi::function!(mimiSetFieldErrorROP),
    ],
    kinds: &[],
};

pub const MIMI_TYPE_TEXT_AREA_CREATE_INFO_ROP: MimiStructureType = 1000000001;
pub const MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP: MimiStructureType = 1000000002;

/// `MimiTextAreaCreateInfoROP`'s flags: none yet.
pub type MimiTextAreaCreateFlagsROP = MimiFlags64;

/// What `mimiCreateTextAreaROP` makes: a text area with a placeholder on
/// every platform, in a column it fills.
#[repr(C)]
pub struct MimiTextAreaCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiTextAreaCreateFlagsROP,
    /// The node the column is appended to as it's made; `MIMI_NULL_HANDLE`:
    /// in no tree yet.
    ///
    /// @optional
    pub parent: MimiNode,
    /// Given back in the column's events.
    pub userData: *mut c_void,
    /// Given back in the text area's events: `TEXT_CHANGED` as the user
    /// types.
    pub areaUserData: *mut c_void,
    /// What shows while it's empty.
    pub placeholder: *const c_char,
    /// Its text to start with.
    pub value: *const c_char,
}

/// `MimiFieldWithErrorCreateInfoROP`'s flags: none yet.
pub type MimiFieldWithErrorCreateFlagsROP = MimiFlags64;

/// What `mimiCreateFieldWithErrorROP` makes: a column holding a field (or
/// a row with it and its buttons) and, under it, the field's error.
#[repr(C)]
pub struct MimiFieldWithErrorCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiFieldWithErrorCreateFlagsROP,
    /// @optional
    pub parent: MimiNode,
    /// Given back in the column's events.
    pub userData: *mut c_void,
    /// What goes in the column: the field, or a row with it. It moves
    /// there from wherever it was.
    ///
    /// @reparents column
    pub content: MimiNode,
    /// The text field the error marks: `content` itself, or a node in it.
    pub field: MimiNode,
}

mitsuami_ffi::mimi_structure!(
    MimiTextAreaCreateInfoROP = MIMI_TYPE_TEXT_AREA_CREATE_INFO_ROP,
    MimiFieldWithErrorCreateInfoROP = MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP,
);

/// A text area's value and placeholder, which the hint follows; and a
/// field's error, which its message and the field follow. By column.
#[derive(Clone, Copy)]
enum State {
    TextArea { value: Signal<String>, placeholder: Signal<String> },
    Field { error: Signal<Option<String>> },
}

thread_local! {
    static STATES: RefCell<HashMap<u64, State>> = RefCell::new(HashMap::new());
}

/// Keeps a column's state while its owner lives: with the node.
fn keep(id: NodeId, owner: &Owner, state: State) {
    let raw = id.raw();
    STATES.with(|s| s.borrow_mut().insert(raw, state));
    owner.with(|| on_cleanup(move || _ = STATES.with(|s| s.borrow_mut().remove(&raw))));
}

fn state(column: MimiNode, what: &str) -> Result<State> {
    extend::node(column)?;
    STATES
        .with(|s| s.borrow().get(&column.0).copied())
        .ok_or_else(|| Error::of("column", "kind", format!("node {} isn't an extras {what}", column.0)))
}

/// Makes a text area with a placeholder on every platform, as
/// `TextAreaWithPlaceholder`: `*column`, sized and placed as any node,
/// holding `*area`, the platform's text area, which grows to fill it. Set
/// the text area's other properties (its accessible name, lines, read
/// only) on `*area`, and its text and placeholder with
/// `mimiSetTextAreaValueROP` and `mimiSetTextAreaPlaceholderROP`, so the
/// hint follows them.
///
/// # Safety
/// `createInfo` points to a valid `MimiTextAreaCreateInfoROP`; `column`
/// and `area` are valid for writes.
///
/// @errors node
/// @param column kind=MIMI_NODE_KIND_CONTAINER
/// @param area kind=MIMI_NODE_KIND_TEXT_AREA parent=column
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateTextAreaROP(
    instance: MimiInstance,
    createInfo: *const MimiTextAreaCreateInfoROP,
    column: *mut MimiNode,
    area: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateTextAreaROP", &[("instance", instance.0)], || {
        let column_out = unsafe { extend::out_ref(column, "column")? };
        let area_out = unsafe { extend::out_ref(area, "area")? };
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
        let ui = extend::instance_ui(instance)?;
        let placeholder = unsafe { extend::text(info.placeholder, "createInfo.placeholder")? };
        let start = unsafe { extend::text(info.value, "createInfo.value")? };
        let parent = extend::new_parent(&ui, info.parent, WidgetKind::Container)?;
        let owner = Owner::new_root();
        let (id, inner, state) = owner.with(|| {
            let value = signal(start);
            let hint = signal(placeholder);
            let inner = node_ref();
            let id =
                TextAreaWithPlaceholder::new(TextArea::new().bind(value).node_ref(inner), value, move || hint.get())
                    .build(&ui);
            (id, inner, State::TextArea { value, placeholder: hint })
        });
        let inner = inner.get_untracked().ok_or_else(|| extend::internal("the text area wasn't built"))?;
        keep(id, &owner, state);
        extend::adopt(&ui, inner, info.areaUserData, None, None);
        extend::adopt(&ui, id, info.userData, Some(owner), parent);
        *column_out = id.into();
        *area_out = inner.into();
        Ok(())
    })
}

/// Sets a text area's text, which the user then edits: the hint shows
/// while it's empty. `column` is the one `mimiCreateTextAreaROP` made.
///
/// # Safety
/// `value` is a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateTextAreaROP.column
/// @param value mirrors=area.MIMI_TEXT_PROPERTY_VALUE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextAreaValueROP(column: MimiNode, value: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetTextAreaValueROP", &[("column", column.0)], || {
        let text = unsafe { extend::text(value, "value")? };
        match state(column, "text area")? {
            State::TextArea { value, .. } => value.set(text),
            State::Field { .. } => {
                return Err(Error::of("column", "kind", "the column is a field's, not a text area's"));
            }
        }
        Ok(())
    })
}

/// Sets a text area's placeholder.
///
/// # Safety
/// `placeholder` is a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateTextAreaROP.column
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextAreaPlaceholderROP(column: MimiNode, placeholder: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetTextAreaPlaceholderROP", &[("column", column.0)], || {
        let text = unsafe { extend::text(placeholder, "placeholder")? };
        match state(column, "text area")? {
            State::TextArea { placeholder, .. } => placeholder.set(text),
            State::Field { .. } => {
                return Err(Error::of("column", "kind", "the column is a field's, not a text area's"));
            }
        }
        Ok(())
    })
}

/// A node the app made, in one of extras' views.
struct Adopt(NodeId);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        self.0
    }
}

/// Makes a field with its error message under it, as `FieldWithError`:
/// `*column`, sized and placed as any node, holding `content` and the
/// message, shown while there's an error, which marks `field` too. Set it
/// with `mimiSetFieldErrorROP`.
///
/// # Safety
/// `createInfo` points to a valid `MimiFieldWithErrorCreateInfoROP`;
/// `column` is valid for a write.
///
/// @errors node
/// @param column kind=MIMI_NODE_KIND_CONTAINER
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateFieldWithErrorROP(
    instance: MimiInstance,
    createInfo: *const MimiFieldWithErrorCreateInfoROP,
    column: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateFieldWithErrorROP", &[("instance", instance.0)], || {
        let out = unsafe { extend::out_ref(column, "column")? };
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
        let ui = extend::instance_ui(instance)?;
        let (_, content) = extend::node(info.content)?;
        let (_, field) = extend::node(info.field)?;
        if field != content && !is_under(&ui, field, content) {
            return Err(Error::of("createInfo.field", "outside", "createInfo.field isn't the content or in it"));
        }
        if !matches!(ui.kind(field), Some(WidgetKind::TextInput | WidgetKind::PasswordInput | WidgetKind::TextArea)) {
            return Err(Error::of("createInfo.field", "kind", "createInfo.field isn't a field that shows an error"));
        }
        let parent = extend::new_parent(&ui, info.parent, WidgetKind::Container)?;
        let owner = Owner::new_root();
        let (id, error) = owner.with(|| {
            let error = signal(None::<String>);
            let marked = ui.clone();
            mitsuami::reactive::effect(move || {
                if marked.exists(field) {
                    marked.set_prop(field, Prop::Error(error.get()));
                }
            });
            (FieldWithError::new(Adopt(content), error).build(&ui), error)
        });
        keep(id, &owner, State::Field { error });
        extend::adopt(&ui, id, info.userData, Some(owner), parent);
        *out = id.into();
        Ok(())
    })
}

/// Whether `node` is inside `ancestor`.
fn is_under(ui: &Ui, node: NodeId, ancestor: NodeId) -> bool {
    let mut at = ui.parent(node);
    while let Some(up) = at {
        if up == ancestor {
            return true;
        }
        at = ui.parent(up);
    }
    false
}

/// Sets what's wrong with the field: shown under it, and marked on it;
/// NULL or empty: nothing.
///
/// # Safety
/// `error` is null or a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateFieldWithErrorROP.column
/// @param error optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetFieldErrorROP(column: MimiNode, error: *const c_char) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetFieldErrorROP", &[("column", column.0)], || {
        let text = unsafe { extend::text(error, "error")? };
        match state(column, "field")? {
            State::Field { error } => error.set((!text.is_empty()).then_some(text)),
            State::TextArea { .. } => {
                return Err(Error::of("column", "kind", "the column is a text area's, not a field's"));
            }
        }
        Ok(())
    })
}

// The unit tests' binary is a library of its own, with this extension.
// MSVC's linker wants the list even where nothing reads it.
#[cfg(test)]
mitsuami_ffi::extensions![self];

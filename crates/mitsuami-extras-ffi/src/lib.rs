//! mitsuami-extras' widgets as `MIMI_ROP_extras`, an extension to
//! mitsuami's C API (mitsuami-ffi's `DESIGN.md` §10), in a library of its
//! own: a plug-in, which a library that has the C API loads as the app
//! runs, and whose functions an app gets once its instance enables it.
//!
//! It's written on the C API alone, as any app is: its controls are nodes
//! it makes with `mimiCreateNode`, so the core's functions place, size and
//! destroy them and the app hears their events, and it follows them with
//! listeners of its own (`mimiAddNodeListener`). It has no mitsuami in it:
//! the app's library has the one core. So the widgets are built here a
//! second time, as `mitsuami-extras` builds them in Rust; `docs/
//! ARCHITECTURE.md` §4 says why, and what keeps the two alike.

// The C names: mimiCreateTextAreaROP, userData.
#![allow(non_snake_case)]

use std::ffi::{c_char, c_void};

use mitsuami_sys::plugin::{Error, Result};
use mitsuami_sys::{self as sys, Api, Extension, ok};
use sys::*;

mod api;
pub use api::*;

/// The extension, as the library hears of it.
pub static EXTENSION: Extension = Extension {
    name: c"MIMI_ROP_extras",
    version: 1,
    number: 1,
    requires: &[],
    uses: &[],
    functions: &[
        sys::function!(mimiCreateTextAreaROP),
        sys::function!(mimiSetTextAreaValueROP),
        sys::function!(mimiSetTextAreaPlaceholderROP),
        sys::function!(mimiCreateFieldWithErrorROP),
        sys::function!(mimiSetFieldErrorROP),
    ],
};

/// Called by the library that loads the plug-in: it gets the C API's
/// functions through what it's handed, and registers the extension.
///
/// # Safety
/// `loadInfo` is the loading library's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiExtensionMain(loadInfo: *const MimiExtensionLoadInfo) -> MimiResult {
    unsafe { sys::load(loadInfo, &[&EXTENSION]) }
}

/// What a column is, and the nodes in it that follow its state. Kept by
/// the column's listener (`keep`), and found again from the column.
#[derive(Clone, Copy)]
enum State {
    /// A text area's: the area, and where the platform's has no
    /// placeholder, the hint over it and its text.
    TextArea { area: MimiNode, hint: Option<(MimiNode, MimiNode)> },
    /// A field's: the field its error marks, and the message under it.
    Field { field: MimiNode, message: MimiNode },
}

/// The state of the column `column`, which its listener keeps: none on a
/// node that isn't one of extras' columns, or is gone.
fn state(column: MimiNode, what: &str) -> Result<State> {
    sys::plugin::listener_data(column, on_column)
        // SAFETY: the column's listener was added with its `State`, boxed,
        // which lives until the listener hears the column's end.
        .map(|state| unsafe { *state.cast::<State>() })
        .ok_or_else(|| Error::of("column", "kind", format!("node {} isn't an extras {what}", column.0)).about(column))
}

/// Follows `column` with `state`, which lives as long as it.
fn keep(api: &Api, column: MimiNode, state: State) -> Result<()> {
    let state = Box::into_raw(Box::new(state));
    ok(unsafe { (api.mimiAddNodeListener)(column, Some(on_column), state.cast()) })
        .inspect_err(|_| drop(unsafe { Box::from_raw(state) }))
}

/// Hears a column: its state goes with it.
unsafe extern "C" fn on_column(event: *const MimiEventDataBaseHeader, state: *mut c_void) {
    if unsafe { (*event).r#type } == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED {
        drop(unsafe { Box::from_raw(state.cast::<State>()) });
    }
}

/// Hears a text area the user types in: the hint shows while it's empty.
/// `column` is the column's handle, as the area may outlive what its
/// column kept if the app moves it.
unsafe extern "C" fn on_area(event: *const MimiEventDataBaseHeader, column: *mut c_void) {
    if unsafe { (*event).r#type } != MIMI_TYPE_EVENT_DATA_TEXT_CHANGED {
        return;
    }
    let event = unsafe { &*event.cast::<MimiEventDataTextChanged>() };
    if let Ok(State::TextArea { hint: Some((hint, _)), .. }) = state(MimiNode(column as u64), "text area") {
        // A failure here is the core's to say: there's no call to fail.
        let _ = hide(sys::api(), hint, unsafe { *event.text } != 0);
    }
}

fn hide(api: &Api, node: MimiNode, hidden: bool) -> Result<()> {
    let layout = MimiLayoutInfo { mask: MIMI_LAYOUT_HIDDEN_BIT, hidden: u32::from(hidden), ..Default::default() };
    ok(unsafe { (api.mimiSetLayout)(node, &layout) })
}

fn points(value: f32) -> MimiLength {
    MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value }
}

/// A node of `kind` in `parent`, with `user` in its events.
fn node(
    api: &Api,
    instance: MimiInstance,
    kind: MimiNodeKind,
    parent: MimiNode,
    user: *mut c_void,
) -> Result<MimiNode> {
    let info = MimiNodeCreateInfo { kind, parent, userData: user, ..Default::default() };
    let mut made = MimiNode::NULL;
    ok(unsafe { (api.mimiCreateNode)(instance, &info, &mut made) })?;
    Ok(made)
}

fn set_text(api: &Api, node: MimiNode, property: MimiTextProperty, text: &str) -> Result<()> {
    let text = sys::c_string(text);
    ok(unsafe { (api.mimiSetTextProperty)(node, property, text.as_ptr()) })
}

fn color(api: &Api, node: MimiNode, semantic: MimiSemanticColor) -> Result<()> {
    let color = MimiColor { semantic, ..Default::default() };
    ok(unsafe { (api.mimiSetColorProperty)(node, MIMI_COLOR_PROPERTY_TEXT, color) })
}

/// Whether the platform's text area shows a placeholder itself: Qt's
/// `TextArea` and XAML's `TextBox` do; macOS's text view has none in its
/// public API, GTK's none at all.
fn native(api: &Api) -> bool {
    !matches!(unsafe { (api.mimiGetToolkit)() }, MIMI_TOOLKIT_APPKIT | MIMI_TOOLKIT_GTK)
}

/// The create info at `ptr`, checked as the core checks its own: there,
/// its `type` right, nothing chained, no flags.
unsafe fn input<'a, T>(ptr: *const T, ty: MimiStructureType, name: &str) -> Result<&'a T> {
    #[repr(C)]
    struct Header {
        r#type: MimiStructureType,
        next: *const c_void,
        flags: MimiFlags64,
    }
    let info = unsafe { ptr.as_ref() }.ok_or_else(|| Error::of("createInfo", "null", "createInfo is NULL"))?;
    // SAFETY: both create infos start so.
    let header = unsafe { &*ptr.cast::<Header>() };
    if header.r#type != ty {
        return Err(Error::of("createInfo", "type", format!("createInfo.type is {}, not {name}", header.r#type)));
    }
    if !header.next.is_null() {
        return Err(Error::of("createInfo.next", "chain", "createInfo.next chains a struct, and it takes none"));
    }
    if header.flags != 0 {
        return Err(Error::of("createInfo.flags", "reserved", "createInfo.flags is reserved: 0"));
    }
    Ok(info)
}

unsafe fn out<'a, T>(ptr: *mut T, what: &str) -> Result<&'a mut T> {
    unsafe { ptr.as_mut() }.ok_or_else(|| Error::of(what, "null", format!("{what} is NULL")))
}

/// Runs `build`, which fills the column it's given; if it fails, the
/// column and what was put in it go.
fn build_in(api: &Api, column: MimiNode, build: impl FnOnce() -> Result<()>) -> Result<()> {
    build().inspect_err(|_| {
        unsafe { (api.mimiDestroyNode)(column) };
    })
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
    EXTENSION.call(c"mimiCreateTextAreaROP", instance, |api| {
        let column_out = unsafe { out(column, "column")? };
        let area_out = unsafe { out(area, "area")? };
        let info =
            unsafe { input(createInfo, MIMI_TYPE_TEXT_AREA_CREATE_INFO_ROP, "MIMI_TYPE_TEXT_AREA_CREATE_INFO_ROP")? };
        let placeholder = unsafe { sys::text(info.placeholder, "createInfo.placeholder")? };
        let value = unsafe { sys::text(info.value, "createInfo.value")? };
        // The core checks the parent as it makes the column.
        let made = node(api, instance, MIMI_NODE_KIND_CONTAINER, info.parent, info.userData)?;
        build_in(api, made, || {
            let text_area = node(api, instance, MIMI_NODE_KIND_TEXT_AREA, made, info.areaUserData)?;
            let grow = MimiLayoutInfo { mask: MIMI_LAYOUT_GROW_BIT, grow: 1.0, ..Default::default() };
            ok(unsafe { (api.mimiSetLayout)(text_area, &grow) })?;
            if !value.is_empty() {
                set_text(api, text_area, MIMI_TEXT_PROPERTY_VALUE, &value)?;
            }
            let hint = if native(api) {
                set_text(api, text_area, MIMI_TEXT_PROPERTY_PLACEHOLDER, &placeholder)?;
                None
            } else {
                // The hint starts where the area's first line does, and
                // leaves its trailing edge alone, so a long one wraps
                // inside it. Clicks pass through it to the area.
                let mut insets = MimiInsets::default();
                ok(unsafe { (api.mimiGetTextAreaInsets)(instance, &mut insets) })?;
                let over = node(api, instance, MIMI_NODE_KIND_CONTAINER, made, std::ptr::null_mut())?;
                let mut placed = MimiLayoutInfo {
                    mask: MIMI_LAYOUT_POSITION_BIT | MIMI_LAYOUT_HIDDEN_BIT,
                    position: MIMI_POSITION_ABSOLUTE,
                    hidden: u32::from(!value.is_empty()),
                    ..Default::default()
                };
                (placed.inset.top, placed.inset.start, placed.inset.end) =
                    (points(insets.top), points(insets.start), points(insets.end));
                ok(unsafe { (api.mimiSetLayout)(over, &placed) })?;
                ok(unsafe { (api.mimiSetBoolProperty)(over, MIMI_BOOL_PROPERTY_CLICK_THROUGH, MIMI_TRUE) })?;
                let text = node(api, instance, MIMI_NODE_KIND_TEXT, over, std::ptr::null_mut())?;
                set_text(api, text, MIMI_TEXT_PROPERTY_TEXT, &placeholder)?;
                color(api, text, MIMI_SEMANTIC_COLOR_PLACEHOLDER)?;
                Some((over, text))
            };
            keep(api, made, State::TextArea { area: text_area, hint })?;
            ok(unsafe { (api.mimiAddNodeListener)(text_area, Some(on_area), made.0 as *mut c_void) })?;
            *area_out = text_area;
            Ok(())
        })?;
        *column_out = made;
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
    EXTENSION.call_on(c"mimiSetTextAreaValueROP", column, |api| {
        let text = unsafe { sys::text(value, "value")? };
        match state(column, "text area")? {
            State::TextArea { area, hint } => {
                set_text(api, area, MIMI_TEXT_PROPERTY_VALUE, &text)?;
                // The app's set isn't the user's: no event says it.
                if let Some((hint, _)) = hint {
                    hide(api, hint, !text.is_empty())?;
                }
                Ok(())
            }
            State::Field { .. } => {
                Err(Error::of("column", "kind", "the column is a field's, not a text area's").about(column))
            }
        }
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
    EXTENSION.call_on(c"mimiSetTextAreaPlaceholderROP", column, |api| {
        let text = unsafe { sys::text(placeholder, "placeholder")? };
        match state(column, "text area")? {
            State::TextArea { hint: Some((_, hint)), .. } => set_text(api, hint, MIMI_TEXT_PROPERTY_TEXT, &text),
            State::TextArea { area, hint: None } => set_text(api, area, MIMI_TEXT_PROPERTY_PLACEHOLDER, &text),
            State::Field { .. } => {
                Err(Error::of("column", "kind", "the column is a field's, not a text area's").about(column))
            }
        }
    })
}

/// Whether `node` is inside `ancestor`.
fn is_under(api: &Api, node: MimiNode, ancestor: MimiNode) -> Result<bool> {
    let mut at = node;
    loop {
        let mut parent = MimiNode::NULL;
        ok(unsafe { (api.mimiGetParent)(at, &mut parent) })?;
        if parent == MimiNode::NULL {
            return Ok(false);
        }
        if parent == ancestor {
            return Ok(true);
        }
        at = parent;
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
    EXTENSION.call(c"mimiCreateFieldWithErrorROP", instance, |api| {
        let column_out = unsafe { out(column, "column")? };
        let info = unsafe {
            input(createInfo, MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP, "MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP")?
        };
        let (content, field) = (info.content, info.field);
        // Both are nodes there are: the core says if not.
        let mut kind = 0;
        ok(unsafe { (api.mimiGetNodeKind)(content, &mut kind) })?;
        ok(unsafe { (api.mimiGetNodeKind)(field, &mut kind) })?;
        if field != content && !is_under(api, field, content)? {
            return Err(Error::of("createInfo.field", "outside", "createInfo.field isn't the content or in it"));
        }
        if !matches!(kind, MIMI_NODE_KIND_TEXT_INPUT | MIMI_NODE_KIND_PASSWORD_INPUT | MIMI_NODE_KIND_TEXT_AREA) {
            return Err(Error::of("createInfo.field", "kind", "createInfo.field isn't a field that shows an error"));
        }
        let made = node(api, instance, MIMI_NODE_KIND_CONTAINER, info.parent, info.userData)?;
        build_in(api, made, || {
            let stretched = MimiLayoutInfo {
                mask: MIMI_LAYOUT_ALIGN_ITEMS_BIT | MIMI_LAYOUT_GAP_BIT,
                alignItems: MIMI_ALIGN_STRETCH,
                gap: points(2.0),
                ..Default::default()
            };
            ok(unsafe { (api.mimiSetLayout)(made, &stretched) })?;
            ok(unsafe { (api.mimiAppendChildren)(made, 1, &content) })?;
            // A line of text under the field in the error colour, as
            // GNOME's and macOS's forms have it, shown while there's one.
            let message = node(api, instance, MIMI_NODE_KIND_TEXT, made, std::ptr::null_mut())?;
            ok(unsafe { (api.mimiSetEnumProperty)(message, MIMI_ENUM_PROPERTY_TEXT_STYLE, MIMI_TEXT_STYLE_CAPTION) })?;
            color(api, message, MIMI_SEMANTIC_COLOR_ERROR)?;
            hide(api, message, true)?;
            keep(api, made, State::Field { field, message })
        })?;
        *column_out = made;
        Ok(())
    })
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
    EXTENSION.call_on(c"mimiSetFieldErrorROP", column, |api| {
        let text = unsafe { sys::text(error, "error")? };
        match state(column, "field")? {
            State::Field { field, message } => {
                set_text(api, message, MIMI_TEXT_PROPERTY_TEXT, &text)?;
                hide(api, message, text.is_empty())?;
                // The field is the app's: it may have destroyed it.
                if unsafe { (api.mimiIsNodeValid)(field) } != MIMI_FALSE {
                    set_text(api, field, MIMI_TEXT_PROPERTY_ERROR, &text)?;
                }
                Ok(())
            }
            State::TextArea { .. } => {
                Err(Error::of("column", "kind", "the column is a text area's, not a field's").about(column))
            }
        }
    })
}

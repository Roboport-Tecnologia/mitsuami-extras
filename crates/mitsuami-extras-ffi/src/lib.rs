//! mitsuami-extras' widgets as `MIMI_ROP_extras`, an extension to
//! mitsuami's C API (mitsuami-ffi's `DESIGN.md` §10), in a library of its
//! own: a plug-in, which a library that has the C API loads as the app
//! runs, and whose functions an app gets once its instance enables it.
//!
//! Its widgets are `mitsuami-extras`' own views, built on a `Ui` whose
//! operations are the C API's calls (mitsuami-calls): their nodes are made
//! with `mimiCreateNode`, so the core's functions place, size and destroy
//! them and the app hears their events. It has no core in it: the app's
//! library has the one core. `docs/ARCHITECTURE.md` §4 says how.

// The C names: mimiCreateTextAreaROP, userData.
#![allow(non_snake_case)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};

use mitsuami_calls::Calls;
use mitsuami_extras::{FieldWithError, TextAreaWithPlaceholder};
use mitsuami_model::widget::Prop;
use mitsuami_sys::plugin::{Error, Result};
use mitsuami_sys::{self as sys, Api, Extension, ok};
use mitsuami_widgets::prelude::*;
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
    instance_ending: Some(instance_ending),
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

thread_local! {
    /// Each instance's `Ui` over the calls, made as it first builds, and
    /// dropped as the instance ends (`instance_ending`).
    static UIS: RefCell<HashMap<u64, Ui>> = RefCell::default();
}

/// Hears an instance that enabled extras end, while its calls still work:
/// its `Ui` goes. What's left of it (its columns' scopes, which hold it)
/// goes as their nodes do, which they hear next. Says so to the
/// instance's debug messenger, verbosely, with how many instances' `Ui`s
/// are left.
unsafe extern "C" fn instance_ending(instance: MimiInstance) {
    // A panic is said to the instance's messenger, not unwound into the
    // library.
    sys::plugin::guard(instance, c"instance_ending", || drop_ui(instance));
}

fn drop_ui(instance: MimiInstance) {
    let (ui, left) = UIS.with(|uis| {
        let mut uis = uis.borrow_mut();
        (uis.remove(&instance.0), uis.len())
    });
    let Some(ui) = ui else { return };
    drop(ui);
    let message = std::ffi::CString::new(format!("dropped the instance's Ui; {left} left")).unwrap_or_default();
    let data = MimiDebugMessengerCallbackData {
        r#type: MIMI_TYPE_DEBUG_MESSENGER_CALLBACK_DATA,
        messageId: c"MIMI-ROP-extras-instance-ending".as_ptr(),
        functionName: c"mitsuami-extras".as_ptr(),
        message: message.as_ptr(),
        result: MIMI_SUCCESS,
        ..Default::default()
    };
    unsafe { (sys::plugin::api().mimiSubmitDebugMessage)(instance, MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT, &data) };
}

/// The `Ui` that built into `instance`, if it has one: a setter's, which
/// never makes one.
fn built_ui(instance: MimiInstance) -> Option<Ui> {
    UIS.with(|uis| uis.borrow().get(&instance.0).cloned())
}

/// The `Ui` that builds views into `instance`.
fn ui(instance: MimiInstance) -> Ui {
    UIS.with(|uis| {
        uis.borrow_mut().entry(instance.0).or_insert_with(|| Calls::start(sys::plugin::api(), instance)).clone()
    })
}

fn handle(id: NodeId) -> MimiNode {
    MimiNode(id.raw())
}

fn id(node: MimiNode) -> NodeId {
    NodeId::from_raw(node.0)
}

/// What a column is: the signals its view follows, and the scope its
/// effects live in. Kept by the column's listener (`keep`), and found
/// again from the column.
#[derive(Clone, Copy)]
enum State {
    /// A text area's: its text, which the user edits too, and its
    /// placeholder.
    TextArea { value: Signal<String>, placeholder: Signal<String>, owner: Owner },
    /// A field's: its instance, the field its error marks, and the error.
    Field { instance: MimiInstance, field: NodeId, error: Signal<Option<String>>, owner: Owner },
}

impl State {
    fn owner(self) -> Owner {
        match self {
            State::TextArea { owner, .. } | State::Field { owner, .. } => owner,
        }
    }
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

/// Hears a column: its state, and its view's effects, go with it.
/// A panic in it is said on stderr (the node, going, has no instance to
/// say it to), as unwinding into the library would abort the app.
unsafe extern "C" fn on_column(event: *const MimiEventDataBaseHeader, state: *mut c_void) {
    sys::plugin::guard(MimiInstance(0), c"the column listener", || {
        if unsafe { (*event).r#type } == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED {
            let state = unsafe { Box::from_raw(state.cast::<State>()) };
            state.owner().dispose();
        }
    });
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

/// Gives `node`'s events `user_data`, the app's.
fn tag(ui: &Ui, node: NodeId, user_data: *mut c_void) {
    ui.host::<Calls>().expect("the plug-in's Ui is the calls'").set_user_data(node, user_data);
}

/// Builds the view `make` gives into `instance`, in a scope of its own
/// that its signals are made in too, so they go with the column; its
/// column's events carry `user_data`. Then puts it in `parent` and keeps
/// the state `make` gave with it. If that fails, the column, what's in it
/// and the scope go, but `adopted`, the app's node the view holds, is taken
/// out first: it stays the app's.
fn build<V: View>(
    api: &Api,
    instance: MimiInstance,
    parent: MimiNode,
    user_data: *mut c_void,
    adopted: Option<MimiNode>,
    make: impl FnOnce(Owner) -> (V, State),
) -> Result<MimiNode> {
    // A parent that's gone fails before anything is made, or moved.
    if parent != MimiNode::NULL {
        let mut kind = 0;
        ok(unsafe { (api.mimiGetNodeKind)(parent, &mut kind) })?;
    }
    let ui = ui(instance);
    let owner = Owner::new_root();
    let (built, state) = owner.with(|| {
        let (view, state) = make(owner);
        (view.build(&ui), state)
    });
    tag(&ui, built, user_data);
    let column = handle(built);
    let placed = || {
        if parent != MimiNode::NULL {
            ok(unsafe { (api.mimiAppendChildren)(parent, 1, &column) })?;
        }
        keep(api, column, state)
    };
    placed().inspect_err(|_| {
        if let Some(adopted) = adopted {
            unsafe { (api.mimiDetachNode)(adopted) };
        }
        unsafe { (api.mimiDestroyNode)(column) };
        owner.dispose();
    })?;
    Ok(column)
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
        let made = build(api, instance, info.parent, info.userData, None, |owner| {
            let (value, placeholder) = (signal(value), signal(placeholder));
            let view = TextAreaWithPlaceholder::new(TextArea::new().bind(value), value, placeholder);
            (view, State::TextArea { value, placeholder, owner })
        })?;
        // The column's first node is the area; the hint, where there is
        // one, follows it.
        let ui = ui(instance);
        let text_area = ui.children(id(made)).first().copied();
        if let Some(text_area) = text_area {
            tag(&ui, text_area, info.areaUserData);
        }
        *column_out = made;
        *area_out = text_area.map_or(MimiNode::NULL, handle);
        Ok(())
    })
}

/// Sets a text area's text, which the user then edits: the hint shows
/// while it's empty. `column` is the one `mimiCreateTextAreaROP` made.
///
/// # Safety
/// `value` is null (no text) or a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateTextAreaROP.column
/// @param value mirrors=area.MIMI_TEXT_PROPERTY_VALUE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextAreaValueROP(column: MimiNode, value: *const c_char) -> MimiResult {
    EXTENSION.call_on(c"mimiSetTextAreaValueROP", column, |_| {
        let text = unsafe { sys::text(value, "value")? };
        match state(column, "text area")? {
            State::TextArea { value, .. } => {
                value.set(text);
                Ok(())
            }
            State::Field { .. } => {
                Err(Error::of("column", "kind", "the column is a field's, not a text area's").about(column))
            }
        }
    })
}

/// Sets a text area's placeholder, which the area holds on every
/// toolkit, as its `MIMI_TEXT_PROPERTY_PLACEHOLDER`, whether its own shows
/// it or the hint over it does.
///
/// # Safety
/// `placeholder` is null (none) or a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateTextAreaROP.column
/// @param placeholder mirrors=area.MIMI_TEXT_PROPERTY_PLACEHOLDER
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextAreaPlaceholderROP(column: MimiNode, placeholder: *const c_char) -> MimiResult {
    EXTENSION.call_on(c"mimiSetTextAreaPlaceholderROP", column, |_| {
        let text = unsafe { sys::text(placeholder, "placeholder")? };
        match state(column, "text area")? {
            State::TextArea { placeholder, .. } => {
                placeholder.set(text);
                Ok(())
            }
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

/// A node the app made, as a view: the field `FieldWithError` holds.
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
        let field = id(field);
        *column_out = build(api, instance, info.parent, info.userData, Some(content), |owner| {
            let error = signal(None::<String>);
            (FieldWithError::new(Adopt(id(content)), error), State::Field { instance, field, error, owner })
        })?;
        Ok(())
    })
}

/// Sets what's wrong with the field: shown under it, and marked on it,
/// where it reads back as the field's `MIMI_TEXT_PROPERTY_ERROR`; NULL or
/// empty: nothing.
///
/// # Safety
/// `error` is null or a NUL-terminated string.
///
/// @errors node
/// @param column made=mimiCreateFieldWithErrorROP.column
/// @param error optional mirrors=createInfo.field.MIMI_TEXT_PROPERTY_ERROR
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetFieldErrorROP(column: MimiNode, error: *const c_char) -> MimiResult {
    EXTENSION.call_on(c"mimiSetFieldErrorROP", column, |api| {
        let text = unsafe { sys::text(error, "error")? };
        match state(column, "field")? {
            State::Field { instance, field, error, .. } => {
                let text = (!text.is_empty()).then_some(text);
                error.set(text.clone());
                // The field is the app's: it may have destroyed it.
                if unsafe { (api.mimiIsNodeValid)(handle(field)) } != MIMI_FALSE
                    && let Some(ui) = built_ui(instance)
                {
                    ui.set_prop(field, Prop::Error(text));
                }
                Ok(())
            }
            State::TextArea { .. } => {
                Err(Error::of("column", "kind", "the column is a text area's, not a field's").about(column))
            }
        }
    })
}

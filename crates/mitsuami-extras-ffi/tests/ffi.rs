//! `MIMI_ROP_extras`, loaded as an app loads it: the test is a host, with
//! mitsuami and its C API in it, and the plug-in is the library the crate
//! builds, which it loads as it runs. Extras' widgets are mitsuami nodes
//! the plug-in makes in the host's `Ui` through the C API, so the core's
//! functions size and destroy them and hear their events; and they're
//! there only for an instance that enables the extension.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::{NodeId, Prop, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

// The extension's types, on the host's: the plug-in's own source.
mod sys {
    pub use mitsuami_ffi::*;
}
#[path = "../src/api.rs"]
mod api;
use api::*;

// The host's library has no extension in it: extras is loaded.
mitsuami_ffi::extensions![];

/// The plug-in's library, built now: Cargo builds a test's own crate for the tests
/// to link, and a plug-in isn't linked, so a stale one would be loaded. Cargo says
/// where it put it.
fn built() -> std::path::PathBuf {
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "--package", env!("CARGO_PKG_NAME"), "--lib", "--message-format=json"]);
    build.arg("--manifest-path").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let out = build.stderr(std::process::Stdio::inherit()).output().expect("cargo runs");
    assert!(out.status.success(), "the plug-in doesn't build");
    // The line of the library's artifact names its files: the one with the
    // platform's ending is the library.
    let report = String::from_utf8(out.stdout).expect("cargo's report is UTF-8");
    report
        .lines()
        .filter(|line| line.contains("\"compiler-artifact\"") && line.contains("\"cdylib\""))
        .flat_map(|line| line.split('"'))
        .find(|text| text.ends_with(std::env::consts::DLL_SUFFIX))
        .map(std::path::PathBuf::from)
        .expect("cargo built the plug-in's library")
}

/// Loads the plug-in, once.
fn load() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let library = built();
        assert!(library.exists(), "{} isn't built", library.display());
        let path = CString::new(library.to_str().expect("a UTF-8 path")).unwrap();
        assert_eq!(unsafe { mimiLoadExtensionLibrary(path.as_ptr()) }, MIMI_SUCCESS);
        // Loading it again does nothing.
        assert_eq!(unsafe { mimiLoadExtensionLibrary(path.as_ptr()) }, MIMI_SUCCESS);
    });
}

/// The plug-in's functions, as an instance that enabled it finds them.
#[derive(Clone, Copy)]
struct Extras {
    create_text_area: unsafe extern "C" fn(
        MimiInstance,
        *const MimiTextAreaCreateInfoROP,
        *mut MimiNode,
        *mut MimiNode,
    ) -> MimiResult,
    set_value: unsafe extern "C" fn(MimiNode, *const c_char) -> MimiResult,
    set_placeholder: unsafe extern "C" fn(MimiNode, *const c_char) -> MimiResult,
    create_field:
        unsafe extern "C" fn(MimiInstance, *const MimiFieldWithErrorCreateInfoROP, *mut MimiNode) -> MimiResult,
    set_error: unsafe extern "C" fn(MimiNode, *const c_char) -> MimiResult,
}

impl Extras {
    fn of(instance: MimiInstance) -> Extras {
        /// The function named, as the type the header gives it.
        fn find<F: Copy>(instance: MimiInstance, name: &CStr) -> F {
            let mut found: PFN_mimiVoidFunction = None;
            assert_eq!(unsafe { mimiGetInstanceProcAddr(instance, name.as_ptr(), &mut found) }, MIMI_SUCCESS);
            let found = found.expect("found");
            assert_eq!(std::mem::size_of::<F>(), std::mem::size_of_val(&found));
            unsafe { std::mem::transmute_copy(&found) }
        }
        Extras {
            create_text_area: find(instance, c"mimiCreateTextAreaROP"),
            set_value: find(instance, c"mimiSetTextAreaValueROP"),
            set_placeholder: find(instance, c"mimiSetTextAreaPlaceholderROP"),
            create_field: find(instance, c"mimiCreateFieldWithErrorROP"),
            set_error: find(instance, c"mimiSetFieldErrorROP"),
        }
    }
}

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe fn c_text(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into()
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    let heard = unsafe {
        match (*event).r#type {
            MIMI_TYPE_EVENT_DATA_TEXT_CHANGED => {
                let e = &*(event as *const MimiEventDataTextChanged);
                format!("changed {} {}", c_text(e.nodeUserData as *const c_char), c_text(e.text))
            }
            _ => return,
        }
    };
    HEARD.with(|h| h.borrow_mut().push(heard));
}

static MESSAGES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// What the plug-in said as instances ended.
static ENDINGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

unsafe extern "C" fn on_message(
    severity: MimiDebugMessageSeverityFlags,
    data: *const MimiDebugMessengerCallbackData,
    _user: *mut c_void,
) {
    let data = unsafe { &*data };
    let id = unsafe { c_text(data.messageId) };
    if id == "MIMI-ROP-extras-instance-ending" {
        ENDINGS.lock().unwrap().push(unsafe { c_text(data.message) });
    }
    // The rest are the mistakes and gaps the tests look for, as a
    // messenger hears them by default.
    if severity & (MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT | MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT) != 0 {
        MESSAGES.lock().unwrap().push(id);
    }
}

fn last_id() -> String {
    MESSAGES.lock().unwrap().pop().unwrap_or_default()
}

/// The widgets are extras' views built on the C API's calls: nothing they
/// do may be something the calls can't carry.
fn no_gaps() {
    assert!(!MESSAGES.lock().unwrap().iter().any(|id| id == "MIMI-calls-gap"), "the calls left a gap");
}

/// An instance driving the test's `Ui`, with extras enabled or not.
struct Instance(MimiInstance);

impl Instance {
    fn attach(ui: &Ui, extras: bool) -> Instance {
        load();
        let messenger = MimiDebugMessengerCreateInfo {
            r#type: MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
            next: std::ptr::null(),
            // Every severity: the plug-in says verbosely that an instance's
            // Ui went.
            messageSeverities: MIMI_DEBUG_MESSAGE_SEVERITY_VERBOSE_BIT
                | MIMI_DEBUG_MESSAGE_SEVERITY_INFO_BIT
                | MIMI_DEBUG_MESSAGE_SEVERITY_WARNING_BIT
                | MIMI_DEBUG_MESSAGE_SEVERITY_ERROR_BIT,
            pfnUserCallback: Some(on_message),
            userData: std::ptr::null_mut(),
        };
        let names = [MIMI_ROP_EXTRAS_NAME.as_ptr()];
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: (&messenger as *const MimiDebugMessengerCreateInfo).cast(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Extras".as_ptr(),
                name: c"Extras".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: u32::from(extras),
            enabledExtensionNames: names.as_ptr(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        Instance(instance)
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.0), MIMI_SUCCESS);
    }
}

const MIMI_ROP_EXTRAS_NAME: &CStr = c"MIMI_ROP_extras";

/// A node the C API made, mounted as a view.
struct Adopt(MimiNode);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        NodeId::from_raw(self.0.0)
    }
}

fn node(instance: &Instance, kind: MimiNodeKind) -> MimiNode {
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        text: std::ptr::null(),
    };
    let mut made = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut made) }, MIMI_SUCCESS);
    made
}

/// A text property as C reads it back, as a binding does.
fn text_property(node: MimiNode, property: MimiTextProperty) -> String {
    let mut count = 0;
    assert_eq!(unsafe { mimiGetTextProperty(node, property, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    let mut buffer = vec![0 as c_char; count as usize];
    assert_eq!(unsafe { mimiGetTextProperty(node, property, count, &mut count, buffer.as_mut_ptr()) }, MIMI_SUCCESS);
    unsafe { c_text(buffer.as_ptr()) }
}

fn set_label(node: MimiNode, text: &CStr) {
    assert_eq!(unsafe { mimiSetTextProperty(node, MIMI_TEXT_PROPERTY_A11Y_LABEL, text.as_ptr()) }, MIMI_SUCCESS);
}

/// Whether the toolkit's own text area shows the placeholder: the
/// library's, which the plug-in asks of it.
fn native() -> bool {
    !matches!(mimiGetToolkit(), MIMI_TOOLKIT_APPKIT | MIMI_TOOLKIT_GTK | MIMI_TOOLKIT_WIN32)
}

fn text_area_info() -> MimiTextAreaCreateInfoROP {
    MimiTextAreaCreateInfoROP {
        r#type: MIMI_TYPE_TEXT_AREA_CREATE_INFO_ROP,
        next: std::ptr::null(),
        flags: 0,
        parent: MimiNode::NULL,
        userData: c"column".as_ptr() as *mut c_void,
        areaUserData: c"area".as_ptr() as *mut c_void,
        placeholder: c"Commit message".as_ptr(),
        value: std::ptr::null(),
    }
}

#[mitsuami_test::test]
async fn a_text_area_shows_its_placeholder_while_empty(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let (mut column, mut area) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_SUCCESS
    );
    let mut sized = MimiLayoutInfo {
        r#type: MIMI_TYPE_LAYOUT_INFO,
        mask: MIMI_LAYOUT_WIDTH_BIT | MIMI_LAYOUT_HEIGHT_BIT,
        ..unsafe { std::mem::zeroed() }
    };
    sized.width = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 240.0 };
    sized.height = MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value: 120.0 };
    assert_eq!(unsafe { mimiSetLayout(column, &sized) }, MIMI_SUCCESS);
    set_label(area, c"Message");
    app.mount(move || Adopt(column));
    app.expect(by_label("Message")).to_be_visible().await;

    // The area holds it on every toolkit: its setter mirrors it.
    let hint = |text: &str| {
        assert!(app.ui().props(NodeId::from_raw(area.0)).contains(&Prop::Placeholder(text.into())));
        assert_eq!(text_property(area, MIMI_TEXT_PROPERTY_PLACEHOLDER), text);
    };
    hint("Commit message");
    if !native() {
        app.expect(by_text("Commit message")).to_be_visible().await;
    }

    // The user's typing is the text area's, its events carrying its data,
    // and hides the hint.
    app.get_by_label("Message").fill("Fix").await;
    assert_eq!(HEARD.with(|h| h.borrow().last().cloned()), Some("changed area Fix".into()));
    if !native() {
        app.expect(by_text("Commit message")).to_be_hidden().await;
    }

    // The app's value: emptied, the hint is back.
    assert_eq!(unsafe { (extras.set_value)(column, c"".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert!(app.ui().props(NodeId::from_raw(area.0)).contains(&Prop::Value(String::new())));
    if !native() {
        app.expect(by_text("Commit message")).to_be_visible().await;
    }
    assert_eq!(unsafe { (extras.set_placeholder)(column, c"Describe it".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    hint("Describe it");
    if !native() {
        app.expect(by_text("Describe it")).to_be_visible().await;
    }

    // A column of another kind isn't a text area's; destroyed with the
    // core's function, it's gone for extras' too.
    no_gaps();
    assert_eq!(unsafe { (extras.set_value)(area, c"x".as_ptr()) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(last_id(), "MIMI-SetTextAreaValueROP-column-kind");
    assert_eq!(mimiDestroyNode(column), MIMI_SUCCESS);
    assert_eq!(unsafe { (extras.set_value)(column, c"x".as_ptr()) }, MIMI_ERROR_HANDLE_INVALID);
}

/// A field's error marks the field and shows under it, and goes when
/// cleared.
#[mitsuami_test::test]
async fn a_field_shows_its_error_while_it_has_one(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let field = node(&instance, MIMI_NODE_KIND_TEXT_INPUT);
    set_label(field, c"Name");
    let info = MimiFieldWithErrorCreateInfoROP {
        r#type: MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP,
        next: std::ptr::null(),
        flags: 0,
        parent: MimiNode::NULL,
        userData: std::ptr::null_mut(),
        content: field,
        field,
    };
    let mut column = MimiNode::NULL;
    assert_eq!(unsafe { (extras.create_field)(instance.0, &info, &mut column) }, MIMI_SUCCESS);
    let mut parent = MimiNode::NULL;
    assert_eq!(unsafe { mimiGetParent(field, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, column, "the field moved into the column");
    app.mount(move || Adopt(column));
    app.settle().await;
    let error = || {
        app.ui().props(NodeId::from_raw(field.0)).iter().find_map(|p| match p {
            Prop::Error(e) => Some(e.clone()),
            _ => None,
        })
    };

    assert_eq!(unsafe { (extras.set_error)(column, c"Too short".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(error(), Some(Some("Too short".to_string())));
    // Where the setter mirrors it: the field's own error.
    assert_eq!(text_property(field, MIMI_TEXT_PROPERTY_ERROR), "Too short");
    app.expect(by_text("Too short")).to_be_visible().await;
    assert_eq!(unsafe { (extras.set_error)(column, std::ptr::null()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(error().flatten(), None);
    assert_eq!(text_property(field, MIMI_TEXT_PROPERTY_ERROR), "");
    app.expect(by_text("Too short")).to_be_hidden().await;
    no_gaps();

    // Only a field shows an error.
    let text = node(&instance, MIMI_NODE_KIND_TEXT);
    let info = MimiFieldWithErrorCreateInfoROP { content: text, field: text, ..info };
    assert_eq!(unsafe { (extras.create_field)(instance.0, &info, &mut column) }, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(last_id(), "MIMI-CreateFieldWithErrorROP-createInfo-field-kind");
}

/// The library lists extras once it's loaded, and an instance has its
/// functions only once it enables it.
#[mitsuami_test::test]
async fn extras_is_there_only_when_enabled(app: TestApp) {
    load();
    let mut count = 0;
    assert_eq!(unsafe { mimiEnumerateInstanceExtensionProperties(0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
    assert_eq!(count, 1);

    // Its functions, from an instance that has them.
    let extras = Extras::of(Instance::attach(app.ui(), true).0);

    let instance = Instance::attach(app.ui(), false);
    let (mut column, mut area) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_ERROR_FUNCTION_UNSUPPORTED
    );
    assert_eq!(last_id(), "MIMI-CreateTextAreaROP-not-enabled");
    let mut found: PFN_mimiVoidFunction = None;
    let name = c"mimiCreateTextAreaROP";
    assert_eq!(
        unsafe { mimiGetInstanceProcAddr(instance.0, name.as_ptr(), &mut found) },
        MIMI_ERROR_FUNCTION_UNSUPPORTED
    );
    drop(instance);

    let instance = Instance::attach(app.ui(), true);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_SUCCESS
    );
}

/// An instance's `Ui` over the calls goes as the instance ends, before its
/// nodes do: the plug-in keeps none for an instance that's gone. Its
/// widgets, in a window that's open, stay in the host's tree.
#[mitsuami_test::test]
async fn an_instance_s_ui_goes_with_it(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let (mut column, mut area) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_SUCCESS
    );
    set_label(area, c"Message");
    app.mount(move || Adopt(column));
    app.expect(by_label("Message")).to_be_visible().await;

    let before = ENDINGS.lock().unwrap().len();
    drop(instance);
    {
        let endings = ENDINGS.lock().unwrap();
        assert_eq!(endings.len(), before + 1, "the plug-in heard its instance end once");
        assert_eq!(endings.last().map(String::as_str), Some("dropped the instance's Ui; 0 left"));
    }
    app.settle().await;
    app.expect(by_label("Message")).to_be_visible().await;
}

/// As an instance's run ends with its windows open (`mimiRequestExit`),
/// the plug-in hears it once, as the run loop decides to end, before the
/// windows come down: its `Ui` goes then, and not again at the run's end
/// or the instance's.
#[mitsuami_test::test]
async fn a_run_s_end_drops_the_instance_s_ui(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let (mut column, mut area) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_SUCCESS
    );
    set_label(area, c"Message");
    app.mount(move || Adopt(column));
    app.expect(by_label("Message")).to_be_visible().await;

    let before = ENDINGS.lock().unwrap().len();
    assert_eq!(mimiRequestExit(instance.0), MIMI_SUCCESS);
    assert!(mitsuami::core::UiCore::core(app.ui()).should_end(), "as the backend asks after its turn");
    {
        let endings = ENDINGS.lock().unwrap();
        assert_eq!(endings.len(), before + 1, "told as the run loop decides to end");
        assert_eq!(endings.last().map(String::as_str), Some("dropped the instance's Ui; 0 left"));
    }
    assert_eq!(mitsuami_ffi::host::detach(instance.0), MIMI_SUCCESS);
    drop(instance);
    assert_eq!(ENDINGS.lock().unwrap().len(), before + 1, "told once");
}

/// A field whose column can't be placed (its parent is gone) is the app's
/// as before: the failed call leaves it, and makes nothing.
#[mitsuami_test::test]
async fn a_failed_field_leaves_the_app_s_field(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let field = node(&instance, MIMI_NODE_KIND_TEXT_INPUT);
    let gone = node(&instance, MIMI_NODE_KIND_CONTAINER);
    assert_eq!(mimiDestroyNode(gone), MIMI_SUCCESS);
    let info = MimiFieldWithErrorCreateInfoROP {
        r#type: MIMI_TYPE_FIELD_WITH_ERROR_CREATE_INFO_ROP,
        next: std::ptr::null(),
        flags: 0,
        parent: gone,
        userData: std::ptr::null_mut(),
        content: field,
        field,
    };
    let mut column = MimiNode::NULL;
    assert_eq!(unsafe { (extras.create_field)(instance.0, &info, &mut column) }, MIMI_ERROR_HANDLE_INVALID);
    assert_eq!(column, MimiNode::NULL, "nothing made");
    assert_ne!(mimiIsNodeValid(field), MIMI_FALSE, "the app's field is still there");
    let mut parent = MimiNode(1);
    assert_eq!(unsafe { mimiGetParent(field, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, MimiNode::NULL, "and where it was");

    // Its column can't go in the field it holds either: the field is
    // taken back out before the column goes.
    let info = MimiFieldWithErrorCreateInfoROP { parent: field, ..info };
    assert_ne!(unsafe { (extras.create_field)(instance.0, &info, &mut column) }, MIMI_SUCCESS);
    assert_ne!(mimiIsNodeValid(field), MIMI_FALSE, "the app's field is still there");
    assert_eq!(unsafe { mimiGetParent(field, &mut parent) }, MIMI_SUCCESS);
    assert_eq!(parent, MimiNode::NULL, "and in no column");
}

/// Extras' functions run on the instance's thread alone, as the core's do:
/// its widgets' state is that thread's. On another, they're refused before
/// they do anything.
#[mitsuami_test::test]
async fn another_thread_is_refused(app: TestApp) {
    let instance = Instance::attach(app.ui(), true);
    let extras = Extras::of(instance.0);
    let (mut column, mut area) = (MimiNode::NULL, MimiNode::NULL);
    assert_eq!(
        unsafe { (extras.create_text_area)(instance.0, &text_area_info(), &mut column, &mut area) },
        MIMI_SUCCESS
    );
    let on = instance.0;
    let (created, made, set) = std::thread::spawn(move || {
        let (mut made, mut made_area) = (MimiNode::NULL, MimiNode::NULL);
        let created = unsafe { (extras.create_text_area)(on, &text_area_info(), &mut made, &mut made_area) };
        let set = unsafe { (extras.set_value)(column, c"from elsewhere".as_ptr()) };
        (created, made, set)
    })
    .join()
    .expect("the other thread ends");
    assert_eq!(created, MIMI_ERROR_WRONG_THREAD);
    assert_eq!(made, MimiNode::NULL, "nothing made");
    assert_eq!(set, MIMI_ERROR_WRONG_THREAD);
    assert_eq!(text_property(area, MIMI_TEXT_PROPERTY_VALUE), "", "nothing set");
}

mitsuami_test::main!();

//! What `MIMI_ROP_extras` adds to the C API's types: its create infos and
//! their structure types. On the C API's own types, which the plug-in
//! takes from mitsuami-sys and its tests from mitsuami-ffi.

// The C names: userData.
#![allow(non_snake_case)]

use std::ffi::{c_char, c_void};

use crate::sys::{MimiFlags64, MimiNode, MimiStructureType};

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
    /// What shows while it's empty; NULL: nothing.
    pub placeholder: *const c_char,
    /// Its text to start with; NULL: none.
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
    /// The node the column is appended to as it's made; `MIMI_NULL_HANDLE`:
    /// in no tree yet.
    ///
    /// @optional
    pub parent: MimiNode,
    /// Given back in the column's events.
    pub userData: *mut c_void,
    /// What goes in the column: the field, or a row with it. It moves
    /// there from wherever it was.
    ///
    /// @reparents column
    pub content: MimiNode,
    /// The field the error marks, a text input, a password input or a text
    /// area: `content` itself, or a node in it.
    pub field: MimiNode,
}

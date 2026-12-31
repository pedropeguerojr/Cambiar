//! The Mac's own settings: what Cambiar remembers between launches, and Reduce Motion.

use coffee::class;
use coffee::sel;
use coffee::sys::objc::{send, Id};
use coffee::sys::{nsstring, string_from};

fn defaults() -> Id {
    // SAFETY: a class method without arguments.
    unsafe { class!("NSUserDefaults").send(sel!("standardUserDefaults"), ()) }
}

pub fn saved_flag(key: &str) -> bool {
    // SAFETY: NSUserDefaults with its documented types.
    unsafe { send(defaults(), sel!("boolForKey:"), (nsstring(key),)) }
}

pub fn save_flag(key: &str) {
    // SAFETY: as above.
    unsafe { send(defaults(), sel!("setBool:forKey:"), (true, nsstring(key))) }
}

/// Empty when nothing was saved.
pub fn saved_text(key: &str) -> String {
    // SAFETY: as above.
    let text: Id = unsafe { send(defaults(), sel!("stringForKey:"), (nsstring(key),)) };
    if text.is_null() { String::new() } else { string_from(text) }
}

pub fn save_text(key: &str, text: &str) {
    // SAFETY: as above.
    unsafe { send(defaults(), sel!("setObject:forKey:"), (nsstring(text), nsstring(key))) }
}

/// Whether Reduce Motion is on.
pub fn still() -> bool {
    // SAFETY: NSWorkspace with its documented types.
    unsafe {
        let workspace: Id = class!("NSWorkspace").send(sel!("sharedWorkspace"), ());
        send(workspace, sel!("accessibilityDisplayShouldReduceMotion"), ())
    }
}

//! pob-core as WebAssembly for the browser (dev mode now, the hosted web version later).
//!
//! Deliberately tool-free: a tiny C ABI instead of wasm-bindgen. JS writes UTF-8 into
//! memory from `alloc`, calls `call`, then reads the reply from `out_ptr`/`out_len`.

use pob_core::session::{Session, leak_game_data};
use std::cell::RefCell;

thread_local! {
    static SESSION: RefCell<Option<Session<'static>>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_out(s: String) {
    OUT.with(|o| *o.borrow_mut() = s.into_bytes());
}

/// # Safety
/// `ptr..ptr+len` must be memory previously returned by `alloc` and filled with UTF-8.
unsafe fn read(ptr: *mut u8, len: usize) -> String {
    if len == 0 {
        return String::new();
    }
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    String::from_utf8(bytes).unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[unsafe(no_mangle)]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

/// Start a session from the stored build list: JSON `{ index, builds: { id: json }, legacy }`
/// (empty for none).
///
/// # Safety
/// See `read`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn init(saved_ptr: *mut u8, saved_len: usize) {
    let saved = unsafe { read(saved_ptr, saved_len) };
    let data = leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let stored = serde_json::from_str(&saved).unwrap_or_default();
    let s = Session::open(data, stored);
    SESSION.with(|cell| *cell.borrow_mut() = Some(s));
}

/// Run a command. Returns 0 = ok (reply in out), 1 = ok and the build changed, 2 = error
/// (message in out).
///
/// # Safety
/// See `read`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(cmd_ptr: *mut u8, cmd_len: usize, args_ptr: *mut u8, args_len: usize) -> u32 {
    let cmd = unsafe { read(cmd_ptr, cmd_len) };
    let args = pob_core::session::parse_args(&unsafe { read(args_ptr, args_len) });
    SESSION.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(s) = guard.as_mut() else {
            set_out("session not initialised".into());
            return 2;
        };
        match s.call(&cmd, &args) {
            Ok(r) => {
                set_out(r.json);
                u32::from(r.changed)
            }
            Err(e) => {
                set_out(e);
                2
            }
        }
    })
}

/// What the host should store now (into out): JSON `[[key, text or null], ...]`.
#[unsafe(no_mangle)]
pub extern "C" fn take_writes() {
    let w = SESSION.with(|cell| cell.borrow_mut().as_mut().map(|s| s.take_writes()).unwrap_or_default());
    set_out(serde_json::to_string(&w).unwrap_or_default());
}

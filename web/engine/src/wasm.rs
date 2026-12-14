//! Single-thread UTF-8 mailbox: Rust owns both buffers. Copy immediately after
//! reserve() / execute(), because their next invocation may grow guest memory.
use super::{MAX_INPUT, Session};
use std::cell::RefCell;
#[derive(Default)]
struct Mailbox {
    input: Vec<u8>,
    output: Vec<u8>,
    session: Session,
}
thread_local! {static BOX:RefCell<Mailbox>=RefCell::default();}
#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    BOX.with_borrow_mut(|b| {
        b.input.clear();
        if len > MAX_INPUT {
            return std::ptr::null_mut();
        }
        b.input.resize(len, 0);
        b.input.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn execute() -> *const u8 {
    BOX.with_borrow_mut(|b| {
        let reply = b.session.request(&b.input);
        b.output.clear();
        serde_json::to_writer(&mut b.output, &reply).expect("in-memory mailbox");
        b.output.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn size() -> usize {
    BOX.with_borrow(|b| b.output.len())
}

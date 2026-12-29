//! The native stack under a call into a plugin.
//!
//! WebAssembly may use [`WASM`] bytes of the calling thread's stack before a call traps. A thread
//! with less than that ends the process instead: its own stack is over first. So every call goes
//! through [`with_room_for`], which measures what the thread has left, runs the call where it is
//! when that is enough, and else on a thread of its own.

use std::cell::Cell;
use std::thread::{Builder, Scope, ScopedJoinHandle};

/// The most native stack WebAssembly may use in one call, by default.
pub(crate) const WASM: usize = 8 << 20;

/// What a call needs beyond the plugin's own stack: the host's frames that answer the plugin's
/// questions, which run on top of it.
const HOST: usize = 4 << 20;

/// What a thread made for calls has beyond the room of one call: the caller may use this much
/// before a call no longer fits, such as a check whose question runs a generator.
const SPARE: usize = 4 << 20;

thread_local! {
    /// The lowest address of this thread's stack; `None` for a thread not made here, whose size is
    /// not known.
    static FLOOR: Cell<Option<usize>> = const { Cell::new(None) };
}

/// An address in the stack frame of the caller, or just below it: stacks grow down.
#[inline(never)]
fn here() -> usize {
    let mark = 0_u8;
    std::ptr::from_ref(std::hint::black_box(&mark)).addr()
}

/// Starts a thread in `scope` with room for calls whose WebAssembly may use `wasm` bytes of stack.
///
/// # Errors
/// The thread cannot start.
pub(crate) fn spawn<'scope, T: Send + 'scope>(
    scope: &'scope Scope<'scope, '_>,
    wasm: usize,
    work: impl FnOnce() -> T + Send + 'scope,
) -> std::io::Result<ScopedJoinHandle<'scope, T>> {
    let size = wasm + HOST + SPARE;
    Builder::new()
        .name("gate-call".to_owned())
        .stack_size(size)
        .spawn_scoped(scope, move || {
            FLOOR.set(Some(here().saturating_sub(size)));
            work()
        })
}

/// Runs `work`, which calls into a plugin whose WebAssembly may use `wasm` bytes of stack, where
/// that much is left: on this thread, or on one of its own. A panic of `work` goes on in the
/// caller.
///
/// # Errors
/// The thread cannot start.
pub(crate) fn with_room_for<T: Send>(
    wasm: usize,
    work: impl FnOnce() -> T + Send,
) -> std::io::Result<T> {
    let fits = FLOOR
        .get()
        .is_some_and(|floor| here().saturating_sub(floor) >= wasm + HOST);
    if fits {
        return Ok(work());
    }
    std::thread::scope(|scope| {
        let thread = spawn(scope, wasm, work)?;
        Ok(thread
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}

/// Runs `work` on a thread with room for calls into plugins: the calls it makes there need no
/// thread of their own. Without it every call still has its room, at the cost of a thread each.
/// A panic of `work` goes on in the caller.
///
/// # Errors
/// The thread cannot start.
pub fn with_room<T: Send>(work: impl FnOnce() -> T + Send) -> std::io::Result<T> {
    with_room_for(WASM, work)
}

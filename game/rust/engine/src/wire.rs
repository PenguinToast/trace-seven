use std::cell::RefCell;
use std::panic::catch_unwind;
use std::slice;

thread_local! {
    static REPLY: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn dispatch(rule: u32, data: &[u8]) -> serde_json::Result<Vec<u8>> {
    match rule {
        1 => crate::turns::run(data),
        3 => crate::reactions::run(data),
        4 => crate::turns::discard(data),
        5 => crate::choices::plan(data),
        6 => crate::choices::batch(data),
        7 => crate::timeline::plan(data),
        8 => crate::timeline::command::plan(data),
        9 => crate::timeline::append::plan(data),
        10 => serde_json::to_vec(&trace7_formats::valid(data)),
        _ => Err(serde::de::Error::custom("unknown rule")),
    }
}

/// # Safety
/// The worker supplies a readable slice for this synchronous call. No
/// pointers into worker-owned memory survive. Zero is a protocol error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_rule(rule: u32, data: *const u8, len: u32) -> u32 {
    if data.is_null() || len == 0 || len as usize > isize::MAX as usize {
        return 0;
    }
    let input = unsafe { slice::from_raw_parts(data, len as usize) };
    catch_unwind(|| {
        let Ok(out) = dispatch(rule, input) else {
            return 0;
        };
        let Ok(size) = u32::try_from(out.len()) else {
            return 0;
        };
        REPLY.set(out);
        size
    })
    .unwrap_or(0)
}

/// The buffer remains readable until this thread submits its next rule.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_rule_result() -> *const u8 {
    REPLY.with_borrow(|data| data.as_ptr())
}

/// # Safety
/// The worker lends a buffer containing the key followed by the optional
/// selection for this call. No game state or references to it are retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_board_move(
    runner: u32,
    data: *const u8,
    key_len: u32,
    len: u32,
) -> i32 {
    if data.is_null() || key_len > len || len as usize > isize::MAX as usize {
        return -1;
    }
    let data = unsafe { slice::from_raw_parts(data, len as usize) };
    let (key, plan) = data.split_at(key_len as usize);
    catch_unwind(|| trace7_command::board_move::parse(runner != 0, key, plan)).unwrap_or(-1)
}

// Keep all raw pointers, panics and buffer lifetimes out of the rules.
// Payments use specific rejection codes. AI and card previews return zero
// to delegate an unsupported query to their checked reference paths.
macro_rules! kernel {
    ($name:ident, $module:ident, $rejected:expr) => {
        /// # Safety
        /// The calling worker lends exclusive access to an initialized
        /// Float64Array of at least `len` elements for this synchronous call.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(op: u32, words: *mut f64, len: u32) -> u32 {
            if words.is_null()
                || !words.is_aligned()
                || len as usize > isize::MAX as usize / size_of::<f64>()
            {
                return $rejected;
            }
            catch_unwind(|| {
                let words = unsafe { slice::from_raw_parts_mut(words, len as usize) };
                crate::$module::execute(op, words)
            })
            .unwrap_or($rejected)
        }
    };
}

kernel!(trace7_access, access, 1);
kernel!(trace7_actions, actions, 1);
kernel!(trace7_ai, ai, 0);
kernel!(trace7_breakers, breakers, 1);
kernel!(trace7_cards, cards, 0);
kernel!(trace7_outcomes, outcomes, 1);
kernel!(trace7_payments, payments, crate::payments::INVALID);
kernel!(trace7_reactions, reactions, 1);
kernel!(trace7_resources, resources, 1);
kernel!(trace7_run, run, 1);

//! Synchronous, thread-confined Bun bridge. Never unwind into the JS runtime,
//! expose a partially written response or retain pointers to JS buffers.
use crate::{Branch, Purpose, reader::Error};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Decode one packed row for a trusted worker without advancing a branch.
/// Return the JSON byte length or zero. Never expose a partial row.
///
/// # Safety
/// The caller provides a readable input of `len` bytes and an exclusively
/// writable output of `capacity` bytes, both valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_archive_unpack(
    input: *const u8,
    len: u32,
    output: *mut u8,
    capacity: u32,
) -> u32 {
    if input.is_null()
        || output.is_null()
        || len == 0
        || len as usize > crate::MAX_BYTES
        || capacity == 0
        || capacity as usize > crate::MAX_BYTES
    {
        return 0;
    }
    catch_unwind(|| {
        // SAFETY: the caller guarantees the full input is readable.
        let frame = unsafe { std::slice::from_raw_parts(input, len as usize) };
        if !matches!(frame, [b'T', b'7', 4 | 5, ..]) {
            return 0;
        }
        let Ok(node) = crate::Reader::new().inflate(frame) else {
            return 0;
        };
        let mut bytes = Vec::with_capacity(frame.len().min(capacity as usize));
        node.write(&mut bytes);
        if bytes.len() > capacity as usize {
            return 0;
        }
        // SAFETY: the local vector is disjoint from the caller's buffer
        // and the byte count is bounded by its declared capacity.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()) };
        bytes.len() as u32
    })
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn trace7_archive_open(viewer: u8) -> *mut Branch {
    let purpose = match viewer {
        0 => Purpose::Recover,
        1 | 2 | 4 => Purpose::Playback { viewer_bit: viewer },
        _ => return std::ptr::null_mut(),
    };
    catch_unwind(|| Box::into_raw(Box::new(Branch::new(purpose)))).unwrap_or_default()
}

/// # Safety
/// The calling thread exclusively owns a live branch and a readable input
/// buffer of `len` bytes. After any nonpositive result only close is valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_archive_read(
    branch: *mut Branch,
    input: *const u8,
    len: u32,
    last: u8,
) -> i32 {
    if branch.is_null() || input.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the caller guarantees both borrows for this call.
        let branch = unsafe { &mut *branch };
        let input = unsafe { std::slice::from_raw_parts(input, len as usize) };
        match branch.batch(input, last != 0) {
            Ok(bytes) => bytes.len() as i32,
            Err(Error::Invalid | Error::MissingRevision) => 0,
            Err(Error::Unsupported) => -1,
            Err(Error::MissingPerspective) => -2,
        }
    }))
    .unwrap_or(0)
}

/// # Safety
/// Borrow the response of a successful read on the calling thread until
/// the next read or close, whichever comes first.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_archive_response(branch: *const Branch) -> *const u8 {
    unsafe { (*branch).output.as_ptr() }
}

/// # Safety
/// Give back the unique branch from `trace7_archive_open` exactly once,
/// after all borrows have ended, on the thread that opened it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_archive_close(branch: *mut Branch) {
    if !branch.is_null() {
        drop(unsafe { Box::from_raw(branch) });
    }
}

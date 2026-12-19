//! In-process transport benchmark. The executable remains the reference.
//! Build with cargo build --release --manifest-path bench/rust/bridge/Cargo.toml.
#![cfg_attr(not(test), allow(dead_code))]

// Reuse the exact executable's parser, registration handling and worker loop.
// Compile its unit tests only in their original target.
#[cfg(not(test))]
include!("../src/main.rs");

#[cfg(not(test))]
mod bridge {
    use super::{Workload, policy};
    use std::cell::RefCell;
    use std::io::{Error, Read, Result, Write};
    use std::panic::catch_unwind;

    type Exchange = extern "C" fn(*const u8, usize, *mut u8, usize) -> i32;

    struct Output<'a>(&'a RefCell<Vec<u8>>, Exchange);
    struct Input<'a>(&'a RefCell<Vec<u8>>);

    impl Write for Output<'_> {
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            let mut reply = self.0.borrow_mut();
            if !reply.is_empty() || bytes.len() < 16 {
                return Err(Error::other("Invalid frame order"));
            }
            let size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
            let rows = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
            if size > 1 << 29 || size + 16 != bytes.len() || rows > 65536 {
                return Err(Error::other("Invalid policy frame"));
            }
            reply.resize(4 * rows, 0);
            if (self.1)(bytes.as_ptr(), bytes.len(), reply.as_mut_ptr(), reply.len()) != 0 {
                return Err(Error::other("Policy consumer cancelled"));
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    impl Read for Input<'_> {
        fn read(&mut self, out: &mut [u8]) -> Result<usize> {
            let mut reply = self.0.borrow_mut();
            if out.is_empty() || out.len() != reply.len() {
                return Err(Error::other("Invalid policy answer length"));
            }
            out.copy_from_slice(&reply);
            reply.clear();
            Ok(out.len())
        }
    }

    /// Run one provisional batch. The caller must still independently audit all games.
    ///
    /// # Safety
    /// The workload must remain readable for `len` bytes throughout the call.
    /// The callback must not unwind. It may read the frame and write the
    /// exact answer extent synchronously. Neither pointer may escape.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn trace7_shadow_v1(
        input: *const u8,
        len: usize,
        exchange: Option<Exchange>,
    ) -> i32 {
        let Some(exchange) = exchange else { return 1 };
        if input.is_null() || len == 0 || len > 64 << 20 {
            return 1;
        }
        catch_unwind(|| {
            // SAFETY: the caller owns the input for the duration of this call.
            let raw = unsafe { std::slice::from_raw_parts(input, len) };
            let Ok(spec) = serde_json::from_slice::<Workload>(raw) else {
                return 2;
            };
            if spec.mode != "policy" || spec.warmup != 0 {
                return 2;
            }
            let Ok(pairs) = spec.provisional_pairs() else {
                return 2;
            };
            let answers = RefCell::new(Vec::new());
            match policy::stream(
                &spec,
                &pairs,
                true,
                Input(&answers),
                Output(&answers, exchange),
            ) {
                Ok(()) => 0,
                Err(_) => 3,
            }
        })
        .unwrap_or(4)
    }
}

//! Deterministic copy handles, shuffled order and decision credentials.
//! The training simulator shares the random stream and pile transitions.
mod ffi;
mod keys;
mod opening;
pub use keys::{HANDLE, handles};

/// Domain-separated MACs for Rust-only saves and match capabilities.
/// Frame all parts individually so their boundaries cannot be moved.
pub fn tag(key: &[u8], purpose: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key).expect("HMAC accepts any key");
    mac.update(b"trace7/native/v1\0");
    for part in std::iter::once(purpose).chain(parts.iter().copied()) {
        mac.update(&(part.len() as u64).to_le_bytes());
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

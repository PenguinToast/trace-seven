//! Deterministic copy handles and domain-separated authentication.
mod keys;
pub use keys::{HANDLE, Handles, handles};

/// Domain-separated MACs for Rust-only saves and match capabilities.
/// Frame all parts individually so their boundaries cannot be moved.
pub fn tag(key: &[u8], purpose: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    framed(keys::keyed(key), purpose, parts)
}

fn framed(mut mac: hmac::Hmac<sha2::Sha256>, purpose: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    use hmac::Mac;
    mac.update(b"trace7/native/v1\0");
    for part in std::iter::once(purpose).chain(parts.iter().copied()) {
        mac.update(&(part.len() as u64).to_le_bytes());
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

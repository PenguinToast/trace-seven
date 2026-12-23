use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

pub const HANDLE: usize = 14;

fn keyed(seed: &[u8]) -> Hmac<Sha256> {
    Hmac::new_from_slice(seed).expect("HMAC accepts any key length")
}

fn short_key(mac: Hmac<Sha256>, out: &mut [u8]) {
    // The first 14 encoded characters include 4 bits of the eleventh byte.
    let mut tag = [0; 16];
    URL_SAFE_NO_PAD
        .encode_slice(&mac.finalize().into_bytes()[..12], &mut tag)
        .unwrap();
    out.copy_from_slice(&tag[..HANDLE]);
}

pub fn handles(seed: &[u8], first: u64, out: &mut [u8]) {
    let mut prefix = keyed(seed);
    prefix.update(b"handle");
    for (i, handle) in out.chunks_exact_mut(HANDLE).enumerate() {
        let mut mac = prefix.clone();
        mac.update(itoa::Buffer::new().format(first + i as u64).as_bytes());
        short_key(mac, handle);
    }
}

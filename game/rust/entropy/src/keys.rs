//! The signing protocol covers the authoritative terms from the live engine.
//! Bind each menu once to its match, branch and decision. Only the public
//! design of a naming choice is appended outside the opaque token.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::collections::HashMap;

const TOKEN: usize = 43;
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

// The suffix joins the public action kind and copy UID with a slash.
pub fn action(seed: &[u8], index: u64, suffix: &[u8], out: &mut [u8]) {
    let mut mac = keyed(seed);
    mac.update(b"action/");
    mac.update(itoa::Buffer::new().format(index).as_bytes());
    mac.update(b"/");
    mac.update(suffix);
    short_key(mac, out);
}

pub fn reissue(key: &[u8], generation: u64, offer: &[u8], out: &mut [u8]) -> usize {
    let mut mac = keyed(key);
    mac.update(b"reissue/");
    mac.update(offer);
    mac.update(b"/");
    mac.update(itoa::Buffer::new().format(generation).as_bytes());
    let mut value = [0; 16];
    value[4..].copy_from_slice(&mac.finalize().into_bytes()[..12]);
    let mut buffer = itoa::Buffer::new();
    let digits = buffer.format(u128::from_be_bytes(value)).as_bytes();
    out[0] = b'0';
    out[1..=digits.len()].copy_from_slice(digits);
    digits.len() + 1
}

fn token(mac: Hmac<Sha256>) -> [u8; TOKEN] {
    let mut tag = [0; TOKEN];
    URL_SAFE_NO_PAD
        .encode_slice(mac.finalize().into_bytes(), &mut tag)
        .unwrap();
    tag
}

pub fn sign(key: &[u8], canonical: &[u8]) -> [u8; TOKEN] {
    let mut mac = keyed(key);
    mac.update(canonical);
    token(mac)
}

// One newline-delimited batch of canonical JSON fragments. Its first line
// is the visible generation, the second the common signed JSON prefix.
// Submitted keys precede the eligible rows. Empty rows retain the original
// indices when a naming prompt was filtered by the supplied design.
pub fn menu(key: &[u8], input: &[u8], requested: usize, out: &mut [u8]) -> Option<()> {
    let mut lines = input.split(|&b| b == b'\n');
    let generation = lines.next()?;
    let mut prefix = keyed(key);
    prefix.update(lines.next()?);
    let mut picks = HashMap::new();
    for slot in 0..requested {
        let submitted = lines.next()?.strip_prefix(generation)?.strip_prefix(b".")?;
        if picks.insert(submitted, (slot, false)).is_some() {
            return None;
        }
    }

    let mut found = 0;
    let mut candidate = Vec::new();
    for (index, row) in lines.enumerate() {
        if requested > 0 && row.is_empty() {
            continue;
        }
        let split = row.iter().position(|&b| b == b'\t')?;
        let design = &row[..split];
        let mut mac = prefix.clone();
        mac.update(&row[split + 1..]);
        mac.update(b"]");
        let tag = token(mac);
        if requested == 0 {
            let start = index * TOKEN;
            out.get_mut(start..start + TOKEN)?.copy_from_slice(&tag);
            found += TOKEN;
            continue;
        }

        let encoded = if design.is_empty() {
            &tag[..]
        } else {
            candidate.clear();
            candidate.extend_from_slice(&tag);
            candidate.push(b'/');
            candidate.extend_from_slice(design);
            &candidate[..]
        };
        if let Some((slot, seen)) = picks.get_mut(encoded) {
            if *seen {
                return None;
            }
            *seen = true;
            let start = *slot * 4;
            out.get_mut(start..start + 4)?
                .copy_from_slice(&(index as u32).to_le_bytes());
            found += 4;
        }
    }
    (found == out.len()).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Node createHmac vectors for independent namespaces and a reissued
    // decision with a numeric-looking string generation.
    const SECRET: &[u8] = "κλειδί".as_bytes();
    const PREFIX: &str = "012345\n[\"h1\",\"offer\",\"match\",5,\"012345\",";
    const ROWS: &str = "\t[\"keep\",null]\nsure_gamble\t[\"name\",\"sure_gamble\"]\n\t[\"play\",2]";
    const KEEP: &str = "nZslNlauQL9B7eT40qM7GwWaI9AnGkXUGjHoO_HTQ7Q";
    const NAME: &str = "UGF4H3V4UD9vT2PjJBtmnpiavirbUSPQeWhg6Amg078";
    const PLAY: &str = "L7zCa4kMCfMhK9kzOpF7ohxd5IlrTIVKXUHbmJgH28U";

    #[test]
    fn handles_actions_and_refreshed_decisions_use_separate_domains() {
        let mut pair = [0; HANDLE * 2];
        handles(b"S/0", 199, &mut pair);
        assert_eq!(&pair, b"PdvrXWN3OlSBUzFtntcjNRP7if8q");
        action(b"S/0", 2, b"play/chosen", &mut pair[..HANDLE]);
        assert_eq!(&pair[..HANDLE], b"fX-OroZFCJg2tJ");
        let mut generation = [0; 30];
        let len = reissue(SECRET, 31, b"changed", &mut generation);
        assert_eq!(&generation[..len], b"049687703689233564032549482503");
    }

    #[test]
    fn one_offer_preserves_player_order_and_the_public_design() {
        let mut tags = [0; 3 * TOKEN];
        menu(SECRET, format!("{PREFIX}\n{ROWS}").as_bytes(), 0, &mut tags).unwrap();
        assert_eq!(tags.as_slice(), format!("{KEEP}{NAME}{PLAY}").as_bytes());
        let mut indices = [0; 8];
        let input = format!("{PREFIX}\n012345.{PLAY}\n012345.{NAME}/sure_gamble\n{ROWS}");
        menu(SECRET, input.as_bytes(), 2, &mut indices).unwrap();
        assert_eq!(indices, [2, 0, 0, 0, 1, 0, 0, 0]);
        for wrong in [
            input.replace("/sure_gamble", "/corroder"),
            input.replace("012345.", "12345."),
            input.replace(",2]", ",3]"),
            input.replace("match", "other"),
            input.replace(&format!("{NAME}/sure_gamble"), PLAY),
            format!("{input}\n\t[\"play\",2]"),
        ] {
            assert!(menu(SECRET, wrong.as_bytes(), 2, &mut indices).is_none());
        }
    }
}

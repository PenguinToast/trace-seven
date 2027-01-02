//! Bind each semantic choice, independently of the order of the menu. Only
//! the digest is public. The server resolves it against current legal choices.
use super::{ManualMatch, Match, Side};
use crate::native::matches::{INVALID, Result, signing_key};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::{Action, ArchiveOffer};

type Digest = [u8; 32];

/// This opaque comparison is deliberately independent of the head. It is
/// never accepted as a move key. Do not expose the private execution terms.
pub(super) fn repeat_key(
    m: &Match,
    game: &ManualMatch,
    action: &Action,
    scratch: &mut Vec<u8>,
) -> Option<String> {
    game.write_repeat(action, scratch)?;
    Some(URL_SAFE_NO_PAD.encode(tag(
        signing_key(),
        b"repeat/v1",
        &[m.id.as_bytes(), &m.branch.to_be_bytes(), scratch],
    )))
}

#[cfg(test)]
mod tests;

pub(in crate::native::matches) struct SignedMenu {
    prefix: String,
    tags: Vec<Digest>,
}

impl SignedMenu {
    pub(in crate::native::matches) fn new(m: &Match, game: &ManualMatch, side: Side) -> Self {
        Self::sign(m, game, side, game.menu(side))
    }

    #[cfg(test)]
    pub(in crate::native::matches) fn reordered(
        m: &Match,
        game: &ManualMatch,
        side: Side,
        actions: &[Action],
    ) -> Self {
        Self::sign(m, game, side, actions)
    }

    /// Produce a real signature for a previous rule's offer. Used only to
    /// check that a new menu cannot reinterpret a changed price or effect.
    #[cfg(test)]
    pub(in crate::native::matches) fn earlier_offer(
        m: &Match,
        game: &ManualMatch,
        side: Side,
        offer: Action,
    ) -> String {
        Self::sign(m, game, side, &[offer]).key(0)
    }

    fn sign(m: &Match, game: &ManualMatch, side: Side, legal: &[Action]) -> Self {
        Self::sign_with(signing_key(), m, game, side, legal)
    }

    fn sign_with(
        key: &[u8; 32],
        m: &Match,
        game: &ManualMatch,
        side: Side,
        legal: &[Action],
    ) -> Self {
        let mut scratch = Vec::with_capacity(384);
        game.write_decision(&mut scratch);
        // A declined vote changes the wire revision without changing head.
        // A successful fork changes the branch even at an identical head.
        let scope = tag(
            key,
            b"decision/v2",
            &[
                m.id.as_bytes(),
                &m.branch.to_be_bytes(),
                &m.head.to_be_bytes(),
                side.name().as_bytes(),
                &scratch,
            ],
        );
        let tags = legal
            .iter()
            .map(|action| {
                game.write_offer(action, &mut scratch);
                tag(&scope, b"choice/v2", &[&scratch])
            })
            .collect();
        Self {
            prefix: format!("{}.", m.head),
            tags,
        }
    }

    pub(in crate::native::matches) fn key(&self, i: usize) -> String {
        let mut key = String::with_capacity(self.prefix.len() + 43);
        key.push_str(&self.prefix);
        URL_SAFE_NO_PAD.encode_string(self.tags[i], &mut key);
        key
    }

    pub(in crate::native::matches) fn authorize(&self, key: &str) -> Result<usize> {
        let encoded = key
            .strip_prefix(&self.prefix)
            .filter(|s| s.len() == 43)
            .ok_or(INVALID)?;
        let mut digest = [0; 32];
        URL_SAFE_NO_PAD
            .decode_slice(encoded, &mut digest)
            .map_err(|_| INVALID)?;
        let mut found = None;
        for (index, candidate) in self.tags.iter().enumerate() {
            if bool::from(candidate.ct_eq(&digest)) && found.replace(index).is_some() {
                return Err(INVALID.into());
            }
        }
        found.ok_or_else(|| INVALID.into())
    }

    /// The shortcut commits to every offered action, including declines,
    /// and the exact tool, price and replacement for each Archives card.
    pub(in crate::native::matches) fn archive_quote(
        &self,
        cards: &[Option<(u32, ArchiveOffer)>],
    ) -> String {
        let mut tags = self.tags.clone();
        tags.sort_unstable();
        let offers = ManualMatch::archive_terms(cards);
        URL_SAFE_NO_PAD.encode(tag(
            signing_key(),
            b"archives/v2",
            &[tags.as_flattened(), &offers],
        ))
    }
}

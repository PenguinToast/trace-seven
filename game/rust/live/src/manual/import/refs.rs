//! Resolve a TS playback CardRef against the matching pre-move position.
//! A print-only reference is a predicate, never a tie-breaker. The caller
//! still needs a unique legal choice or an independently verified successor.
use serde_json::Value;
use trace7_rules::{
    Game, Piece, PrintId, Uid,
    observation::{Card, Offer},
};

fn slot<'g>(g: &'g Game, reference: &Value) -> Option<&'g Piece> {
    let server = g.server(reference.get("server")?.as_str()?)?;
    let cards = match reference.get("zone")?.as_str()? {
        "ice" => &server.ice,
        "root" => &server.root,
        _ => return None,
    };
    let index = usize::try_from(reference.get("position")?.as_u64()?)
        .ok()?
        .checked_sub(1)?;
    cards.iter().filter(|p| p.host.is_none()).nth(index)
}

/// A print choice must not discard a recorded physical identity.
pub(super) fn print(reference: &Value, id: PrintId) -> bool {
    reference.get("uid").is_none()
        && reference.get("face").is_none()
        && reference["id"].as_str() == Some(id.name())
}

pub(super) fn matches(g: &Game, reference: &Value, piece: &Piece) -> bool {
    if reference.get("server").is_some() {
        return slot(g, reference).is_some_and(|p| p.uid == piece.uid);
    }
    reference["id"].as_str() == Some(piece.id.name())
        && reference
            .get("uid")
            .is_none_or(|uid| uid.as_str() == Some(g.handle(piece).as_str()))
        && reference.get("face").is_none_or(|face| face == piece.face)
}

pub(super) fn card(g: &Game, reference: &Value, uid: Uid) -> bool {
    g.piece(uid)
        .is_some_and(|piece| matches(g, reference, piece))
}

fn visible(g: &Game, reference: &Value, id: Option<PrintId>, handle: Option<&str>) -> bool {
    if reference.get("server").is_some() {
        return slot(g, reference).is_some_and(|piece| handle == Some(g.handle(piece).as_str()));
    }
    if id.is_none_or(|id| reference["id"].as_str() != Some(id.name()))
        || reference
            .get("uid")
            .is_some_and(|uid| uid.as_str() != handle)
    {
        return false;
    }
    // TS visible() only snapshots a face number on an identity.
    reference.get("face").is_none_or(|face| {
        [&g.corp.identity, &g.runner.identity]
            .into_iter()
            .any(|p| Some(p.id) == id && handle == Some(g.handle(p).as_str()) && face == p.face)
    })
}

pub(super) fn offered(g: &Game, reference: &Value, offer: &Offer) -> bool {
    visible(g, reference, offer.id, offer.card.as_deref())
}

pub(super) fn seen(g: &Game, reference: &Value, face: &Card) -> bool {
    visible(g, reference, face.id, Some(&face.uid))
}

//! One decision's disclosure of HQ and R&D. Shared by the rules observation
//! and the JSON adapter for current and archived boards. No game or wire types.
use std::collections::HashMap;

/// The caller supplies only disclosed HQ faces and, if applicable, the
/// currently accessed pile copy. Hidden backs have no persistent address.
/// When several names match, link the active one first, even if a child
/// decision currently has the focus. Never retain the map across decisions.
pub fn assign<T>(
    visible: &mut [T],
    accessed: Option<&str>,
    face: fn(&T) -> (&str, &str),
    set: fn(&mut T, String),
) -> HashMap<String, String> {
    visible.sort_by(|a, b| {
        let (left, a) = face(a);
        let (right, b) = face(b);
        left.cmp(right)
            .then_with(|| (Some(b) == accessed).cmp(&(Some(a) == accessed)))
    });
    let mut aliases = HashMap::with_capacity(visible.len());
    for (i, card) in visible.iter_mut().enumerate() {
        let slot = format!("seen-{i}");
        aliases.insert(face(card).1.to_owned(), slot.clone());
        set(card, slot);
    }
    if let Some(uid) = accessed.filter(|uid| !aliases.contains_key(*uid)) {
        aliases.insert(uid.to_owned(), "access".into());
    }
    aliases
}

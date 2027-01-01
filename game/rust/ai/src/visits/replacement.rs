//! An exchange can restart access on a fresh installation. Neither the
//! installation handle nor the number of visits measures progress here.
use super::*;
use trace7_rules::observation::Interaction;
use trace7_rules::observation::PickPurpose;

/// Return the visible cycle key and the explicit exit for this proposal.
/// The Corp knows what it can install. The Runner sees only the public
/// root and its own inclusion decision, never the Corp's alternatives.
pub(super) fn cycle(v: &Observation, a: &Offer) -> Option<(u64, usize)> {
    if v.side.is_corp() {
        if !matches!(
            a.interaction,
            Some(Interaction::SwapOnAccess { can_repeat: true })
        ) {
            return None;
        }
    } else if a.pick_purpose != Some(PickPurpose::AccessReplacement) || a.answer != Some(true) {
        return None;
    }
    let decline = v.offers.iter().position(|o| {
        !o.early_answer && o.answer == Some(false) && o.pick_purpose == a.pick_purpose
    })?;
    let site = v
        .access_server
        .as_deref()
        .or_else(|| v.run.as_ref().map(|r| r.server.as_str()))
        .and_then(|name| v.servers.iter().find(|s| s.id == name))
        .or_else(|| {
            let focus = v.focus.as_ref()?;
            v.servers
                .iter()
                .find(|s| s.root_contents().any(|p| p.uid == focus.uid))
        });
    if !v.side.is_corp() && site.is_some_and(|s| s.root_contents().any(crate::agenda)) {
        return None;
    }
    let mut h = DefaultHasher::new();
    (
        "replace-access",
        v.turn,
        v.side.is_corp(),
        site.map(|s| &s.id),
    )
        .hash(&mut h);
    if let Some(site) = site {
        for p in site.root_contents() {
            (p.id, p.seen_id, p.rezzed, &p.counters).hash(&mut h);
        }
    }
    for p in [&v.corp, &v.runner] {
        (
            p.clicks,
            p.credits,
            p.hand_size,
            p.deck,
            p.points,
            p.tags,
            p.limit,
        )
            .hash(&mut h);
    }
    Some((h.finish(), decline))
}

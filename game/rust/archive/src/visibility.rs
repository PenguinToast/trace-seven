//! Live visibility uses the same seat bits as the recorded observable facts.
//! The projection worker owns the pieces. Neither UIDs nor game data cross
//! this boundary, and no permission survives a change of zone or orientation.
const CORP: u8 = 1;
const RUNNER: u8 = 2;
const OMNI: u8 = 4;
const SPECTATOR: u8 = 8;

fn valid(viewer: u8, owner: u8) -> bool {
    matches!(viewer, CORP | RUNNER | OMNI | SPECTATOR) && matches!(owner, CORP | RUNNER)
}

const OWNER: u8 = 1;
const HAND: u8 = 2;
const DECK_ORDER: u8 = 4;
const BREACHED_HQ: u8 = 8;
const OPEN_GRIP: u8 = 16;
const ANONYMOUS: u8 = 32;
const ADVANCEMENT_HINTS: u8 = 64;

/// Fixed privileges per (viewer, seat). The worker still checks that any
/// specific HQ access belongs to the current breach and the modifier that
/// exposes a grip is active.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_player_rights(viewer: u8, seat: u8) -> u8 {
    if !valid(viewer, seat) {
        return 0;
    }
    let mut rights = match viewer {
        OMNI => HAND | DECK_ORDER | ADVANCEMENT_HINTS,
        CORP => ADVANCEMENT_HINTS,
        SPECTATOR => ANONYMOUS,
        _ => 0,
    };
    if viewer == seat {
        rights |= OWNER | HAND;
    } else if viewer == RUNNER {
        rights |= BREACHED_HQ;
    } else if viewer != OMNI && seat == RUNNER {
        rights |= OPEN_GRIP;
    }
    rights
}

const IDENTITY: u8 = 1;
const SCORED: u8 = 2;
const INSTALLED: u8 = 3;
const FACEUP: u8 = 1;
const REZZED: u8 = 2;
const SERVER: u8 = 4;
const RUNNER_SEEN: u8 = 8;

/// A remembered installation may show its previous identity to the Runner.
/// This never authorizes current face data or a public card name in the log.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_card_visibility(viewer: u8, owner: u8, zone: u8, flags: u8) -> u8 {
    if !valid(viewer, owner) {
        return 0;
    }
    if viewer == OMNI
        || viewer == owner
        || flags & (FACEUP | REZZED) != 0
        || matches!(zone, IDENTITY | SCORED)
    {
        return 1;
    }
    if viewer == RUNNER
        && owner == CORP
        && zone == INSTALLED
        && flags & SERVER != 0
        && flags & RUNNER_SEEN != 0
    {
        return 2;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_installations_do_not_reveal_cards_to_others_or_follow_zone_changes() {
        let flags = SERVER | RUNNER_SEEN;
        assert_eq!(trace7_card_visibility(RUNNER, CORP, INSTALLED, flags), 2);
        assert_eq!(trace7_card_visibility(SPECTATOR, CORP, INSTALLED, flags), 0);
        assert_eq!(trace7_card_visibility(RUNNER, CORP, 0, flags), 0);
        assert_eq!(
            trace7_card_visibility(RUNNER, CORP, INSTALLED, flags | REZZED),
            1
        );
        assert_eq!(
            trace7_card_visibility(CORP | RUNNER, CORP, INSTALLED, flags),
            0
        );
    }

    #[test]
    fn deck_order_and_breach_knowledge_are_separate_grants() {
        assert_eq!(trace7_player_rights(RUNNER, CORP), BREACHED_HQ);
        assert_eq!(
            trace7_player_rights(CORP, CORP),
            OWNER | HAND | ADVANCEMENT_HINTS
        );
        assert_eq!(
            trace7_player_rights(SPECTATOR, RUNNER),
            ANONYMOUS | OPEN_GRIP
        );
        assert_eq!(trace7_player_rights(SPECTATOR, CORP), ANONYMOUS);
        assert_eq!(
            trace7_player_rights(OMNI, RUNNER),
            HAND | DECK_ORDER | ADVANCEMENT_HINTS
        );
        assert_eq!(trace7_player_rights(CORP | OMNI, RUNNER), 0);
    }
}

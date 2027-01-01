//! An earned breach. Its server and restrictions are fixed. Candidate
//! cards, the attack and the random access limit are checked at opening.
use super::*;
use trace7_cards::Central;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum BreachRequest {
    Server { server: Central, skip_root: bool },
    Additional(Central),
    ChosenHq(Uid),
}

impl BreachRequest {
    pub(crate) fn open(self, g: &mut Game, source: crate::Source) -> Result<()> {
        match self {
            Self::Server { server, skip_root } => {
                if g.server(server.id()).is_none() {
                    return Ok(());
                }
                interrupt(g, server.id(), skip_root, g.active_run().is_some())?;
                g.record_reminder(crate::Occurrence::StandaloneBreach(server));
                begin(g)
            }
            Self::Additional(server) => {
                interrupt(g, server.id(), true, g.active_run().is_some())?;
                begin(g)
            }
            Self::ChosenHq(uid) => {
                if g.installed().any(|p| crate::Source::from(p) == source) {
                    g.effects(Side::Corp, source.uid, &[Effect::TrashSelf])?;
                }
                breach_hq_first(g, uid)
            }
        }
    }
}

#[test]
fn a_saved_breach_returns_once_after_its_granting_card_leaves() {
    use crate::test_support::{install, restore, table};
    let mut g = table();
    let uid = install(&mut g, "raymond_flint");
    let source = crate::Source::from(g.piece(uid).unwrap());
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..16 {
        if g.accessed_card().is_some() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.accessed_card(), Some(g.corp.deck[0].uid));
    let request = BreachRequest::Server {
        server: Central::Hq,
        skip_root: true,
    };
    current(&mut g)
        .unwrap()
        .active_breach
        .as_mut()
        .unwrap()
        .delayed
        .push((source, request));
    let card = g.take(uid).unwrap();
    g.runner.discard.push(card);
    let mut g = restore(&g);
    assert!(g.has_window_terms());
    let leave = Action::Encounter(Choice::Leave);
    g.apply(leave.clone()).unwrap();
    assert_eq!(g.breached, ["rd", "hq"]);
    assert!(g.corp.hand.iter().any(|p| Some(p.uid) == g.accessed_card()));
    let mut g = restore(&g);
    g.apply(leave).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.breached, ["rd", "hq"]);
}

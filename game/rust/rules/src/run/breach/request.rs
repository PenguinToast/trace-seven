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
    /// CR 7.3.8 applies to the instruction, regardless of its source.
    /// A direct access or forced encounter can be above the open breach.
    pub(crate) fn issue(self, g: &mut Game, uid: Uid) -> Result<()> {
        let source = crate::Source::from(g.piece(uid).ok_or("Missing breach source")?);
        // A pending part of a run instruction cannot open a fresh timing
        // structure once that attack ended (CR 6.8.2c).
        if matches!(self, Self::Additional(_))
            && g.active_run().is_none()
            && trace7_cards::effects(source.print, Event::AfterAttackedBreach)
                .next()
                .is_some()
        {
            return Ok(());
        }
        let mut window = g.run.as_mut();
        while let Some(run) = window {
            if let Some(active) = &mut run.breach.active {
                active.delayed.push((source, self));
                return Ok(());
            }
            window = run.suspended.as_deref_mut();
        }
        self.open(g, source)
    }

    pub(crate) fn open(self, g: &mut Game, source: crate::Source) -> Result<()> {
        match self {
            Self::Server { server, skip_root } => {
                if g.server(server.id()).is_none() {
                    return Ok(());
                }
                interrupt(g, server.id(), skip_root, Relation::for_access(g))?;
                g.record_reminder(crate::Occurrence::StandaloneBreach(server));
                begin(g)
            }
            Self::Additional(server) => {
                interrupt(g, server.id(), true, Relation::for_access(g))?;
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
        .breach
        .active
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

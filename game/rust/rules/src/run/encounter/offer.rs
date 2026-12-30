//! A subroutine number addresses the layout shown in a single menu. Bind
//! authorizations to the instruction and the copy that supplied it, so that
//! inserting a prefix cannot silently substitute another subroutine.
use super::{Action, Choice, Game, RowId, Uid, Window, grants::RowOrigin, live_layout};
use crate::{Effect, Source, corp_extra::orders};
use serde::Serialize;
use trace7_cards::{CorpEffect, Selection, ice::Template};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum RowOperation {
    Break,
    Keep(Uid),
    Order,
    Copy,
    Fire,
    KeepPaid(Uid),
}

#[derive(Serialize)]
enum Instance {
    Encounter(RowId),
    // Unencountered ice has no live row IDs. Copies of a variable
    // instruction are added and removed at the end of its own group.
    External(usize),
}

/// The address behind both a live authorization and a portable puzzle
/// selector. Only the live authorization may include its private instance.
#[derive(Clone, Copy)]
struct Address {
    origin: RowOrigin,
    template: Template,
    instance: Option<RowId>,
    replacement: Option<crate::PrintId>,
}

#[derive(Serialize)]
struct Target {
    operation: RowOperation,
    ice: Source,
    origin: RowOrigin,
    template: Template,
    instance: Instance,
    replacement: Option<crate::PrintId>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Binding<'a> {
    Row(Target),
    Access {
        selection: &'a Action,
        identified: bool,
    },
    Action(&'a Action),
}

/// A row number is local to a single layout. The command determines
/// why this particular ice and row were selected.
pub struct RowChoice {
    pub operation: RowOperation,
    pub ice: Uid,
    pub index: usize,
}

impl RowOperation {
    pub fn public(self) -> crate::terms::RowAction {
        use crate::terms::RowAction;
        match self {
            Self::Break => RowAction::Break,
            Self::Keep(_) => RowAction::Keep,
            Self::KeepPaid(_) => RowAction::KeepPaid,
            Self::Order => RowAction::Order,
            Self::Copy => RowAction::Copy,
            Self::Fire => RowAction::Fire,
        }
    }

    pub fn key(self) -> &'static str {
        self.public().key()
    }
}

impl Game {
    /// The effect source can differ from the ice selected to fire.
    pub fn external_firing_ice(&self) -> Option<Uid> {
        let prompt = self.prompt?;
        Some(match prompt.effect {
            Effect::Corp(CorpEffect::SelectCards(Selection::FireAndTrash(ice))) => ice,
            _ => prompt.source,
        })
    }

    pub(crate) fn offer_binding<'a>(&self, action: &'a Action) -> impl Serialize + use<'a> {
        // A known target and a facedown slot are different choices even
        // when the card itself has not moved between two versions.
        if let Action::Encounter(Choice::Root(uid) | Choice::Archives(uid)) = action
            && let Some(card) = self.piece(*uid)
        {
            let board = crate::visibility::Board {
                g: self,
                seat: self.side,
            };
            return Binding::Access {
                selection: action,
                identified: board.visible(card, crate::visibility::Zone::Installed),
            };
        }
        self.subroutine_target(action)
            .map(Binding::Row)
            .unwrap_or(Binding::Action(action))
    }

    pub fn row_choice(&self, action: &Action) -> Option<RowChoice> {
        use RowOperation as Operation;
        let (operation, uid, index) = match *action {
            Action::Encounter(Choice::Sub(index)) => {
                let run = self.run.as_ref()?;
                if run.phase == Window::CopyRow {
                    (Operation::Copy, run.focus?, index)
                } else if self
                    .prompt
                    .is_some_and(|p| p.effect == Effect::ChooseFiringOrder)
                {
                    (Operation::Order, run.ice?, index)
                } else {
                    (Operation::Break, run.ice?, index)
                }
            }
            Action::Encounter(Choice::KeepSub { uid, except }) => {
                (Operation::Keep(uid), self.run.as_ref()?.ice?, except)
            }
            Action::Encounter(Choice::KeepPaid(except)) => {
                let run = self.run.as_ref()?;
                (Operation::KeepPaid(run.paid_exception()?), run.ice?, except)
            }
            Action::CorpChoice(orders::Choice::Subroutine(index)) => (
                Operation::Fire,
                self.external_firing_ice()?,
                usize::from(index),
            ),
            _ => return None,
        };
        Some(RowChoice {
            operation,
            ice: uid,
            index,
        })
    }

    fn addresses<'a>(
        &'a self,
        ice: &'a crate::Piece,
    ) -> impl Iterator<Item = Option<Address>> + 'a {
        // As with existing signatures, only the displayed encounter can
        // supply persistent row IDs. External choices use the live layout.
        let run = self
            .run
            .as_ref()
            .map(|r| r.displayed())
            .filter(|r| r.ice == Some(ice.uid));
        live_layout(self, ice)
            .1
            .enumerate()
            .map(move |(index, (origin, row))| {
                let sub = run
                    .and_then(|r| r.subs.get(index))
                    .filter(|s| s.origin == origin);
                Some(Address {
                    origin,
                    template: Template::capture(ice.id, row.label)?,
                    instance: sub.map(|s| s.id),
                    replacement: sub.and_then(|s| s.replacement),
                })
            })
    }

    /// Reconstruct a portable selection from the actor's visible copies.
    /// A script cannot use an encounter handle, a grant's slot in the
    /// private run, or the identity of a hidden supplier. A position alone
    /// can hit another copy of the same instruction after a prefix is lost.
    pub fn portable_rows<P: Serialize>(
        &self,
        ice: Uid,
        indices: &[usize],
        visible: impl Fn(Uid) -> Option<P>,
    ) -> Option<impl Serialize> {
        #[derive(Serialize)]
        enum Origin<P> {
            Printed,
            Variable,
            Grant,
            Source(P),
        }
        let rows: Vec<_> = self.addresses(self.piece(ice)?).collect();
        let selected = indices
            .iter()
            .map(|&index| {
                let row = (*rows.get(index)?)?;
                let origin = match row.origin {
                    RowOrigin::Printed(_) => Origin::Printed,
                    RowOrigin::Variable => Origin::Variable,
                    RowOrigin::Grant(_) => Origin::Grant,
                    RowOrigin::Source(source) => Origin::Source(visible(source.uid()?)?),
                };
                let occurrence = rows[..index]
                    .iter()
                    .flatten()
                    .filter(|earlier| {
                        earlier.template == row.template
                            && (earlier.origin == row.origin
                                || matches!(
                                    (earlier.origin, row.origin),
                                    (RowOrigin::Grant(_), RowOrigin::Grant(_))
                                ))
                    })
                    .count();
                Some((index, origin, row.template, occurrence, row.replacement))
            })
            .collect::<Option<Vec<_>>>()?;
        Some((visible(ice)?, selected))
    }

    fn subroutine_target(&self, action: &Action) -> Option<Target> {
        let RowChoice {
            operation,
            ice: uid,
            index,
        } = self.row_choice(action)?;
        let ice = self.piece(uid)?;
        let Address {
            origin,
            template,
            instance,
            replacement,
        } = self.addresses(ice).nth(index)??;
        let instance = if let Some(id) = instance {
            Instance::Encounter(id)
        } else {
            let ordinal = live_layout(self, ice)
                .1
                .take(index)
                .filter(|(o, _)| *o == origin)
                .count();
            Instance::External(ordinal)
        };
        Some(Target {
            operation,
            ice: ice.into(),
            origin,
            template,
            instance,
            replacement,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side,
        test_support::{install, restore, table},
    };

    fn terms(g: &Game, a: Action) -> Vec<u8> {
        assert!(
            g.actions().contains(&a),
            "{a:?} unavailable in {:?}",
            g.actions()
        );
        serde_json::to_vec(&g.offer_terms(&a)).unwrap()
    }

    #[test]
    fn external_fire_and_copy_bind_to_the_actual_grant_even_after_replacement_in_place() {
        let mut g = table();
        let donor = install(&mut g, "eli_1_0");
        let source = install(&mut g, "warden_fatuma");
        let spare = install(&mut g, "warden_fatuma");
        g.derez(spare).unwrap();
        let mut external = restore(&g);
        external
            .ask(
                Side::Corp,
                Side::Corp,
                donor,
                Effect::Corp(CorpEffect::SelectCards(Selection::FireIce)),
            )
            .unwrap();
        let fire = Action::CorpChoice(orders::Choice::Subroutine(0));
        let before = terms(&external, fire.clone());
        let portable = |g: &Game| {
            let rows = g
                .portable_rows(donor, &[0], |uid| match uid {
                    u if u == donor => Some("hq.ice.1"),
                    u if u == source => Some("hq.root.1"),
                    u if u == spare => Some("hq.root.2"),
                    _ => None,
                })
                .unwrap();
            serde_json::to_value(rows).unwrap()
        };
        let original = portable(&external);
        assert!(
            external
                .portable_rows(donor, &[0], |uid| (uid == donor).then_some("hq.ice.1"))
                .is_none()
        );
        let mut copy = restore(&g);
        copy.apply(Action::Run("hq".into())).unwrap();
        let run = copy.run.as_mut().unwrap();
        run.phase = Window::CopyRow;
        run.focus = Some(donor);
        copy.side = Side::Corp;
        let row = Action::Encounter(Choice::Sub(0));
        let old = terms(&copy, row.clone());
        for game in [&mut external, &mut copy] {
            game.piece_mut(source).unwrap().rezzed = false;
            game.piece_mut(spare).unwrap().rezzed = true;
        }
        assert_ne!(portable(&external), original);
        assert_ne!(terms(&external, fire), before);
        assert_ne!(terms(&copy, row), old);
    }
}

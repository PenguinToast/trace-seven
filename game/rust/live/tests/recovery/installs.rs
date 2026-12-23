//! Installations interrupted while selecting a card, host or replacement.
use super::{Action, ManualMatch, Value, json, verify_group};
use trace7_rules::runner::Choice;

pub(super) fn current_actions<'a>(
    game: &ManualMatch,
    record: &'a Value,
) -> std::borrow::Cow<'a, Value> {
    let mut actions = std::borrow::Cow::Borrowed(&record["actions"]);
    if let Some(old) = record["retiredDecline"].as_u64() {
        let current = actions.to_mut().as_array_mut().unwrap();
        assert_eq!(
            current.pop(),
            Some(json!({"kind":"choice","mode":"decline"}))
        );
        assert_eq!(old as usize, current.len());
        assert!(!current.is_empty());
        assert!(current.iter().all(|choice| choice["kind"] == "select"));

        let g = game.trusted_game();
        let stale = match g.side {
            trace7_rules::Side::Corp => {
                Action::CorpChoice(trace7_rules::corp_extra::orders::Choice::Decline)
            }
            trace7_rules::Side::Runner => Action::Runner(Choice::Decline),
        };
        for decline in [stale, Action::Answer(false)] {
            assert!(!g.actions().contains(&decline));
            assert!(g.clone().apply(decline).is_err());
        }
        let mut copy = game.clone();
        assert!(copy.apply(g.side, copy.revision(), old as usize).is_err());
        assert_eq!(copy.revision(), game.revision());
        assert_eq!(super::material(copy.trusted_game()), super::material(g));
    }
    actions
}

#[derive(Debug, serde::Deserialize)]
pub(super) enum Pick {
    Copy,
    Grip,
    Reinstall(i16),
    Removed,
    Free,
    Heap,
    Mode(String),
}

impl Pick {
    pub(super) fn resume(
        &self,
        mut g: super::Game,
        source: trace7_rules::Uid,
        subject: Option<trace7_rules::Uid>,
    ) -> super::Game {
        use trace7_rules::{
            Phase,
            Side::Runner,
            cards::selection::{GripInstall, Program, StackChoice},
            runner::{AfterInstall, Pending},
        };
        let id = g.piece(source).unwrap().id;
        let mut state = json!(g.runner_state);
        assert!(state["return_to"].is_null());
        state["return_to"] = json!([Phase::Response, g.active]);
        let pending = match self {
            Self::Mode(mode) => {
                use trace7_rules::{cards::modes::Reward, runner::resource};
                let options = trace7_rules::definition(id).unwrap().modes.unwrap();
                let picked = options.choices.iter().find(|p| p.id == mode).unwrap();
                match picked.reward {
                    Reward::Program => Pending::StackInstall {
                        source,
                        replacing: None,
                    },
                    Reward::Install { discount } => {
                        state["install_discount"] = json!(discount);
                        Pending::Resource(Box::new(resource::Pending {
                            source,
                            question: resource::Question::Install,
                        }))
                    }
                    _ => panic!("expected install mode"),
                }
            }
            Self::Copy => Pending::Stack {
                source,
                search: StackChoice::InstallCopy(id),
                offer: false,
            },
            Self::Grip => {
                let found = subject.unwrap();
                assert!(g.runner.hand.iter().any(|p| p.uid == found));
                Pending::Discount {
                    source,
                    amount: 0,
                    cards: Some(GripInstall::JustFound(found)),
                    after_install: AfterInstall::Done,
                    review_target: false,
                }
            }
            Self::Removed => {
                let old = g
                    .runner
                    .removed
                    .iter()
                    .find(|p| p.uid == subject.unwrap())
                    .unwrap();
                let discount = old.id.card().cost.unwrap();
                state["install_discount"] = json!(discount);
                Pending::Stack {
                    source,
                    search: StackChoice::Program {
                        virus: false,
                        discount,
                    },
                    offer: false,
                }
            }
            Self::Reinstall(price) => {
                state["install_discount"] = json!(price);
                Pending::Discount {
                    source,
                    amount: *price,
                    cards: Some(GripInstall::ReinstallProgram),
                    after_install: AfterInstall::Done,
                    review_target: false,
                }
            }
            Self::Free => {
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
                state["free_install"] = json!(true);
                Pending::InstallOtherProgram {
                    source,
                    filter: Program::Caissa,
                }
            }
            Self::Heap => {
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
                Pending::HeapProgram { source }
            }
        };
        g.runner_state = serde_json::from_value(state).unwrap();
        g.side = Runner;
        g.phase = Phase::Runner;
        g.passed = true;
        assert!(g.runner_pending.replace(pending).is_none());
        g
    }
}

#[test]
fn picked_installations_wait_for_a_host() {
    verify_group(include_str!("effect-installs.json"), 3);
}

#[test]
fn resume_a_mandatory_install_without_reopening_decline() {
    verify_group(include_str!("mandatory-installs.json"), 2);
}

#[test]
fn a_committed_program_discount_keeps_its_amount_and_remaining_targets() {
    verify_group(include_str!("paid-programs.json"), 2);
}

#[test]
fn installed_hosted_searched_and_removed_cards_keep_their_payment_terms() {
    verify_group(include_str!("resumed-installs.json"), 8);
}

#[test]
fn previously_selected_cards_keep_their_install_destinations_through_the_rest_of_the_sequence() {
    verify_group(include_str!("destination-installs.json"), 3);
}

#[test]
fn installing_or_declining_keeps_the_terminal_and_nonterminal_play_different() {
    verify_group(include_str!("operation-installs.json"), 2);
}

#[test]
fn committed_install_modes_never_repeat_the_preceding_run_or_first_mode() {
    verify_group(include_str!("selected-modes.json"), 2);
}

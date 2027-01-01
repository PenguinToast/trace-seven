//! One evaluator for printed play conditions. A forecast supplies only
//! facts that the deciding seat can know or explicitly hypothesize.
pub(crate) mod grant;
mod hand;
use crate::{
    Game,
    cards::{self, Condition, Definition},
    corp_extra,
    observation::{Observation, Player},
    runner,
    tags::Tags,
};

/// Prefix of the Runner turn already priced by a caller. A prior play
/// can leave a title in the heap even across a recurring-credit refresh.
#[derive(Clone, Copy, Default)]
pub enum EventWindow<'a> {
    #[default]
    Opening,
    AfterRuns(&'a crate::run::Visits),
    AfterPlay {
        paid: runner::ProjectedEvent,
        refreshed: bool,
    },
}

impl EventWindow<'_> {
    pub fn used(self, id: crate::PrintId) -> bool {
        matches!(self, Self::AfterPlay { paid, .. } if paid.print == id)
    }
}
pub(crate) use hand::current_block;
pub use hand::{HandBlock, HandQuote};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Requirements {
    Met,
    Blocked(Condition),
    /// A target, hidden holding or other fact was not supplied.
    Unknown,
}

impl Requirements {
    /// Unchanged facts can be vouched for by a live, already legal offer.
    pub fn met_or_offered(self, offered: bool) -> bool {
        match self {
            Self::Met => true,
            Self::Blocked(_) => false,
            Self::Unknown => offered,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlayForecast {
    tags: Option<Tags>,
    previous_success: Option<bool>,
    threat: Option<i64>,
}

impl PlayForecast {
    pub fn after_tags(runner: &Player, physical: i64) -> Self {
        Self::default().with_tags(runner, physical)
    }
    pub fn with_tags(self, runner: &Player, physical: i64) -> Self {
        Self {
            tags: Some(runner.tags_with(physical)),
            ..self
        }
    }

    pub fn after_success(threat: i64) -> Self {
        Self {
            previous_success: Some(true),
            threat: Some(threat),
            ..Self::default()
        }
    }

    pub fn requirements(self, card: &Definition) -> Requirements {
        Position::Forecast(self).requirements(card, false, None)
    }

    pub fn success_response(card: &Definition, threat: i64) -> bool {
        card.requires_previous_success()
            && Self::after_success(threat).requirements(card) == Requirements::Met
    }
}

impl Game {
    pub fn unmet_requirement(&self, d: &Definition) -> Option<Condition> {
        self.play_restriction(d, false)
    }

    pub(crate) fn play_restriction(
        &self,
        d: &Definition,
        waive_additional: bool,
    ) -> Option<Condition> {
        self.play_restriction_for(d, waive_additional, None)
    }

    pub(crate) fn play_restriction_for(
        &self,
        d: &Definition,
        waive_additional: bool,
        incoming: Option<crate::Uid>,
    ) -> Option<Condition> {
        match Position::Live(self).requirements(d, waive_additional, incoming) {
            Requirements::Blocked(c) => Some(c),
            Requirements::Met => None,
            Requirements::Unknown => unreachable!("complete position"),
        }
    }
}

impl Observation {
    pub(crate) fn event_requirements(
        &self,
        card: &Definition,
        window: EventWindow<'_>,
    ) -> Requirements {
        Position::Event(self, window).requirements(card, false, None)
    }
}

#[derive(Clone, Copy)]
enum Position<'a> {
    Live(&'a Game),
    Forecast(PlayForecast),
    Event(&'a Observation, EventWindow<'a>),
}

impl Position<'_> {
    fn requirements(
        self,
        card: &Definition,
        waive_additional: bool,
        incoming: Option<crate::Uid>,
    ) -> Requirements {
        let mut unknown = false;
        // A known failure still rules out the play when a different condition
        // is unknown. Never assume a hidden condition succeeded.
        let failure = card.first_unmet(waive_additional, |c| {
            self.satisfies(c, card, incoming).unwrap_or_else(|| {
                unknown = true;
                true
            })
        });
        match failure {
            Some(c) => Requirements::Blocked(c),
            None if unknown => Requirements::Unknown,
            None => Requirements::Met,
        }
    }

    fn satisfies(self, c: Condition, d: &Definition, incoming: Option<crate::Uid>) -> Option<bool> {
        let game = match self {
            Self::Live(g) => Some(g),
            Self::Forecast(_) | Self::Event(..) => None,
        };
        let opening = crate::run::Visits::default();
        let successful = match self {
            Self::Live(g) => Some(&g.this_turn.successful),
            Self::Event(_, EventWindow::AfterRuns(successful)) => Some(successful),
            Self::Event(
                _,
                EventWindow::Opening
                | EventWindow::AfterPlay {
                    refreshed: true, ..
                },
            ) => Some(&opening),
            Self::Event(_, EventWindow::AfterPlay { .. }) => None,
            Self::Forecast(_) => None,
        };
        Some(match c {
            Condition::BadPublicity => game?.effective_bad_pub() > 0,
            Condition::StoleThisTurn => game?.this_turn.stole,
            Condition::ScoredThisTurn => game?.this_turn.scored,
            Condition::ScoredOlderAgenda => game?.this_turn.scored_older_agenda,
            Condition::CardInRd => !game?.corp.deck.is_empty(),
            Condition::RezzedIce => game?.rezzed_ice().next().is_some(),
            Condition::NoScoreLastTurn => !game?.runner_state.last_corp_score,
            Condition::InstalledSubtype(subtype, _) => game?
                .rig
                .iter()
                .any(|p| p.faceup && p.id.card().has_subtype(subtype)),
            Condition::FacedownAgenda => crate::corp_extra::conditions::targets(
                game?,
                cards::condition::Host::FacedownAgenda,
            )
            .next()
            .is_some(),
            Condition::NoLockdown => game?.lockdown().is_none(),
            Condition::CanForfeit => game?.corp.can_forfeit(),
            Condition::CanForfeitOrReplace => game?.forfeit_cost_targets().next().is_some(),
            Condition::ResourceInstalledLastTurn => {
                game?
                    .runner_state
                    .installed_resource
                    .and_then(|turn| turn.checked_add(1))
                    == Some(game?.serial)
            }
            Condition::AccessedLastTurn => {
                game?.accessed_turn.and_then(|turn| turn.checked_add(1)) == Some(game?.serial)
            }
            Condition::StoleLastTurn(_) => game?.last_runner.stole,
            Condition::FirstAction => match self {
                Self::Event(_, phase) => matches!(
                    phase,
                    EventWindow::Opening
                        | EventWindow::AfterPlay {
                            refreshed: true,
                            ..
                        }
                ),
                _ => !game?.this_turn.acted || game?.this_turn.first_action_open,
            },
            Condition::AllCentrals | Condition::EachCentral => successful?.all_centrals(),
            Condition::OtherCardInHq => game?.corp.hand.len() >= 2,
            Condition::OtherCardsInHq(n, _) => game?.corp.hand.len() > usize::from(n),
            Condition::AfterFirstTurn => game?.turn >= 2,
            Condition::NoSuccessLastTurn => !self.previous_success()?,
            Condition::OtherCardsInGrip(n, _) => {
                crate::runner::discount::covers_grip_cost(game?, incoming, n)
            }
            Condition::TrashInstalledCards(n) => game?.rig.len() >= usize::from(n),
            Condition::TrashInstalled(kind, _) => game?
                .rig
                .iter()
                .any(|p| p.faceup && p.id.card().kind == kind),
            Condition::ProgramGainedVirus => {
                let g = game?;
                g.rig
                    .iter()
                    .any(|p| g.runner_state.this_turn.gained_virus.contains(&p.uid))
            }
            Condition::DamageCostAllowed => !game?.damage_cost_blocked(),
            Condition::SuccessfulRun => !successful?.servers().is_empty(),
            Condition::SuccessfulHq => successful?.servers().iter().any(|server| server == "hq"),
            Condition::InstalledKind(kind) => game?.pay_targets(kind).next().is_some(),
            Condition::HardwareOrProgramInstalled => {
                game?.installed_hardware_or_programs().next().is_some()
            }
            Condition::Threat(n) => {
                (match self {
                    Self::Live(g) => i64::from(g.threat()),
                    Self::Forecast(f) => f.threat?,
                    Self::Event(v, _) => v.corp.points.max(v.runner.points),
                }) >= i64::from(n)
            }
            Condition::RunnerTagged => self.tags()?.tagged,
            Condition::RunnerUntagged => !self.tags()?.tagged,
            Condition::AnyCentral(_) => {
                successful?.servers().iter().any(|s| crate::run::central(s))
            }
            Condition::MinimumLink(n, _) => match self {
                Self::Event(v, _) => v.runner.link >= i64::from(n),
                _ => runner::link(game?) >= n,
            },
            Condition::MinimumTags(n, _) => self.tags()?.effective >= u16::from(n),
            Condition::InterferenceLastTurn => game?.last_runner.interfered(),
            Condition::SuccessfulLastTurn => self.previous_success()?,
            Condition::CreditsBelow(n) => game?.corp.credits < n,
            Condition::RunnerCreditsAtLeast(n, _) => game?.runner.credits >= n,
            Condition::RunnerHadTurn(_) => game?.serial > 1,
            Condition::NoSuccessfulHqLastTurn(_) => !game?
                .last_runner
                .successful
                .servers()
                .iter()
                .any(|s| s == "hq"),
            Condition::RunnerScored => !game?.runner.scored.is_empty(),
            Condition::RunnerCreditsBelow(n, _) => game?.runner.credits < n,
            Condition::RemovableTag => Tags::can_pay_play_cost(self.tags()?.physical, d),
            Condition::TrashedCorpLastTurn => game?.last_runner.trashed_corp,
            Condition::TargetAvailable => {
                let g = game?;
                d.target()
                    .is_some_and(|t| corp_extra::selection::has_play_target(g, t))
            }
            Condition::TrashedDuringAccessLastTurn => {
                game?
                    .runner_state
                    .access_trash
                    .and_then(|serial| serial.checked_add(1))
                    == Some(game?.serial)
            }
            Condition::RanLastTurn(_) => match self {
                Self::Live(g) => g.last_runner.ran(),
                // A success implies a run. Its absence does not rule one out.
                Self::Forecast(f) => f.previous_success.filter(|&ran| ran)?,
                Self::Event(..) => return None,
            },
            Condition::UnsuccessfulLastTurn => {
                game?.failed_run.and_then(|serial| serial.checked_add(1)) == Some(game?.serial)
            }
            Condition::RunnerPoints(n) => game?.runner.points >= n.into(),
        })
    }

    fn tags(self) -> Option<Tags> {
        match self {
            Self::Live(g) => Some(g.tag_status()),
            Self::Forecast(f) => f.tags,
            Self::Event(v, _) => Some(v.runner.tags_with(v.runner.tags)),
        }
    }

    fn previous_success(self) -> Option<bool> {
        Some(match self {
            Self::Live(g) => g.last_runner.succeeded(),
            Self::Forecast(f) => f.previous_success?,
            Self::Event(..) => return None,
        })
    }
}

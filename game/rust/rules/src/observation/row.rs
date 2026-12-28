//! Mechanical consequences of a visible subroutine. Policy and rendered
//! risk badges share the same interpretation, including conditional rows.
use crate::{PrintId, definition};
use trace7_cards::Subroutine;
use trace7_cards::ice::{Row, RowLabel};

#[derive(Clone, Default, PartialEq, Debug, Hash, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consequence {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub copy_sub: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub self_trash: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub safe_to_fire: bool,
    /// Risk depends on which installed cards could receive advancement.
    #[serde(skip)]
    pub advance: bool,
    /// Firing can move cards out of HQ and replenish R&D before access.
    #[serde(skip)]
    pub return_hq_to_rd: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tag: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trash: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<i64>,
    /// Internal typing for preventive decisions. Leave the wire preview unchanged.
    #[serde(skip)]
    pub net_damage: bool,
    /// An offered alternate payment for this consequence.
    #[serde(skip)]
    pub pay_instead: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit_loss: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub credit: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub core: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runner_gain: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub damage_per_tag: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ice_only: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub install_required: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_steal: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub return_to_grip: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_spend: bool,
    #[serde(skip)]
    pub requires_subtype: Option<&'static str>,
    #[serde(skip)]
    pub extra_condition: Option<&'static str>,
}

impl Consequence {
    fn mode(&mut self, mode: trace7_cards::ice::Mode) {
        use trace7_cards::ice::Mode;
        match mode {
            Mode::EndRun => self.end = Some("run"),
            Mode::NetDamage(amount) => self.damage = Some(i64::from(amount)),
            Mode::Mill(_) => (),
        }
    }
}

pub fn consequence(id: PrintId, row: Row) -> Option<Consequence> {
    if let RowLabel::Borrowed(template) = row.label {
        return consequence(
            template.print(),
            template.lookup().expect("Resolved row template"),
        );
    }
    let sub = row.instruction;
    use Subroutine::*;
    use trace7_cards::ice::{AfterDamage, InstallFrom, Penalty, Risk};
    let result = match sub {
        EndRun => Consequence {
            end: Some("run"),
            ..Default::default()
        },
        Copy(trace7_cards::ice::CopyScope::Class { .. }) => return None,
        Copy(_) => Consequence {
            copy_sub: true,
            ..Default::default()
        },
        PayOr { penalty, credits } => match penalty {
            Penalty::EndRun => Consequence {
                end: Some("unless"),
                ..Default::default()
            },
            Penalty::Tag => Consequence {
                tag: true,
                ..Default::default()
            },
            Penalty::TrashProgram => Consequence {
                trash: true,
                ..Default::default()
            },
            Penalty::NetDamage(n) => Consequence {
                pay_instead: Some(i64::from(credits)),
                damage: Some(i64::from(n)),
                ..Default::default()
            },
        },
        NetUnlessJackOut(n) => Consequence {
            damage: Some(i64::from(n)),
            ..Default::default()
        },
        CorpPayToContinue(_) => Consequence {
            end: Some("conditional"),
            ..Default::default()
        },
        PayOrTrash(_) => Consequence {
            credit: true,
            trash: true,
            ..Default::default()
        },
        CoreOrEnd(trace7_cards::ice::CoreOffer::Suffer) => Consequence {
            damage: Some(1),
            core: true,
            end: Some("unless"),
            ..Default::default()
        },
        CoreOrEnd(_) => Consequence {
            damage: Some(1),
            end: Some("conditional"),
            ..Default::default()
        },
        RunnerGain(n) => Consequence {
            safe_to_fire: true,
            runner_gain: Some(i64::from(n)),
            ..Default::default()
        },
        GrantOtherIce | GrantNextIce | CopyNextRows => return None,
        OnFire(risk) | Dynamic(risk, _) | IfSubtype(_, risk, _) => match risk {
            Risk::CreditLoss(n) => Consequence {
                credit: true,
                credit_loss: Some(i64::from(n)),
                ..Default::default()
            },
            Risk::None | Risk::ReturnHqToRd => return None,
            Risk::Credits => Consequence {
                credit: true,
                ..Default::default()
            },
            Risk::DamageAndTagsPerTag => Consequence {
                damage_per_tag: true,
                tag: true,
                ..Default::default()
            },
            Risk::Damage(n) => Consequence {
                damage: Some(i64::from(n)),
                ..Default::default()
            },
            Risk::SelfTrash => Consequence {
                self_trash: true,
                ..Default::default()
            },
            Risk::TrashAndSelfTrash => Consequence {
                trash: true,
                self_trash: true,
                ..Default::default()
            },
            Risk::DamageAndSelfTrash(n) => Consequence {
                damage: Some(i64::from(n)),
                self_trash: true,
                ..Default::default()
            },
            Risk::Core(n) => Consequence {
                core: true,
                damage: Some(i64::from(n)),
                ..Default::default()
            },
            Risk::DamageOrTag(n) => Consequence {
                damage: Some(i64::from(n)),
                tag: true,
                ..Default::default()
            },
            Risk::CreditsOrTag => Consequence {
                credit: true,
                tag: true,
                ..Default::default()
            },
            Risk::EndOrTag => Consequence {
                end: Some("run"),
                tag: true,
                ..Default::default()
            },
            Risk::Tag => Consequence {
                tag: true,
                ..Default::default()
            },
            Risk::Trash => Consequence {
                trash: true,
                ..Default::default()
            },
            Risk::ConditionalEnd => Consequence {
                end: Some("conditional"),
                ..Default::default()
            },
            Risk::ConditionalEndAndCredits => Consequence {
                credit: true,
                end: Some("conditional"),
                ..Default::default()
            },
            Risk::ConditionalEndAndDamage(n) => Consequence {
                end: Some("conditional"),
                damage: Some(i64::from(n)),
                ..Default::default()
            },
            Risk::ConditionalEndAndTag => Consequence {
                end: Some("conditional"),
                tag: true,
                ..Default::default()
            },
            Risk::EndRun => Consequence {
                end: Some("run"),
                ..Default::default()
            },
            Risk::EndUnless => Consequence {
                end: Some("unless"),
                ..Default::default()
            },
        },
        Resolve(_) | Trace(_) => {
            let (effects, end) = match sub {
                Resolve(effects) => (effects, "run"),
                Trace(trace) => (trace.success, "conditional"),
                _ => unreachable!(),
            };
            let mut risk = Consequence::default();
            if matches!(sub, Trace(trace) if trace.margin_trash) {
                risk.trash = true;
            }
            for effect in effects {
                use trace7_cards::{CorpEffect, Effect};
                match effect {
                    Effect::Gain(_) => risk.credit = true,
                    Effect::IceTrash(_) => risk.trash = true,
                    Effect::PayIfAbleOrEndRun(n) => {
                        risk.end = Some("conditional");
                        risk.credit_loss = Some(i64::from(*n));
                    }
                    Effect::LoseClicksOrEnd(_) => risk.end = Some("conditional"),
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::TrashInstalled(_))) => {
                        risk.trash = true
                    }
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::InstallFrom(
                        trace7_cards::Origin::Top(n),
                    ))) => risk.install_from = Some(format!("rd{n}")),
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::Installed {
                        ..
                    })) if definition(id).and_then(|d| d.target()).is_some_and(|t| {
                        matches!(t.destination, trace7_cards::selection::Destination::Grip)
                    }) =>
                    {
                        risk.return_to_grip = true;
                    }
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::TrashFromHq)) => {
                        if let Some(trace7_cards::orders::Rule::TrashFromHq { effects, .. }) =
                            definition(id).and_then(|d| d.order_rule)
                            && effects.contains(&Effect::Corp(CorpEffect::EndRun))
                        {
                            risk.end = Some("conditional");
                        }
                    }
                    Effect::Corp(CorpEffect::EndRun) => risk.end = Some(end),
                    Effect::Damage(kind, n) | Effect::UnpreventableDamage(kind, n) => {
                        risk.damage = Some(i64::from(*n));
                        if *kind == trace7_cards::behavior::Damage::Core {
                            risk.core = true;
                        }
                    }
                    Effect::Tag(_) => risk.tag = true,
                    Effect::LimitRunAccess(0) | Effect::LockAccess => risk.no_steal = true,
                    Effect::Psi(_)
                        if definition(id).and_then(|d| d.psi).is_some_and(|rule| {
                            rule.on_different
                                .contains(&Effect::Corp(CorpEffect::EndRun))
                        }) =>
                    {
                        risk.end = Some("conditional")
                    }
                    Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::Installed {
                        ..
                    })) if definition(id).and_then(|d| d.target()).is_some_and(|t| {
                        matches!(t.destination, trace7_cards::selection::Destination::Trash)
                    }) =>
                    {
                        risk.trash = true
                    }
                    Effect::PreventRunSpending => risk.no_spend = true,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(n)) => {
                        risk.credit_loss = Some(i64::from(*n))
                    }
                    Effect::TrashSelf => {
                        risk.self_trash = true;
                        risk.safe_to_fire = matches!(sub, Resolve([Effect::TrashSelf]));
                    }
                    _ => (),
                }
            }
            if risk == Consequence::default() {
                return None;
            }
            risk
        }
        Damage(hit) => {
            let mut risk = Consequence {
                damage: Some(i64::from(hit.amount)),
                net_damage: hit.kind == trace7_cards::behavior::Damage::Net,
                ..Default::default()
            };
            if let Some(amount) = definition(id)
                .and_then(|d| d.ice)
                .and_then(|ice| ice.chosen_bonus(hit.kind))
            {
                risk.damage = Some(i64::from(hit.amount) + i64::from(amount));
            }
            if hit.kind == trace7_cards::behavior::Damage::Core {
                risk.core = true;
            }
            if let AfterDamage::EndIf { risk: key, .. } = hit.after {
                risk.end = Some("conditional");
                risk.extra_condition = Some(key);
            }
            risk
        }
        InstallIceInward => Consequence {
            install_from: Some("hqArchives".to_owned()),
            ice_only: Some("inward"),
            ..Default::default()
        },
        Gain(_) => Consequence {
            credit: true,
            ..Default::default()
        },
        LoseCredits(n) => Consequence {
            credit: true,
            credit_loss: Some(i64::from(n)),
            ..Default::default()
        },
        EndIf(_) => Consequence {
            end: Some("conditional"),
            ..Default::default()
        },
        Choose { first, otherwise } => {
            let mut risk = Consequence::default();
            for mode in [first, otherwise] {
                risk.mode(mode);
            }
            risk
        }
        EndUnlessNetDamage(n) => Consequence {
            end: Some("unless"),
            damage: Some(i64::from(n)),
            ..Default::default()
        },
        LoseClicks(_) | Strengthen(_) => return None,
        Tag(_) | TagUnlessPay { .. } => Consequence {
            tag: true,
            ..Default::default()
        },
        TrashAll(_) => Consequence {
            trash: true,
            ..Default::default()
        },
        Trash(rule) => {
            let mut risk = Consequence {
                trash: true,
                ..Default::default()
            };
            use trace7_cards::ice::{OnDecline, TrashChoice};
            match rule.alternative {
                TrashChoice::Before { other, .. } => risk.mode(other),
                TrashChoice::WithTargets { otherwise, .. } => match otherwise {
                    OnDecline::Damage(kind, n) => {
                        risk.damage = Some(n.into());
                        risk.core = kind == trace7_cards::behavior::Damage::Core;
                    }
                    OnDecline::EndRun => {
                        risk.end = Some(if rule.chooser.is_corp() {
                            "run"
                        } else {
                            "unless"
                        });
                    }
                },
                TrashChoice::None => (),
            }
            risk
        }
        Install(InstallFrom::Hq) => Consequence {
            install_from: Some("hq".to_owned()),
            ..Default::default()
        },
        Install(InstallFrom::FreeOtherIce) => Consequence {
            install_from: Some("hq".to_owned()),
            ice_only: Some("outer"),
            ..Default::default()
        },
        Install(InstallFrom::InwardFromHq) => Consequence {
            install_from: Some("hq".to_owned()),
            ice_only: Some("inward"),
            ..Default::default()
        },
        Install(InstallFrom::FreeProtectOther) => return None,
        Install(InstallFrom::FreeIceFromArchives) => Consequence {
            install_from: Some("archives".to_owned()),
            ice_only: Some("outer"),
            ..Default::default()
        },
        Install(InstallFrom::InwardTemporaryBioroid) => Consequence {
            install_from: Some("hqArchives".to_owned()),
            ice_only: Some("inwardBioroid"),
            ..Default::default()
        },
        Install(InstallFrom::Archives) => Consequence {
            install_from: Some("archives".to_owned()),
            install_required: true,
            ..Default::default()
        },
        Install(InstallFrom::FreeIceFromHq) => Consequence {
            install_from: Some("hq".to_owned()),
            ice_only: Some("outer"),
            ..Default::default()
        },
        Install(
            InstallFrom::HqOrArchives
            | InstallFrom::HqOrArchivesNamed
            | InstallFrom::FreeFromHqOrArchives,
        ) => Consequence {
            install_from: Some("hqArchives".to_owned()),
            ..Default::default()
        },
    };
    Some(result)
}

/// The part of a row a route can price without executing arbitrary callbacks.
/// Unknown consequences must never be silently treated as a harmless pass.
#[derive(
    Clone, Copy, Debug, Default, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
pub enum Passage {
    #[default]
    Other,
    Dormant,
    EndRun,
    Optional,
    Tags(u16),
    TagUnlessPay {
        credits: i16,
        tags: u8,
    },
    LoseCredits(i16),
    CreditFloor(i16),
    Gain(i16),
    PayOr {
        credits: i16,
        penalty: trace7_cards::ice::Penalty,
    },
    CorpPayToContinue(i16),
    EndUnlessNetDamage(u8),
    ConditionalStopOnHit,
    Damage {
        amount: u16,
        requires: Option<trace7_cards::ice::TagRequirement>,
        jack_out: bool,
    },
}

impl Passage {
    fn printed(id: PrintId, row: Row, effect: &Consequence) -> Self {
        use trace7_cards::{
            Effect,
            ice::{AfterDamage, Pick},
        };
        match row.instruction {
            // The public preview may announce a credit change without
            // quoting its size. A fixed printed instruction still determines
            // exactly how much remains for the next row.
            Subroutine::OnFire(_) => {
                let source = match row.label {
                    RowLabel::Borrowed(template) => template.print(),
                    RowLabel::GrantedBy(source, _) => source,
                    _ => id,
                };
                let mut steps = trace7_cards::effects(source, crate::Event::Subroutine);
                match (steps.next(), steps.next()) {
                    (Some(Effect::Corp(trace7_cards::CorpEffect::LoseRunnerCredits(n))), None) => {
                        Self::LoseCredits(n)
                    }
                    _ => Self::Other,
                }
            }
            Subroutine::EndRun => Self::EndRun,
            Subroutine::Tag(n) => Self::Tags(n.into()),
            Subroutine::TagUnlessPay { credits, tags } => Self::TagUnlessPay { credits, tags },
            Subroutine::LoseCredits(n) => Self::LoseCredits(n),
            Subroutine::Gain(n) => Self::Gain(n),
            Subroutine::EndIf(trace7_cards::ice::StopCondition::RunnerCreditsBelow(n)) => {
                Self::CreditFloor(n)
            }
            Subroutine::PayOr { credits, penalty } => Self::PayOr { credits, penalty },
            Subroutine::CorpPayToContinue(n) => Self::CorpPayToContinue(n),
            Subroutine::EndUnlessNetDamage(n) => Self::EndUnlessNetDamage(n),
            Subroutine::Damage(hit) if !matches!(hit.after, AfterDamage::EndIf { .. }) => {
                Self::Damage {
                    amount: effect.damage.unwrap_or_default() as u16,
                    requires: hit.requires,
                    jack_out: matches!(hit.after, AfterDamage::OfferJackOut),
                }
            }
            Subroutine::Damage(_) => Self::ConditionalStopOnHit,
            Subroutine::Resolve(
                [Effect::OptionalDraw(_) | Effect::IcePick(Pick::ShuffleIntoDeck)],
            ) => Self::Optional,
            _ => Self::Other,
        }
    }

    /// Only unbroken predecessors that the route allows to fire can supply tags.
    pub fn after_tags(self, runner: &super::Player, physical: i64) -> Self {
        match self {
            Self::Damage { requires, .. } if !runner.ice_hit_applies(requires, physical) => {
                Self::Dormant
            }
            _ => self,
        }
    }
}

/// A projected sequence carries only seat-visible Runner counters. Callers
/// feed the instructions they let fire, excluding a break or an earlier hit
/// already accounted for by the observation.
pub struct Sequence<'a> {
    runner: &'a super::Player,
    physical: i64,
}

pub struct Impact {
    pub passage: Passage,
    pub damage: i64,
}

impl<'a> Sequence<'a> {
    pub fn new(runner: &'a super::Player) -> Self {
        Self {
            runner,
            physical: runner.tags,
        }
    }

    pub fn fire(&mut self, row: &super::Row) -> Impact {
        let passage = if row.effect.safe_to_fire {
            Passage::Dormant
        } else {
            row.passage.after_tags(self.runner, self.physical)
        };
        let mut damage = 0;
        match passage {
            Passage::Tags(n) => self.physical += i64::from(n),
            Passage::Damage { amount, .. } => damage = i64::from(amount),
            Passage::Dormant => (),
            _ => {
                // Other effects can still describe a risk, e.g. optional
                // damage in place of ending the run.
                damage = row.effect.damage.unwrap_or_default();
                if row.effect.damage_per_tag {
                    let count = self.runner.effective_tags_with(self.physical);
                    damage += count;
                    self.physical += count;
                }
            }
        }
        Impact { passage, damage }
    }
}

impl super::Row {
    /// Project one known instruction of a hypothetical layout. A replacement
    /// is available only from the actual encounter, via the board observer.
    pub fn projected(id: PrintId, sub: Row) -> Self {
        Self::visible(id, sub, None)
    }

    /// The same row facts feed an actual encounter and a proposed installation.
    pub(super) fn visible(id: PrintId, sub: Row, replacement: Option<u16>) -> Self {
        let (effect, passage) = if let Some(n) = replacement {
            (
                Consequence {
                    damage: Some(n.into()),
                    net_damage: true,
                    ..Default::default()
                },
                Passage::Damage {
                    amount: n,
                    requires: None,
                    jack_out: false,
                },
            )
        } else {
            let mut effect = consequence(id, sub).unwrap_or_default();
            if let Subroutine::IfSubtype(kind, _, _) = sub.instruction {
                effect.requires_subtype = Some(kind);
            }
            effect.copy_sub = matches!(sub.instruction, Subroutine::Copy(_));
            effect.return_hq_to_rd = matches!(
                sub.instruction,
                Subroutine::Dynamic(trace7_cards::ice::Risk::ReturnHqToRd, _)
            );
            if let Subroutine::Resolve(effects) = sub.instruction {
                use trace7_cards::{CorpEffect, Effect};
                effect.advance = effects
                    .iter()
                    .any(|e| matches!(e, Effect::Corp(CorpEffect::OptionalAdvance { .. })));
            }
            let passage = Passage::printed(id, sub, &effect);
            (effect, passage)
        };
        Self {
            passage,
            displayed_end: effect.end.is_some(),
            effect,
            granted: sub.is_granted(),
            loses_clicks: replacement.is_none()
                && matches!(sub.instruction, Subroutine::LoseClicks(_)),
            ..Default::default()
        }
    }

    pub fn unresolved(&self) -> bool {
        !self.broken && !self.fired
    }

    /// Credit exposure for strategic decisions. A generic risk badge
    /// does not erase a fixed loss from an executable instruction.
    pub fn credit_loss(&self) -> Option<i64> {
        match self.passage {
            Passage::LoseCredits(n) => Some(i64::from(n)),
            _ => self.effect.credit_loss,
        }
    }

    /// Apply a known or proposed declaration to an unresolved conditional
    /// preview. Preserve the displayed row and its slot even when dormant.
    pub fn resolve_subtype(&mut self, has_type: impl FnOnce(&str) -> bool) {
        let Some(kind) = self.effect.requires_subtype.take() else {
            return;
        };
        if !has_type(kind) {
            self.effect = Consequence {
                safe_to_fire: true,
                ..Default::default()
            };
            self.passage = Passage::Dormant;
        } else if self.effect.end == Some("conditional") {
            self.effect.end = Some("run");
            self.passage = Passage::EndRun;
        }
    }

    pub(super) fn resolve_stop(&mut self, active: bool) {
        if active {
            self.effect.end = Some("run");
        } else {
            self.effect.end = None;
            self.effect.safe_to_fire = true;
            self.passage = Passage::Dormant;
        }
    }
}

/// Hypotheses are built from the candidate print alone. Only observed rows
/// may carry grants, replacements or live break status.
pub fn printed_rows(id: PrintId, stats: Option<trace7_cards::behavior::Stats>) -> Vec<super::Row> {
    let Some(card) = definition(id) else {
        return vec![];
    };
    let Some(ice) = card.ice else {
        return vec![];
    };
    let blocked = stats.is_some_and(|s| card.blocks_sub_spending(s.threat));
    let mut stable = true;
    ice.subs
        .iter()
        .enumerate()
        .map(|(i, &instruction)| {
            let sub = Row {
                label: RowLabel::Printed(i),
                instruction,
            };
            let mut row =
                super::Row::projected(id, if blocked { sub.without_spending() } else { sub });
            if stable
                && let Subroutine::EndIf(test) = instruction
                && let Some(s) = stats
            {
                row.resolve_stop(test.met(s));
            }
            stable &= matches!(instruction, Subroutine::EndIf(_) | Subroutine::EndRun);
            row
        })
        .collect()
}

/// Ordered pool effects only. Run credits cannot pay either a mandatory
/// loss or the reserve required immediately before a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolPass {
    pub loss: i64,
    pub reserve: i64,
}

impl PoolPass {
    pub fn available(self, pool: i64) -> bool {
        pool >= self.loss + self.reserve
    }

    /// Adding a grant or replacing a row can invalidate this simple path.
    pub fn from_rows(rows: &[super::Row]) -> Option<Self> {
        let mut loss = 0;
        let mut required = None;
        for row in rows.iter().filter(|r| r.unresolved()) {
            match row.passage {
                Passage::LoseCredits(n) => loss += i64::from(n),
                Passage::CreditFloor(n) => {
                    required = Some(required.unwrap_or(0).max(loss + i64::from(n)))
                }
                Passage::Dormant => (),
                _ => return None,
            }
        }
        Some(Self {
            loss,
            reserve: (required? - loss).max(0),
        })
    }
}

/// An encounter cost must be paid to continue. The separate tag effect
/// can be prevented after the Runner chooses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncounterTag {
    Cost(u8),
    Effect(u8),
}

impl super::Card {
    pub fn pool_pass(&self) -> Option<PoolPass> {
        PoolPass::from_rows(&self.forecast_rows(None))
    }

    pub fn encounter_tag(&self) -> Option<EncounterTag> {
        use trace7_cards::{Effect, Event, effects};
        if self.suppressed {
            return None;
        }
        effects(self.id.or(self.seen_id)?, Event::Encountered).find_map(|e| match e {
            Effect::EndUnlessTagged(n) => Some(EncounterTag::Cost(n)),
            Effect::TakeTagOrEnd(n) => Some(EncounterTag::Effect(n)),
            _ => None,
        })
    }

    pub fn printed_abilities_locked(&self, runner: &super::Player) -> bool {
        runner
            .passage
            .printed_ice_locks
            .iter()
            .any(|name| self.ice_has_type(name))
    }

    /// Evaluate the visible printed ability independently of whether a
    /// particular route has the resources to use it.
    pub fn printed_break(&self, runner: &super::Player) -> Option<trace7_cards::ice::PrintedBreak> {
        if self.suppressed || self.printed_abilities_locked(runner) {
            return None;
        }
        definition(self.id.or(self.seen_id)?)?
            .printed_break()
            .filter(|b| b.permitted(|| runner.tagged()))
    }

    pub fn printed_break_price(
        &self,
        runner: &super::Player,
        stats: Option<trace7_cards::behavior::Stats>,
    ) -> Option<(i64, i64)> {
        let ability = self.printed_break(runner)?;
        let rows = self
            .forecast_rows(stats)
            .iter()
            .filter(|r| {
                r.unresolved()
                    && !r.effect.safe_to_fire
                    && r.passage.after_tags(runner, runner.tags) != Passage::Dormant
            })
            .count();
        Some(ability.price(rows))
    }

    pub fn forecast_rows(
        &self,
        stats: Option<trace7_cards::behavior::Stats>,
    ) -> std::borrow::Cow<'_, [super::Row]> {
        // A rezzed card has a live row list. Losing its final printed
        // subroutine leaves an empty list, not an unknown layout.
        if !self.rezzed
            && self.subs.is_empty()
            && !self.suppressed
            && let Some(id) = self.id.or(self.seen_id)
        {
            return std::borrow::Cow::Owned(printed_rows(id, stats));
        }
        std::borrow::Cow::Borrowed(&self.subs)
    }
}

#[test]
fn projected_passage_uses_the_replacement_instead_of_the_granted_tag() {
    let id = crate::id("doomscroll").unwrap();
    let granted = Row {
        label: RowLabel::Granted(trace7_cards::ability::Text::Key("Tag")),
        instruction: Subroutine::Tag(2),
    };
    let original = super::Row::visible(id, granted, None);
    let replaced = super::Row::visible(id, granted, Some(1));
    assert!(original.granted && replaced.granted);
    assert_eq!(original.passage, Passage::Tags(2));
    assert_eq!(
        replaced.passage,
        Passage::Damage {
            amount: 1,
            jack_out: false,
            requires: None
        }
    );
    assert_eq!(replaced.effect.damage, Some(1));
    assert!(!replaced.effect.tag);
}

#[test]
fn projected_passage_preserves_the_pool_at_each_stop_after_a_break_or_grant() {
    let id = crate::id("whitespace").unwrap();
    let mut rows = printed_rows(id, None);
    assert_eq!(rows[0].credit_loss(), Some(3));
    assert!(rows[0].effect.credit);
    assert_eq!(rows[0].effect.credit_loss, None);
    let pass = PoolPass::from_rows(&rows).unwrap();
    assert_eq!(pass.loss, 3);
    assert!(!pass.available(9));
    assert!(pass.available(10));
    // A second copy of the first instruction requires a second loss,
    // but never a second payment for an instruction already resolved.
    let mut grant = rows[0].clone();
    grant.granted = true;
    rows.insert(0, grant);
    let pass = PoolPass::from_rows(&rows).unwrap();
    assert_eq!((pass.loss, pass.reserve), (6, 7));
    rows[0].broken = true;
    rows[1].fired = true;
    let pass = PoolPass::from_rows(&rows).unwrap();
    assert_eq!(pass.loss, 0);
    assert!(pass.available(7));
    assert!(!pass.available(6));
    rows[0] = super::Row::visible(
        id,
        Row {
            label: RowLabel::Printed(0),
            instruction: Subroutine::LoseCredits(3),
        },
        Some(1),
    );
    assert_eq!(PoolPass::from_rows(&rows), None);
}

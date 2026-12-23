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
    pub extra_condition: Option<&'static str>,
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
        TrashThisIce => Consequence {
            self_trash: true,
            safe_to_fire: true,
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
        MandatoryPayment(n) => Consequence {
            end: Some("conditional"),
            credit_loss: Some(i64::from(n)),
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
            Risk::None => return None,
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
                    Effect::TrashSelf => risk.self_trash = true,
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
        MillOrNet(n) => Consequence {
            damage: Some(i64::from(n)),
            ..Default::default()
        },
        EndUnlessNetDamage(n) => Consequence {
            end: Some("unless"),
            damage: Some(i64::from(n)),
            ..Default::default()
        },
        OptionalAdvance | LoseClicks(_) | Strengthen(_) => return None,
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
            use trace7_cards::ice::TrashChoice;
            match rule.alternative {
                TrashChoice::DeclineCore => {
                    risk.damage = Some(1);
                    risk.core = true;
                }
                TrashChoice::PayOrEnd { .. } | TrashChoice::DeclineEnds => {
                    risk.end = Some("unless")
                }
                TrashChoice::SelectOrEnd | TrashChoice::EndOrTrash | TrashChoice::ThenEnd => {
                    risk.end = Some("run")
                }
                _ => (),
            }
            if rule.gain > 0 {
                risk.credit = true;
            }
            if rule.trash_source {
                risk.self_trash = true;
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
        PreventStealTrash => Consequence {
            no_steal: true,
            ..Default::default()
        },
    };
    Some(result)
}

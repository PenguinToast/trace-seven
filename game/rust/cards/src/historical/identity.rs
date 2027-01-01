use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Confirmation, Decision, Label, Prompt, when};
use crate::bonuses::{Bonuses, Spend, TrashReason};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

fn sportsmetal(_: &crate::behavior::Context) -> Decision {
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Source,
        yes: Branch::steps(
            Label::Choice(Number("Gain {0} credits", 2)),
            &[Effect::Gain(2)],
        ),
        no: Branch::steps(
            Label::Choice(Number("Draw {0} cards", 2)),
            &[Effect::Draw(2)],
        ),
    })
}

pub(crate) const fn exile<const DRAW: u8>() -> Definition {
    Definition {
        ai: &[Hint::ExtraDraw],
        reactions: const {
            &[Reaction::new(Event::HeapInstalled, |g| {
                OrderHint::draw(g, Side::Runner, DRAW)
            })]
        },
        triggers: const {
            &[crate::on_printed_subject(
                Event::HeapInstalled,
                |_, card| {
                    (card.card().kind == trace7_catalog::Kind::Program)
                        .then_some(Effect::Draw(DRAW))
                },
            )]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn grndl(credits: i16) -> Definition {
    Definition {
        bonuses: Bonuses {
            starting_credits: credits,
            starting_bad_pub: 1,
            ..Bonuses::NONE
        },
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "skorpios_defense_systems_persuasive_power",
        &Definition {
            modifiers: &[Modifier::RemoveBeforeHeap],
            ..Definition::EMPTY
        },
    ),
    (
        "chronos_protocol_selective_mind_mapping",
        &Definition {
            modifiers: &[Modifier::ChooseFirstNet],
            ..Definition::EMPTY
        },
    ),
    ("jinteki_biotech_life_imagined", &biotech(false)),
    (
        "next_design_guarding_the_net",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                filter: crate::orders::Filter::Ice,
                unprotected: true,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[on(
                Event::Setup,
                Effect::Corp(CorpEffect::Build(crate::orders::Build::Protect {
                    left: 3,
                    refill: 5,
                })),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "titan_transnational_investing_in_your_future",
        &Definition {
            triggers: &[crate::on_subject(Event::Scored, |uid| {
                Effect::Corp(CorpEffect::CounterOnScored(uid))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_foundry_refining_the_process",
        &Definition {
            ai: &[crate::ai::Hint::SearchRezzedCopy],
            triggers: &[crate::on_subject(Event::FirstIceRezzed, |uid| {
                Effect::Corp(CorpEffect::SearchRezzed(uid))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "new_angeles_sol_your_news",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Corp(CorpEffect::PlayCurrent)),
                on(Event::Stolen, Effect::Corp(CorpEffect::PlayCurrent)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "edward_kim_humanitys_hammer",
        &Definition {
            triggers: &[crate::on_subject(Event::FirstOperationAccess, |uid| {
                Effect::Runner(RunnerEffect::TrashOnAccess(uid))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "nasir_meidan_cyber_explorer",
        &Definition {
            triggers: &[when(Event::EncounterAfterRez, |_| {
                Decision::Apply(|g| {
                    g.lose_credits(Side::Runner, g.context().stats.runner_credits);
                    g.gain(
                        Side::Runner,
                        g.count(crate::behavior::Count::EncounteredRezCost),
                    )
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "apex_invasive_predator",
        &Definition {
            modifiers: &[Modifier::VirtualResourcesOnly],
            triggers: &[on(
                Event::TurnStarted,
                Effect::RunnerPile(crate::selection::RunnerPile::InstallFacedown),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "silhouette_stealth_operative",
        &Definition {
            triggers: &[on(
                Event::FirstHqSuccess,
                Effect::RunnerPile(crate::selection::RunnerPile::ExposeOptional),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "leela_patel_trained_pragmatist",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::RunnerPile(crate::selection::RunnerPile::ReturnUnrezzed(Side::Runner)),
                ),
                on(
                    Event::Stolen,
                    Effect::RunnerPile(crate::selection::RunnerPile::ReturnUnrezzed(Side::Runner)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "adam_compulsive_hacker",
        &Definition {
            starting_rig: &[
                "always_be_running",
                "neutralize_all_threats",
                "safety_first",
                "find_the_truth",
            ],
            triggers: &[on(
                Event::OpeningStack,
                Effect::RunnerPile(crate::selection::RunnerPile::OmitStartingCard),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "akiko_nisei_head_case",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::BonusAccessRd,
                Key("Access 1 additional card"),
                Key("No effect"),
                &[Effect::Runner(RunnerEffect::ExtraAccess(1))],
                &[],
            )),
            triggers: &[on(Event::RdBreach, Effect::Psi(None))],
            ..Definition::EMPTY
        },
    ),
    (
        "ayla_bios_rahim_simulant_specialist",
        &Definition {
            storage: Some(crate::selection::Storage {
                faceup: Some(false),
                limit: 6,
                ..crate::selection::Storage::RUNNER
            }),
            triggers: &[on(
                Event::OpeningStack,
                Effect::HostOpening {
                    count: 6,
                    shuffle_back: 2,
                },
            )],
            abilities: &[click(
                &[Effect::RunnerPile(crate::selection::RunnerPile::TakeHeld)],
                |_| Offer {
                    label: crate::ability::Label::Brief,
                    badge: Badge::Verb(Key("Hand")),
                    ..Offer::new(Key("Add to grip"))
                },
            )
            .requires(Requirement::HostedPile)],
            ..Definition::EMPTY
        },
    ),
    (
        "freedom_khumalo_crypto_anarchist",
        &Definition {
            modifiers: &[Modifier::AccessTrashForPrintedCostInViruses],
            ..Definition::EMPTY
        },
    ),
    (
        "kabonesa_wu_netspace_thrillseeker",
        &Definition {
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::TemporaryProgram(1),
                ))],
                |_| Offer {
                    label: crate::ability::Label::Brief,
                    badge: Badge::Effect,
                    ..Offer::new(Key("Install"))
                },
            )],
            reactions: &[Reaction::when(Event::DiscardEnded, |f| {
                f.expiring_install()
            })],
            triggers: &[on(
                Event::DiscardEnded,
                Effect::RunnerPile(crate::selection::RunnerPile::ExpiringInstall),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mti_mwekundu_life_improved",
        &Definition {
            reactions: &[Reaction::when(Event::ServerReached, |f| {
                !f.used() && f.ice_in_hq()
            })],
            triggers: &[when(Event::ServerReached, |_| Decision::FromHand {
                prompt: "Install",
                eligible: |card| {
                    card.print.card().kind == trace7_catalog::Kind::Ice
                        && card.can_install_at_attacked_server
                },
                optional: true,
                then: |g, target| {
                    g.mark_used()?;
                    // Resolve the install and its interrupts before approaching
                    // the new innermost ice. No jack-out on a naked server.
                    g.queue(&[Effect::ApproachIce {
                        target,
                        offer_jack_out: g.approached_ice(),
                    }])?;
                    g.install_on_attacked_server(target, 0)
                },
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "omar_keung_conspiracy_theorist",
        &Definition {
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::Archives,
                    ..Run::ANY
                })],
                |_| Offer {
                    label: crate::ability::Label::Brief,
                    badge: Badge::Effect,
                    ..Offer::new(Key("Run Archives"))
                },
            )
            .once()],
            run_notes: crate::RunNotes {
                redirect: Some(&crate::Redirect::Optional {
                    from: crate::Central::Archives,
                    only_on_success: true,
                    stealth: 0,
                    prompt: "Choose a server",
                    choices: &[
                        crate::RedirectOption {
                            destination: crate::Central::Hq,
                            label: "HQ",
                            mode: "hq",
                        },
                        crate::RedirectOption {
                            destination: crate::Central::Rd,
                            label: "R&D",
                            mode: "rd",
                        },
                    ],
                }),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "steve_cambridge_master_grifter",
        &Definition {
            reactions: &[Reaction::when(Event::FirstHqSuccess, |f| {
                f.accessible_heap_len() >= 2
            })],
            triggers: &[on(
                Event::FirstHqSuccess,
                Effect::RunnerPile(crate::selection::RunnerPile::OfferHeapPair),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "haas_bioroid_architects_of_tomorrow",
        &Definition {
            turn_limits: &[TurnLimit::new("Rez", Usage::Source)],
            modifiers: &[Modifier::PassRezDiscount {
                subtype: "bioroid",
                amount: 4,
            }],
            triggers: &[on(
                Event::FirstMatchingIcePassed,
                Effect::Corp(CorpEffect::DiscountedSubtypeRez),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "saraswati_mnemonics_endless_exploration",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                remote: true,
                optional: false,
                filter: crate::orders::Filter::Root,
                purpose: false,
                prompt: "Install",
                after: Some(|_| Some(crate::orders::Benefit::AdvanceAndLockUntilCorp(1))),
                destination: Some("Choose a remote"),
                ..crate::orders::Install::DEFAULT
            })),
            abilities: &[action(
                Cost::ClickAndPay(1),
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    cost: Some(Number("Pay {0}₡", 1)),
                    ..Offer::new(crate::ability::Text::Join(
                        &Key("Install"),
                        &Key("Place 1 advancement counter"),
                    ))
                },
            )
            .requires(Requirement::InstallFromHq)],
            ..Definition::EMPTY
        },
    ),
    (
        "asa_group_security_through_vigilance",
        &Definition {
            triggers: &[crate::on_subject(Event::FirstCorpInstall, |target| {
                Effect::Corp(CorpEffect::InstallAtSubject(
                    crate::orders::InstallSite::Incoming(target),
                ))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "419_amoral_scammer",
        &Definition {
            triggers: &[crate::on_subject(Event::FirstCorpInstall, |target| {
                Effect::Corp(CorpEffect::OfferExposure {
                    target,
                    price: 1,
                    prevent: false,
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "azmari_edtech_shaping_the_future",
        &Definition {
            modifiers: &[Modifier::NamedTypeIncome(2)],
            triggers: &[
                on(Event::DiscardEnded, Effect::Corp(CorpEffect::NameType)),
                on(Event::MatchingRunnerCard, Effect::Gain(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "aginfusion_new_miracles_for_a_new_world",
        &Definition {
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[
                    Effect::Corp(CorpEffect::TrashApproachedIce),
                    Effect::Corp(CorpEffect::RedirectEncounter),
                ],
                |_| Offer {
                    badge: Badge::Verb(Key("Redirect")),
                    cost: Some(Key("Trash ice")),
                    ..Offer::new(Key("Choose a server"))
                },
            )
            .once()
            .requires(Requirement::ApproachingUnrezzed)],
            ..Definition::EMPTY
        },
    ),
    (
        "hayley_kaplan_universal_scholar",
        &Definition {
            triggers: &[crate::on_print(Event::FirstRunnerInstall, |id| {
                Some(Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    amount: 0,
                    cards: crate::selection::GripInstall::SameType(id.card().kind),
                }))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "gagarin_deep_space_expanding_the_horizon",
        &Definition {
            modifiers: &[Modifier::RemoteAccessCost(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "acme_consulting_the_truth_you_need",
        &Definition {
            modifiers: &[Modifier::OutermostEncounterTags(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "sync_everything_everywhere",
        &Definition {
            identity_caption: Some("Flip identity"),
            modifiers: &[Modifier::TagActionCosts {
                remove_surcharge: 1,
                reverse_trash_discount: 2,
            }],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Flip identity"))
                },
            )],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| {
                    g.flip()?;
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "null_whistleblower",
        &Definition {
            reactions: &[Reaction::when(Event::EncounteredIce, |g| {
                !g.used() && g.grip_size() > 0
            })],
            triggers: &[on(
                Event::EncounteredIce,
                Effect::RunnerPile(crate::selection::RunnerPile::TrashToWeakenIce(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "rielle_kit_peddler_transhuman",
        &Definition {
            modifiers: &[Modifier::FirstEncounterSubtype(Class::CodeGate)],
            ..Definition::EMPTY
        },
    ),
    (
        "weyland_consortium_builder_of_nations",
        &Definition {
            turn_limits: &[TurnLimit::new("Meat damage", Usage::Source)],
            triggers: &[on(
                Event::FirstAdvancedEncounterEnded,
                Effect::Damage(crate::behavior::Damage::Meat, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nero_severn_information_broker",
        &Definition {
            reactions: &[Reaction::when(Event::EncounteredIce, |g| {
                !g.used() && g.encountering_subtype("sentry")
            })],
            triggers: &[when(Event::EncounteredIce, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Jack out before the next subroutine?")),
                    yes: Branch::immediate(
                        Label::Answer,
                        Immediate::Together(&[Immediate::MarkUsed, Immediate::JackOut]),
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "tennin_institute_the_secrets_within",
        &Definition {
            reactions: &[Reaction::after_runner_turn(|successful| !successful)],
            triggers: &[on(
                Event::TurnStarted,
                order(Orders::OptionalPlaceAnywhere(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "jemison_astronautics_sacrifice_audacity_success",
        &Definition {
            forfeit_reward: Some(|points| {
                let counters = u8::try_from(points.checked_add(1)?).ok()?;
                (counters > 0).then_some(order(Orders::PlaceAnywhere(counters)))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "blue_sun_powering_the_future",
        &Definition {
            triggers: &[on(Event::TurnStarted, order(Orders::RefundRez))],
            ..Definition::EMPTY
        },
    ),
    (
        "sso_industries_fueling_innovation",
        &Definition {
            reactions: &[Reaction::when(Event::DiscardEnded, |g| {
                g.faceup_points() > 0
            })],
            triggers: &[on(Event::DiscardEnded, order(Orders::AdvanceFreshIce))],
            ..Definition::EMPTY
        },
    ),
    (
        "khan_savvy_skiptracer",
        &Definition {
            triggers: &[on(
                Event::FirstIcePassed,
                Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    cards: crate::selection::GripInstall::Icebreaker,
                    amount: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "harishchandra_ent_where_youre_the_star",
        &Definition {
            modifiers: &[Modifier::OpenGripWhileTagged],
            ..Definition::EMPTY
        },
    ),
    (
        "seidr_laboratories_destiny_defined",
        &Definition {
            triggers: &[on(
                Event::FirstRunClickLost,
                Effect::Corp(CorpEffect::TopFromArchives),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "laramy_fisk_savvy_investor",
        &Definition {
            triggers: &[crate::Trigger::optional(Event::FirstCentralSuccess, || {
                Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Force the Corp to draw 1 card?")),
                    yes: Branch::steps(Label::Answer, &[Effect::DrawFor(Side::Corp, 1)]),
                    no: Branch::steps(Label::Answer, &[]),
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "nbn_making_news",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trace,
            bonuses: Bonuses::recurring(2, |purpose| matches!(purpose, Spend::Trace)),
            ..Definition::EMPTY
        },
    ),
    (
        "weyland_consortium_because_we_built_it",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::AdvanceIce,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Advance { card, .. } if card.card().kind == trace7_catalog::Kind::Ice),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "near_earth_hub_broadcast_center",
        &Definition {
            triggers: &[on(Event::FirstNewRemote, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "palana_foods_sustainable_growth",
        &Definition {
            turn_limits: &[TurnLimit::new("Income", Usage::Source)],
            triggers: &[on(Event::FirstRunnerDraw, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "spark_agency_worldswide_reach",
        &Definition {
            turn_limits: &[TurnLimit::new("Credit loss", Usage::Source)],
            triggers: &[when(Event::FirstAdvertisementRez, |_| {
                Decision::Apply(|g| {
                    g.lose_credits(Side::Runner, 1);
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "jinteki_replicating_perfection",
        &Definition {
            modifiers: &[Modifier::CentralRunBeforeRemote],
            ..Definition::EMPTY
        },
    ),
    (
        "haarpsichord_studios_entertainment_unleashed",
        &Definition {
            modifiers: &[Modifier::OneStealPerTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "the_outfit_family_owned_and_operated",
        &Definition {
            triggers: &[on(Event::BadPublicity, Effect::Gain(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "nisei_division_the_next_generation",
        &Definition {
            modifiers: &[Modifier::PsiIncome(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "haas_bioroid_stronger_together",
        &Definition {
            modifiers: &[Modifier::IceStrengthOf("bioroid", 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "nbn_the_world_is_yours",
        &Definition {
            modifiers: &[Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "cybernetics_division_humanity_upgraded",
        &Definition {
            modifiers: &[Modifier::MaxHand(-1), Modifier::MaxRunnerHand(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "cerebral_imaging_infinite_frontiers",
        &Definition {
            modifiers: &[Modifier::BaseHandFromCredits],
            ..Definition::EMPTY
        },
    ),
    (
        "industrial_genomics_growing_solutions",
        &Definition {
            modifiers: &[Modifier::TrashCostPerFacedownArchive(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "harmony_medtech_biomedical_pioneer",
        &Definition {
            modifiers: &[Modifier::SharedGoal(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "jinteki_personal_evolution",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Damage(crate::behavior::Damage::Net, 1),
                ),
                on(
                    Event::Stolen,
                    Effect::Damage(crate::behavior::Damage::Net, 1),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jinteki_potential_unleashed",
        &Definition {
            triggers: &[on(
                Event::NetDamageSuffered,
                Effect::TrashStack {
                    by: Side::Corp,
                    count: 1,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "noise_hacker_extraordinaire",
        &Definition {
            triggers: &[on(Event::VirusInstalled, Effect::TrashTopRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "iain_stirling_retired_spook",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).only_if(|g| g.corp_ahead())],
            triggers: &[on(Event::TurnStarted, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "haas_bioroid_engineering_the_future",
        &Definition {
            triggers: &[on(Event::FirstCorpInstall, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "weyland_consortium_building_a_better_world",
        &Definition {
            triggers: &[on(Event::TransactionPlayed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "sportsmetal_go_big_or_go_home",
        &Definition {
            triggers: &[
                when(Event::Scored, sportsmetal),
                when(Event::Stolen, sportsmetal),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "argus_security_protection_guaranteed",
        &Definition {
            triggers: &[crate::combat::Access::TagOrDamage {
                damage: 2,
                choose: |damage| Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::steps(Label::Choice(Key("Take 1 tag")), &[Effect::Tag(1)]),
                    no: Branch::impact(
                        Label::Choice(Number("{0} meat damage", damage.into())),
                        crate::combat::Impact::Damage(crate::behavior::Damage::Meat, damage.into()),
                    ),
                },
            }
            .on(Event::Stolen)],
            ..Definition::EMPTY
        },
    ),
    (
        "nbn_controlling_the_message",
        &Definition {
            triggers: &[when(Event::FirstInstalledCorpTrash, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Trace {0}", 4)),
                    yes: Branch::steps(Confirmation::Optional, &[Effect::Trace(Bid::ABILITY)]),
                    no: Branch::steps(Confirmation::Optional, &[]),
                })
            })],
            trace: Some(&Trace::new(
                4,
                Number("Give {0} tag", 1),
                &[Effect::UnpreventableTag(1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "jesminder_sareen_girl_behind_the_curtain",
        &Definition {
            modifiers: &[Modifier::PreventFirstTagEachRun],
            reactions: &[Reaction::when(Event::BeforeTag, |g| {
                g.first_tag_in_run() && g.incoming_tags() > 0
            })],
            triggers: &[on(Event::BeforeTag, Effect::AvoidTags(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "ken_express_tenma_disappeared_clone",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstRunEventPlayed)],
            triggers: &[on(Event::FirstRunEventPlayed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "liza_talking_thunder_prominent_legislator",
        &Definition {
            ai: &[Hint::ExtraDraw],
            triggers: &[
                on(Event::FirstCentralSuccess, Effect::Draw(2)),
                on(Event::FirstCentralSuccess, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "quetzal_free_spirit",
        &Definition {
            turn_limits: &[TurnLimit::new("Break 1", Usage::Source)],
            abilities: &[encounter(
                Cost::Pay(0),
                Encounter::ManualBreak(|ice, _| ice.has_subtype("barrier")),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break 1"))
                },
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "armand_geist_walker_tech_lord",
        &Definition {
            ai: &[Hint::ExtraDraw],
            reactions: &[Reaction::new(Event::PaidTrash, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::PaidTrash, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    ("exile_streethawk", &exile::<1>()),
    (
        "reina_roja_freedom_fighter",
        &Definition {
            modifiers: &[Modifier::FirstIceRezTax(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "los_data_hijacker",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstIceRezzed)],
            triggers: &[on(Event::FirstIceRezzed, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "maxx_maximum_punk_rock",
        &Definition {
            ai: &[Hint::ExtraDraw],
            triggers: &[
                on(
                    Event::TurnStarted,
                    Effect::TrashStack {
                        by: Side::Runner,
                        count: 2,
                    },
                ),
                on(Event::TurnStarted, Effect::Draw(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    ("grndl_power_unleashed", &grndl(5)),
    (
        "andromeda_dispossessed_ristie",
        &Definition {
            bonuses: Bonuses {
                opening_hand: 4,
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "ele_smoke_scovak_cynosure_of_the_net",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Icebreaker,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "nathaniel_gnat_hall_one_of_a_kind",
        &Definition {
            triggers: &[when(Event::TurnStarted, |ctx| {
                if ctx.stats.grip <= 2 {
                    Decision::Apply(|g| g.gain(Side::Runner, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    // Sunny's two link are printed. The Professor changes influence at deck registration.
    ("sunny_lebeau_security_specialist", &Definition::EMPTY),
    ("the_professor_keeper_of_knowledge", &Definition::EMPTY),
    // The faction restriction is enforced at deck registration.
    ("custom_biotics_engineered_for_success", &Definition::EMPTY),
    (
        "valencia_estevez_the_angel_of_cayambe",
        &Definition {
            bonuses: Bonuses {
                starting_bad_pub: 1,
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "whizzard_master_gamer",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ActualTrash,
            bonuses: Bonuses::recurring(3, |spend| {
                matches!(
                    spend,
                    Spend::Trash {
                        reason: TrashReason::Installed | TrashReason::Other,
                        ..
                    }
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "chaos_theory_wunderkind",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "alice_merchant_clan_agitator",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: false,
                prompt: crate::ability::Text::Key("Trash"),
                effects: &[],
            }),
            triggers: &[on(
                Event::FirstArchivesSuccess,
                selection(Selection::TrashFromHq),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "gabriel_santiago_consummate_professional",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstHqSuccess)],
            triggers: &[on(Event::FirstHqSuccess, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "kate_mac_mccaffrey_digital_tinker",
        &Definition {
            modifiers: &[Modifier::FirstHardwareOrProgramDiscount(1)],
            ..Definition::EMPTY
        },
    ),
];

pub(crate) const fn biotech(reboot: bool) -> Definition {
    use crate::orders::Placement;
    const fn abilities(n: i16) -> [(crate::ability::Text, Effect); 3] {
        [
            (
                Key("2 net damage"),
                Effect::Damage(crate::behavior::Damage::Net, 2),
            ),
            (
                Key("Shuffle Archives into R&D"),
                Effect::Corp(CorpEffect::ShuffleArchives),
            ),
            (
                Number("Place {0} advancement counters", n as i32),
                Effect::Corp(CorpEffect::Orders(Orders::PlaceOn {
                    count: n,
                    target: Placement::Advanceable,
                })),
            ),
        ]
    }
    const HISTORICAL: [(crate::ability::Text, Effect); 3] = abilities(4);
    const REBOOT: [(crate::ability::Text, Effect); 3] = abilities(5);
    const TRIGGERS: &[crate::Trigger] = &[on(Event::Setup, Effect::Corp(CorpEffect::ChooseFace))];
    const FLIP: &[crate::Ability] = &[action(
        Cost::Click(3),
        &[Effect::Corp(CorpEffect::RevealFace)],
        |_| Offer {
            badge: Badge::Hidden,
            ..Offer::new(Key("Flip identity"))
        },
    )
    .requires(Requirement::Face(0))];
    Definition {
        identity_caption: Some("Flip identity"),
        identity_faces: if reboot { &REBOOT } else { &HISTORICAL },
        triggers: TRIGGERS,
        abilities: FLIP,
        ..Definition::EMPTY
    }
}

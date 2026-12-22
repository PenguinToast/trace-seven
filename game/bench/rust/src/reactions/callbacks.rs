//! Checkpoint vocabulary for suspended reactions. The variant names are
//! stable wire IDs. Function addresses, module paths and declaration order
//! can change between builds without affecting a saved reaction.
use super::{Action, Game, Result};

macro_rules! callbacks {
    ($name:ident($($arg:ident : $ty:ty),*) { $($id:ident => $path:path,)* }) => {
        #[derive(Debug, Clone, Copy)]
        pub(crate) enum $name {
            $($id,)*
            // Synthetic listeners in stack tests never enter a live game.
            #[cfg(test)]
            Test(fn(&mut Game, $($ty),*) -> Result),
        }

        impl $name {
            pub(crate) fn call(self, g: &mut Game, $($arg: $ty),*) -> Result {
                let run: fn(&mut Game, $($ty),*) -> Result = match self {
                    $(Self::$id => $path,)*
                    #[cfg(test)]
                    Self::Test(f) => f,
                };
                run(g, $($arg),*)
            }
        }

        #[cfg(feature = "checkpoint")]
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(
                &self, serializer: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(match self {
                    $(Self::$id => stringify!($id),)*
                    #[cfg(test)]
                    Self::Test(_) => return Err(serde::ser::Error::custom("Synthetic callback")),
                })
            }
        }

        #[cfg(feature = "checkpoint")]
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                // Match directly on the decoder's buffer, including when
                // a checkpoint is streamed and cannot lend a static name.
                struct Symbol;
                impl serde::de::Visitor<'_> for Symbol {
                    type Value = $name;

                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str(concat!("a registered reaction ", stringify!($name)))
                    }

                    fn visit_str<E: serde::de::Error>(self, id: &str) -> std::result::Result<$name, E> {
                        match id {
                            $(stringify!($id) => Ok($name::$id),)*
                            _ => Err(E::custom(concat!("Unknown reaction ", stringify!($name)))),
                        }
                    }
                }
                d.deserialize_str(Symbol)
            }
        }
    }
}

fn no_op(_: &mut Game) -> Result {
    Ok(())
}

fn inert(_: &mut Game, _: Action) -> Result {
    Ok(())
}

callbacks! {
    Handler(action: Action) {
        AdvanceSacrifice => crate::servers::on_advance_sacrifice,
        AdvanceWeyland => crate::servers::on_advance_weyland,
        Argus => crate::run::argus,
        Baker => crate::rig::baker::on_baker,
        Bangun => crate::servers::installs::bangun,
        BreachRig => crate::effects::breach::fire,
        BreakCharge => crate::breakers::listeners::charge,
        BreakFarmer => crate::breakers::listeners::farmer,
        BreakTailor => crate::breakers::listeners::tailor,
        BypassOffer => crate::encounter::bypass::offer,
        BypassTag => crate::encounter::bypass::on_bypass_tag,
        ChangeCentral => crate::run::on_change_central,
        CorpCountdown => crate::servers::roots::turn::countdown,
        CorpTurn => crate::servers::roots::turn::resolve,
        DamageAniccam => crate::encounter::reactions::aniccam,
        DamageClone => crate::encounter::reactions::on_damage_clone,
        DamageOffer => crate::encounter::reactions::offer,
        DamageRecover => crate::encounter::reactions::recover,
        Dividend => crate::corp::agendas::dividends::fire,
        EncounterInstruction => crate::encounter::entry::before_instruction,
        EncounterSelect => crate::encounter::entry::selected,
        EncounterZato => crate::encounter::zato::begin,
        EndAgenda => crate::servers::roots::agendas::end,
        FullBreakLethe => crate::breakers::listeners::lethe,
        FullBreakReward => crate::breakers::listeners::reward,
        Groove => crate::rig::challenge::groove,
        HqInert => crate::reactions::hq::on_hq_inert,
        HqPower => crate::reactions::hq::power,
        IdentityActionEnd => crate::identity::on_identity_action_end,
        IdentitySuccess => crate::identity::resolve_success,
        IdentityTurnEnd => crate::rig::draw::identity_end,
        InstallIdentity => crate::rig::install::identity,
        IntrinsicRez => crate::servers::roots::rez::intrinsic,
        KnowledgeSeeker => crate::encounter::on_knowledge_seeker,
        Manifold => crate::servers::roots::on_manifold,
        Mercia => crate::servers::roots::mercia,
        Mercury => crate::identity::on_mercury,
        NoOp => inert,
        ObIncome => crate::identity::ob::on_ob_income,
        ObInert => crate::identity::ob::on_ob_inert,
        ObLamplighter => crate::identity::ob::lamplighter,
        ObTrash => crate::identity::ob::on_ob_trash,
        OfferRepeat => crate::servers::roots::agendas::offer_repeat,
        OuterPass => crate::rig::outer_pass,
        Padma => crate::rig::on_padma,
        PassIce => crate::encounter::pass::ice,
        PrintedInstall => crate::rig::install::printed,
        PrintedScore => crate::corp::agendas::order::printed,
        PurgeIncome => crate::rig::hosts::on_purge_income,
        PurgeRig => crate::rig::hosts::purge_listener,
        RezBarry => crate::rig::offers::barry_reaction,
        RezBrasilia => crate::approach::brasilia::boost,
        RezEcho => crate::servers::roots::rez::on_rez_echo,
        RezHarvester => crate::servers::roots::rez::on_rez_harvester,
        RezPrototype => crate::servers::roots::rez::on_rez_prototype,
        RezSaci => crate::servers::roots::rez::on_rez_saci,
        RezThunderbolt => crate::servers::roots::rez::grant,
        RigListener => crate::rig::install::listener,
        RigTurnEnd => crate::rig::draw::rig_end,
        RunEndAmaze => crate::rig::run_end::amaze,
        RunEndBoomerang => crate::rig::run_end::boomerang,
        RunEndEvent => crate::rig::run_end::event,
        RunEndIdentity => crate::rig::run_end::identity,
        RunEndRig => crate::rig::run_end::installed,
        RunStartCorp => crate::servers::roots::start_source,
        RunStartRig => crate::rig::run_start_ability,
        RunnerTurnIdentity => crate::rig::turn::identity,
        RunnerTurnRig => crate::rig::turn::installed,
        ScoreCompanion => crate::reactions::score::on_score_companion,
        ScoreDjupstad => crate::corp::agendas::order::djupstad,
        ScoreIssuaq => crate::corp::agendas::order::issuaq,
        ScoreLamplighter => crate::corp::agendas::order::lamplighter,
        ScoreMagistrate => crate::corp::agendas::order::magistrate,
        ScoreMalapert => crate::corp::agendas::order::malapert,
        ScoreMarrow => crate::rig::companions::marrow,
        ScorePhat => crate::corp::agendas::order::phat,
        ScorePoetri => crate::corp::agendas::order::poetri,
        ScorePower => crate::corp::agendas::order::power,
        ScorePowers => crate::corp::agendas::order::powers,
        ScorePrecision => crate::corp::agendas::order::precision,
        ScoreRunnerOffer => crate::reactions::score::on_score_runner_offer,
        ScoreSalvo => crate::corp::agendas::order::salvo,
        ScoreTao => crate::reactions::score::on_score_tao,
        ScoreTucana => crate::corp::agendas::order::tucana,
        ScoreVera => crate::corp::agendas::order::vera,
        ScoreWord => crate::reactions::score::on_score_word,
        Shelter => crate::rig::resources::shelter,
        SpendInstalled => crate::rig::credits::on_spend_installed,
        SpendOutside => crate::rig::credits::on_spend_outside,
        StealCacophony => crate::reactions::steal::on_steal_cacophony,
        StealCompanion => crate::reactions::steal::on_steal_companion,
        StealCompanionCredit => crate::reactions::steal::on_steal_companion_credit,
        StealDivested => crate::servers::roots::divest,
        StealEpiphany => crate::reactions::steal::on_steal_epiphany,
        StealLamplighter => crate::reactions::steal::on_steal_lamplighter,
        StealPhat => crate::reactions::steal::on_steal_phat,
        StealPoetri => crate::reactions::steal::poetri,
        StealPower => crate::reactions::steal::power,
        StealRunnerOffer => crate::reactions::steal::on_steal_runner_offer,
        StealTao => crate::reactions::steal::tao,
        StealThule => crate::reactions::steal::on_steal_thule,
        StealTucana => crate::corp::agendas::research::tucana,
        StealVera => crate::reactions::steal::on_steal_vera,
        Stoke => crate::servers::installs::stoke,
        StokeHq => crate::servers::installs::stoke_from_hq,
        StolenText => crate::corp::agendas::stolen_text,
        SuccessBurn => crate::rig::run_success::on_success_burn,
        SuccessCorp => crate::servers::roots::installed_success,
        SuccessEvent => crate::rig::run_success::event,
        SuccessIdentity => crate::rig::run_success::identity,
        SuccessRig => crate::rig::run_success::installed,
        Teia => crate::servers::installs::teia,
        Tranquility => crate::servers::installs::tranquility,
        TrashIncome => crate::servers::roots::rewards::on_trash_income,
        TrashInert => crate::run::trash::inert,
        TrashListener => crate::run::trash::installed,
        TrashLook => crate::encounter::reactions::on_trash_look,
        TrashPower => crate::run::trash::power,
        TrashPrinted => crate::run::trash::printed,
        TrashStorgotic => crate::encounter::reactions::on_trash_storgotic,
        WindowOfOpportunity => crate::rig::on_window_of_opportunity,
        WitchHunt => crate::game::on_witch_hunt,
    }
}

callbacks! {
    Finish() {
        ActionEnd => crate::game::on_action_end,
        Advance => crate::servers::on_advance,
        AfterHqTrash => crate::approach::after_hq_trash,
        AfterRemoval => crate::encounter::after_removal,
        AmbushAfterPurge => crate::run::breach_cards::on_ambush_after_purge,
        BakerRedirect => crate::rig::baker::redirect,
        BeforeApproach => crate::run::breach,
        BeginAccess => crate::run::begin_access,
        BreakWindow => crate::breakers::listeners::finish,
        Bypass => crate::encounter::bypass::on_bypass,
        Challenge => crate::rig::challenge::on_challenge,
        Chastushka => crate::effects::events::on_chastushka,
        CupellationPayment => crate::effects::breach::paid,
        DamageReceipts => crate::encounter::reactions::finish_receipts,
        DerezKnowledgeSeeker => crate::encounter::on_derez_knowledge_seeker,
        EncounterEnd => crate::encounter::after_encounter_end,
        EncounterPriority => crate::encounter::entry::priority,
        EnterEncounter => crate::encounter::entry::on_enter_encounter,
        EsaDamage => crate::encounter::reactions::on_esa_damage,
        CompleteAgenda => crate::corp::finish_agenda,
        FireAfterTrash => crate::encounter::on_fire_after_trash,
        IdentityAfterScore => crate::identity::after_score,
        NoOp => no_op,
        OperationTrash => crate::effects::on_operation_trash,
        PassMovement => crate::encounter::pass::movement,
        Plutus => crate::servers::roots::turn::on_plutus,
        RecycleAgenda => crate::corp::agendas::on_recycle_agenda,
        RepeatPaid => crate::servers::roots::agendas::paid_repeat,
        ResolveEncounter => crate::encounter::resolve,
        RestartRun => crate::encounter::on_restart_run,
        Resume => super::resume,
        ResumeInstall => crate::rig::resources::resume_install,
        ReturnToPass => crate::encounter::return_to_pass,
        RigInstall => crate::rig::install::finish,
        RunEnd => crate::run::complete_end,
        RunMode => crate::effects::after_run_mode,
        RunStart => crate::run::on_run_start,
        RyoTrash => crate::rig::on_ryo_trash,
        ScoreAgenda => crate::corp::on_score_agenda,
        SimulationReset => crate::effects::operations::selection::on_simulation_reset,
        Steal => crate::run::breach_cards::finish_steal,
        StopAfterEncounter => crate::run::after_encounter_end,
        SuccessfulRun => crate::run::after_success,
        TrashBreachSource => crate::rig::breach_tools::on_trash_breach_source,
        TurnEnd => crate::game::on_turn_end,
        TurnStart => crate::game::on_turn_start,
        Vic => crate::rig::draw::finish_vic,
    }
}

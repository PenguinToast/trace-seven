//! Resolve an acting seat's visible prompt to a physical board address.
//! Only the offline probe reads the independent UID-derived TypeScript labels.
//! Never use a matching print to choose among copies, even if only one is visible.
use super::{CardId, Encoder, Game, Kind, Phase, Side, card};
use crate::servers::Site;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod current;
mod shadow;

#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum Source {
    Identity(Side),
    Playing,
    Lockdown,
    Recovered,
    Deck,
    RunnerRemoved,
    Removed,
    OtherCorp(usize),
    PendingProgram,
    Held,
    Site(Site),
    Rig(usize),
    Hq(usize),
    Archive(usize),
    /// The listener still owns its public pre-trash face after the card
    /// leaves Archives. This is a run snapshot, never a hand index.
    RetainedGrid(usize),
    Heap(usize),
    Score(usize),
    RunnerScore(usize),
    Access,
}

fn source(g: &Game, visible: CardId) -> Option<Source> {
    if crate::reactions::ordering(g) {
        return None;
    }
    // Each seat has exactly one identity, whichever player owns the prompt.
    if card(visible).kind == Kind::Identity {
        return Some(Source::Identity(card(visible).side));
    }
    if crate::run::trash::Offer::current(g).is_some() {
        return g
            .servers
            .vaporframe
            .map(Source::Hq)
            .or_else(|| crate::reactions::running_source(g));
    }
    match g.phase {
        Phase::Access | Phase::AccessChoice if g.servers.prompt.is_none() => {
            g.run.as_ref()?;
            if let Some((i, _)) = g.rig.carnivore {
                Some(Source::Rig(i))
            } else if crate::reactions::access_trash(g).is_some() {
                crate::reactions::running_source(g)
            } else {
                Some(Source::Access)
            }
        }
        Phase::RootChoice => g.servers.prompt?.focus_source(g),
        Phase::Identity => crate::identity::focus_source(g),
        Phase::Program if g.rig.shackleton.is_some() => crate::breakers::focus_source(g),
        Phase::Program if g.rig.funding.is_none() => Some(Source::PendingProgram),
        Phase::Program => crate::rig::credits::focus_source(g, Some(Source::PendingProgram)),
        Phase::Funding => {
            if let Some(site) = g.rig.shackleton {
                return Some(Source::Site(site));
            }
            let target = if let Some(i) = g.rig.hosting_access {
                Some(Source::Rig(i))
            } else {
                (card(visible).kind != Kind::Agenda).then_some(Source::Access)
            };
            crate::rig::credits::focus_source(g, target)
        }
        Phase::Toll if g.rig.funding.is_some() => crate::rig::credits::focus_source(g, None),
        Phase::Toll if crate::reactions::current(g, "approachServer") => {
            crate::reactions::running_source(g)
        }
        Phase::RigChoice if g.rig.carnivore.is_none() => crate::rig::focus_source(g),
        Phase::Damage => crate::encounter::reactions::focus_source(g),
        Phase::IceRez if g.run.as_ref().is_some_and(|r| r.brasilia.is_some()) => {
            crate::reactions::running_source(g)
        }
        Phase::IceRez => match g.servers.barrier_source {
            Some((true, i)) => Some(Source::Archive(i)),
            Some((false, i)) => Some(Source::Hq(i)),
            None => crate::approach::rez_focus_source(g),
        },
        Phase::Agenda => crate::corp::agendas::focus_source(g),
        Phase::Effect if g.servers.prompt.is_none() => {
            if crate::reactions::current(g, "payment") {
                return crate::breakers::focus_source(g);
            }
            // An operation's sealed bid has no focus. Its funding menu
            // belongs to the actual account, never the lockdown itself.
            if g.effect.psi.is_some() {
                return crate::rig::credits::focus_source(g, None);
            }
            if g.run.as_ref().is_none_or(|r| r.slot.is_none()) {
                let target = if g.effect.sync {
                    Some(Source::Lockdown)
                } else if crate::reactions::current(g, "breach") {
                    crate::reactions::running_rig(g).map(Source::Rig)
                } else if g.effect.recovered.is_some() {
                    Some(Source::Recovered)
                } else {
                    crate::effects::focus_source(g)
                };
                if g.rig.funding.is_some() {
                    return crate::rig::credits::focus_source(g, target);
                }
                return target;
            }
            None
        }
        Phase::Replace if g.side == Side::Corp => g.servers.replacement_source(),
        Phase::EncounterChoice => crate::encounter::focus_source(g),
        Phase::Break | Phase::BreakerFunding => crate::breakers::focus_source(g),
        _ => None,
    }
}

impl Encoder {
    fn locate(&self, g: &Game, src: Source, visible: CardId) -> Option<usize> {
        let zone_slot = |zone, slot| {
            self.board
                .iter()
                .enumerate()
                .filter(|(_, r)| r[1] == zone)
                .nth(slot)
                .map(|(i, _)| i)
        };
        let index = match src {
            Source::Identity(side) => zone_slot(3 + side as i16, 0)?,
            Source::Rig(i) => usize::try_from(*self.rig_rows.get(i)?)
                .ok()?
                .checked_sub(1)?,
            Source::Site((server, ice, offset)) => {
                let site = self.site(server).0;
                let zone = if ice { 15 } else { 16 };
                let position = i16::try_from(offset + 1).ok()?;
                self.board
                    .iter()
                    .position(|r| r[1] == zone && r[2] == site && r[3] == position)?
            }
            Source::Hq(i) if g.side == Side::Corp => zone_slot(5, i)?,
            Source::Archive(i) if g.side.is_corp() || g.archives_public.get(i) == Some(&true) => {
                zone_slot(7, i)?
            }
            Source::Heap(i) => zone_slot(8, i)?,
            Source::Held if g.side.is_corp() => {
                g.identity.ob?.held?;
                zone_slot(11, crate::run::other_cards(g, Side::Corp).count())?
            }
            Source::Lockdown if g.delayed.lockdown == Some(visible) => {
                let action = crate::reactions::Source::lockdown(visible).resolve(g)?;
                zone_slot(11, action.corp_other?)?
            }
            Source::Score(i) => zone_slot(9, i)?,
            Source::OtherCorp(i) => zone_slot(11, i)?,
            Source::RunnerScore(i) => zone_slot(10, i)?,
            Source::Access => self.access_face(g, &self.board)?,
            Source::PendingProgram if g.side == Side::Runner => {
                if let Some((_, (name, true, slot))) = g.rig.pending_host() {
                    // The incoming child is appended after the installed
                    // programs on precisely this ice, never another copy.
                    let site = self.site(name).0;
                    let pos = i16::try_from(slot + 1).ok()?;
                    self.board
                        .iter()
                        .rposition(|r| r[1..4] == [17, site, pos])?
                } else if let Some(host) = g.rig.nested.attaching {
                    let parent = *self.rig_rows.get(host)?;
                    if parent == 0 || g.rig.program_id().is_none() {
                        return None;
                    }
                    // The pending child follows all installed siblings on
                    // its actual host, irrespective of their printed names.
                    self.board
                        .iter()
                        .rposition(|r| r[1] == 17 && r[20] == parent)?
                } else {
                    g.rig.other_program()?;
                    // projected_other puts an incoming unhosted program after
                    // the play area and set-asides, before later removals.
                    let prior = g
                        .revealed
                        .into_iter()
                        .chain(g.rig.nested.aside.iter().copied())
                        .filter(|&id| card(id).side == Side::Runner)
                        .count();
                    zone_slot(12, crate::run::other_cards(g, Side::Runner).count() + prior)?
                }
            }
            Source::Playing
                if card(visible).kind == Kind::Event && g.resolving == Some(visible) =>
            {
                zone_slot(12, crate::run::event_slot(g))?
            }
            // other_cards inserts parent operations, the active operation
            // and a recovered card together, before any later removals.
            Source::Playing | Source::Recovered => {
                let operation = g.resolving.filter(|&id| card(id).kind == Kind::Operation);
                let after = match src {
                    Source::Playing if operation == Some(visible) => 0,
                    Source::Recovered if g.effect.recovered == Some(visible) => {
                        usize::from(operation.is_some())
                    }
                    _ => return None,
                };
                let settled = g
                    .servers
                    .removed
                    .iter()
                    .filter(|&&id| card(id).side.is_corp())
                    .count()
                    + usize::from(g.delayed.lockdown.is_some());
                let start = g.delayed.commandment_slot.unwrap_or(settled).min(settled);
                zone_slot(11, start + g.delayed.operation_parents.len() + after)?
            }
            Source::RunnerRemoved => zone_slot(12, crate::run::last_runner_removal(g)?)?,
            Source::Removed => {
                if g.delayed.commandment_slot.is_some()
                    || g.effect.recovered.is_some()
                    || !g.effect.aside.is_empty()
                    || !g.delayed.operation_parents.is_empty()
                    || g.resolving.is_some_and(|id| card(id).side.is_corp())
                {
                    return None;
                }
                zone_slot(
                    11,
                    crate::run::other_cards(g, Side::Corp)
                        .count()
                        .checked_sub(1)?,
                )?
            }
            _ => return None,
        };
        // The address must still be visible. Never consult an underlying
        // hand, deck, hidden host, or referee ID to fill an empty face.
        (self.board.get(index)?[0] == visible as i16).then_some(index + 1)
    }

    fn resolve(&self, g: &Game, seen: Option<CardId>) -> Option<usize> {
        let id = seen?;
        self.locate(g, source(g, id)?, id)
    }
}

#[derive(Deserialize)]
struct Label<'a> {
    seed: &'a str,
    deal: usize,
    step: usize,
    seat: &'a str,
    row: usize,
    zone: i16,
    site: i16,
    position: i16,
    path: Option<&'a str>,
    id: Option<&'a str>,
    fallback: Vec<usize>,
    links: Option<Vec<shadow::Link>>,
    #[serde(borrow)]
    destinations: Option<Vec<(usize, &'a str, bool)>>,
    current: Option<Vec<i16>>,
}

#[derive(Default, Serialize)]
struct Counts {
    exact: usize,
    wrong: usize,
    unknown: usize,
}

impl Counts {
    fn record(&mut self, predicted: Option<usize>, target: usize, count: usize) {
        match predicted {
            Some(row) if row == target => self.exact += count,
            Some(_) => self.wrong += count,
            None => self.unknown += count,
        }
    }
}

#[derive(Default, Serialize)]
struct Seat {
    steps: usize,
    no_focus: usize,
    focused: Counts,
    physical: Counts,
    choices: Counts,
    physical_choices: Counts,
    choice_fallback_options: Counts,
    fallback_options: Counts,
    by_zone: BTreeMap<i16, Counts>,
    unresolved: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    links: Option<shadow::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    targets: Option<shadow::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<current::Report>,
}

#[derive(Default)]
pub(crate) struct Probe {
    seats: [Seat; 2],
    first_wrong: Option<Value>,
    with_links: Option<bool>,
    with_destinations: Option<bool>,
    with_current: Option<bool>,
}

impl Probe {
    pub(crate) fn observe(
        &mut self,
        g: &Game,
        encoder: &Encoder,
        (menu, words): (&[crate::game::Action], &[i16]),
        seen: Option<CardId>,
        (seed, step): (&str, usize),
        label: &Value,
    ) -> Result<(), &'static str> {
        let predicted = encoder.resolve(g, seen);
        // The presence of --links enables a separate copy of the compact
        // actions. No label, choice or future observation enters this copy.
        let enabled = label.get("links").is_some();
        if *self.with_links.get_or_insert(enabled) != enabled {
            return Err("Mixed linked and unlinked focus traces");
        }
        let shadow = if enabled {
            Some((
                encoder.shadow_sources(g, menu, seen, predicted)?,
                encoder.shadow_targets(g, menu, words)?,
            ))
        } else {
            None
        };
        let joint = label.get("current").is_some();
        if *self.with_current.get_or_insert(joint) != joint || joint && !enabled {
            return Err("Invalid or mixed current-link traces");
        }
        let proposal = match &shadow {
            Some((sources, targets)) if joint => Some(current::predict(
                g, encoder, seen, predicted, sources, targets,
            )?),
            _ => None,
        };
        let target = Label::deserialize(label).map_err(|_| "Missing or invalid focusTrace")?;
        let tagged = label.get("destinations").is_some();
        if tagged != target.destinations.is_some()
            || tagged && !enabled
            || *self.with_destinations.get_or_insert(tagged) != tagged
        {
            return Err("Invalid or mixed destination traces");
        }
        if target.seed != seed
            || target.step != step
            || target.seat != g.side.name()
            || seed
                .rsplit('/')
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                != Some(target.deal)
            || target.fallback.windows(2).any(|p| p[0] >= p[1])
            || target
                .fallback
                .last()
                .is_some_and(|&i| i >= encoder.choices.len())
        {
            return Err("Misaligned focusTrace");
        }
        let seat = &mut self.seats[g.side as usize];
        seat.steps += 1;
        let prefix = encoder.board.iter().take_while(|f| f[1] <= 17).count();
        if let Some(proposal) = proposal
            && let Some(wrong) = seat
                .current
                .get_or_insert_default()
                .check(g, encoder, proposal, &target, prefix)?
        {
            self.first_wrong.get_or_insert(wrong);
        }
        if let Some((sources, targets)) = shadow {
            for (patch, report, rows) in [
                (shadow::Patch::Source, &mut seat.links, sources),
                (shadow::Patch::Target, &mut seat.targets, targets),
            ] {
                if let Some(wrong) = report
                    .get_or_insert_default()
                    .check(encoder, &rows, prefix, &target, patch)?
                {
                    self.first_wrong.get_or_insert(wrong);
                }
            }
        }
        if target.row == 0 {
            if seen.is_some()
                || target.zone != 0
                || target.id.is_some()
                || !target.fallback.is_empty()
                || target.path.is_some()
                || target.position != 0
                || target.site != 0
            {
                return Err("Inconsistent absent focus");
            }
            seat.no_focus += 1;
            return Ok(());
        }
        if target.zone == 18 {
            // Detached faces are represented only by the full policy. They
            // remain unknown here, even if a compact synthetic slot exists.
            if target.row != prefix + 1
                || target.id != seen.map(|id| card(id).id.as_str())
                || target.path != Some("focus")
                || target.position != 0
                || target.site != 0
            {
                return Err("Invalid detached focus");
            }
        } else {
            if !matches!(target.zone,3..=13|15..=17)
                || target.row > prefix
                || matches!(target.path, None | Some("" | "focus"))
            {
                return Err("Focus outside projected board");
            }
            let face = encoder.board[target.row - 1];
            let print = (face[0] > 0).then(|| card(face[0] as CardId).id.as_str());
            if face[1..4] != [target.zone, target.site, target.position]
                || print != target.id
                || print.is_some() && print != seen.map(|id| card(id).id.as_str())
            {
                return Err("Inconsistent focus address");
            }
            seat.physical.record(predicted, target.row, 1);
        }
        seat.focused.record(predicted, target.row, 1);
        if g.phase.name() == "choice" {
            seat.choices.record(predicted, target.row, 1);
            if target.zone != 18 {
                seat.physical_choices.record(predicted, target.row, 1);
            }
            seat.choice_fallback_options
                .record(predicted, target.row, target.fallback.len());
        }
        seat.fallback_options
            .record(predicted, target.row, target.fallback.len());
        seat.by_zone
            .entry(target.zone)
            .or_default()
            .record(predicted, target.row, 1);
        if predicted.is_none() {
            *seat
                .unresolved
                .entry(format!("{:?}/{}", g.phase, target.zone))
                .or_default() += 1;
        } else if predicted != Some(target.row) {
            self.first_wrong.get_or_insert_with(|| {
                json!({"seed":seed,"step":step,
                "predicted":predicted,"expected":target.row})
            });
        }
        Ok(())
    }

    pub(crate) fn finish(self, replay: &Value) -> Value {
        json!({"passed":self.first_wrong.is_none(), "games":replay["games"], "steps":replay["steps"],
            "corp":self.seats[0], "runner":self.seats[1], "firstWrong":self.first_wrong})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn encode(g: &Game) -> Encoder {
        let mut e = Encoder::default();
        let mut menu = Vec::new();
        g.actions(&mut menu);
        e.encode(g, &[], &menu, None, &mut vec![]);
        e
    }

    #[test]
    fn operation_psi_funding_tracks_the_event_then_each_physical_account() {
        use crate::encounter::psi::Bid;
        let mut g = test_game(Side::Runner, &[], 4, 5);
        let event = id("overclock").unwrap();
        let account = id("cezve").unwrap();
        for _ in 0..2 {
            crate::rig::place(&mut g, account, 2, None).unwrap();
        }
        g.resolving = Some(event);
        let run = g.run.insert(Default::default());
        run.server = "hq";
        run.credits = 5;
        g.phase = Phase::Effect;
        g.delayed.lockdown = id("hyoubu_precog_manifold").ok();
        let mut bid = Bid::Runner(0);
        for (n, visible, expected) in [
            (1, event, Source::Playing),
            (0, account, Source::Rig(0)),
            (0, account, Source::Rig(1)),
        ] {
            assert!(bid.commit_amount(&mut g, n).unwrap().is_none());
            g.effect.psi = Some(bid);
            assert_eq!(source(&g, visible), Some(expected));
        }
    }

    #[test]
    fn duplicate_play_area_copies_have_distinct_addresses_even_when_prints_are_identical() {
        let mut g = test_game(Side::Corp, &["predictive_planogram"], 3, 8);
        let operation = id("predictive_planogram").unwrap();
        g.servers.removed.push(operation);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        let encoder = encode(&g);
        menu.clear();
        g.actions(&mut menu);
        let rows: Vec<_> = encoder
            .board
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (r[1] == 11).then_some(i + 1))
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(encoder.resolve(&g, Some(operation)), Some(rows[1]));
        assert_eq!(encoder.resolve(&g, None), None);
        // Deliberately point at the other identical copy. The label can
        // change the score, never which link the resolver predicts.
        let mut probe = Probe::default();
        let label = json!({"seed":"fixture/72","deal":72,"step":0,"seat":"corp",
            "zone":11,"site":0,"position":0,"row":rows[0],"path":"corp.other.0","id":"predictive_planogram","fallback":[0]});
        probe
            .observe(
                &g,
                &encoder,
                (&menu, &[]),
                Some(operation),
                ("fixture/72", 0),
                &label,
            )
            .unwrap();
        assert_eq!(probe.seats[0].focused.wrong, 1);
        assert_eq!(probe.seats[0].choice_fallback_options.wrong, 1);
        assert!(
            probe
                .observe(
                    &g,
                    &encoder,
                    (&menu, &[]),
                    Some(operation),
                    ("fixture/72", 1),
                    &label
                )
                .is_err()
        );
        assert_eq!(probe.finish(&json!({}))["passed"], false);
    }

    #[test]
    fn linked_replay_checks_all_options_against_an_independent_reference() {
        let mut g = test_game(Side::Corp, &["predictive_planogram"], 3, 8);
        let operation = id("predictive_planogram").unwrap();
        g.servers.removed.push(operation);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        let e = encode(&g);
        menu.clear();
        g.actions(&mut menu);
        let slot = e.board.iter().rposition(|b| b[1] == 11).unwrap() + 1;
        let n = e.choices.len();
        assert!(n >= 2 && e.choices.iter().all(|a| a[2] == 0));
        let mut label = json!({"seed":"linked/72","deal":72,"step":0,"seat":"corp",
            "zone":11,"site":0,"position":0,"row":slot,"path":"corp.other.1","id":"predictive_planogram",
            "fallback":(0..n).collect::<Vec<_>>(), "links":vec![[operation as usize,slot,0,0,0];n]});
        let mut probe = Probe::default();
        let score = |probe: &mut Probe, label: &Value| {
            probe.observe(
                &g,
                &e,
                (&menu, &[]),
                Some(operation),
                ("linked/72", 0),
                label,
            )
        };
        score(&mut probe, &label).unwrap();
        let report = probe.finish(&json!({}));
        assert_eq!(report["passed"], true);
        assert_eq!(report["corp"]["links"]["repaired"], n);
        assert_eq!(report["corp"]["links"]["after"]["options"], 0);
        assert!(report["corp"]["targets"].get("destinations").is_none());

        let mut tagged = label.clone();
        tagged["destinations"] = json!([]);
        let mut probe = Probe::default();
        score(&mut probe, &tagged).unwrap();
        assert!(score(&mut probe, &label).is_err());
        let report = probe.finish(&json!({}));
        assert_eq!(report["corp"]["targets"]["destinations"], json!({}));
        assert!(report["corp"]["links"].get("destinations").is_none());
        tagged.as_object_mut().unwrap().remove("links");
        assert!(score(&mut Probe::default(), &tagged).is_err());

        // Even with the correct physical focus, a reference naming a
        // different explicit source for the last option catches an override.
        label["fallback"].as_array_mut().unwrap().pop();
        label["links"][n - 1][1] = json!(slot - 1);
        let mut probe = Probe::default();
        score(&mut probe, &label).unwrap();
        let report = probe.finish(&json!({}));
        assert_eq!(report["passed"], false);
        assert_eq!(report["firstWrong"]["option"], n - 1);
        assert_eq!(report["firstWrong"]["predicted"][1], slot);
        assert_eq!(report["corp"]["links"]["wrong_patch"], 1);

        label["links"].as_array_mut().unwrap().pop();
        assert!(score(&mut Probe::default(), &label).is_err());
    }

    #[test]
    fn never_borrow_the_position_of_a_visible_copy_or_infer_a_hidden_hq_slot() {
        let mut g = test_game(Side::Runner, &[], 4, 15);
        let agenda = id("offworld_office").unwrap();
        g.deal.corp.hand = vec![agenda; 2];
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.slot = Some(1);
        r.accessed_hq.push((0, agenda));
        let unseen = encode(&g);
        assert_eq!(unseen.resolve(&g, Some(agenda)), None);
        g.deal.corp.hand[1] = id("superconducting_hub").unwrap();
        assert_eq!(encode(&g).resolve(&g, Some(agenda)), None);
        g.deal.corp.hand[1] = agenda;
        g.run.as_mut().unwrap().accessed_hq.push((1, agenda));
        let shown = encode(&g);
        let row = shown.resolve(&g, Some(agenda)).unwrap();
        assert_eq!([shown.board[row - 2][1], shown.board[row - 1][1]], [5, 5]);
        g.run.as_mut().unwrap().server = "rd";
        g.deal.corp.deck[1] = agenda;
        assert_eq!(encode(&g).resolve(&g, Some(agenda)), None);
    }

    #[test]
    fn paid_removal_preserves_the_exact_copy_between_an_event_and_reveals() {
        let mut g = test_game(Side::Runner, &[], 4, 15);
        let buffer = id("buffer_drive").unwrap();
        g.servers.removed = vec![buffer, id("hedge_fund").unwrap(), buffer];
        g.resolving = Some(id("overclock").unwrap());
        g.effect.revealed.push(buffer);
        for (event, expected) in [(1, 2), (2, 1)] {
            g.delayed.event_slot = Some(event);
            let e = encode(&g);
            let slots = e
                .board
                .iter()
                .enumerate()
                .filter_map(|(i, f)| (f[1] == 12).then_some(i + 1))
                .collect::<Vec<_>>();
            assert_eq!(slots.len(), 4);
            assert_eq!(
                e.locate(&g, Source::RunnerRemoved, buffer),
                Some(slots[expected])
            );
        }
    }

    #[test]
    fn cross_seat_identity_and_install_review_use_distinct_projected_rows() {
        let mut g = test_game(Side::Runner, &["propeller"], 4, 15);
        let id = id("propeller").unwrap();
        g.servers.removed.push(id);
        crate::rig::place(&mut g, id, 0, None).unwrap();
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        assert_eq!(g.phase, Phase::Program);
        let encoder = encode(&g);
        let row = encoder.resolve(&g, Some(id)).unwrap();
        assert_eq!(encoder.board[row - 1][1], 12);
        assert_eq!(encoder.board[row - 2][1], 12);
        assert_ne!(encoder.rig_rows[0], row as i16);
        let identity = encoder.resolve(&g, Some(g.identities[0])).unwrap();
        assert_eq!(encoder.board[identity - 1][1], 3);
    }
}

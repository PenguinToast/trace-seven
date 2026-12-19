//! Independent edits on copies of the compact 8 rows. Compact 9 combines
//! both edits, while offline diagnostics can check each edit separately.
use super::{CardId, Encoder, Game, Label, Phase, Side, Source, card};
use crate::game::{Action, TriggerSubject};
use crate::rig::{self, credits};
use crate::servers::roots;
use crate::tensor::Choice;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Encoder {
    pub(super) fn shadow_sources(
        &self,
        g: &Game,
        menu: &[Action],
        seen: Option<CardId>,
        focus: Option<usize>,
    ) -> Result<Vec<Choice>, &'static str> {
        if self.choices.len() != menu.len() {
            return Err("Misaligned legal source menu");
        }
        let mut rows = self.shadow_choices(focus)?;
        if g.phase != Phase::Access || g.side != Side::Runner {
            return Ok(rows);
        }
        for (row, a) in rows.iter_mut().zip(menu) {
            if a.access.is_none() || a.id.is_some() {
                continue;
            }
            let Some(old) = (row[2] as usize)
                .checked_sub(1)
                .and_then(|i| self.board.get(i))
            else {
                continue;
            };
            if old[1] != 18 || old[0] <= 0 || Some(old[0]) != seen.map(|id| id as i16) {
                continue;
            }
            // Tools have their own source. Basic set-aside accesses keep
            // compact 8's placeholder until this current-menu projection.
            let slot = match (a.access, a.access_rig, a.access_event) {
                (Some("trash" | "ability"), Some(i), false) => g
                    .rig
                    .pieces
                    .get(i)
                    .and_then(|p| self.locate(g, Source::Rig(i), p.id)),
                (Some("trash" | "ability"), None, true) => g
                    .resolving
                    .and_then(|id| self.locate(g, Source::Playing, id)),
                (Some("leave" | "trash" | "steal"), None, false) if g.effect.aside_access => focus,
                _ => continue,
            };
            let Some(slot) = slot else {
                continue;
            };
            let face = &self.board[slot - 1];
            let valid = if a.access_rig.is_some() || a.access_event {
                matches!(face[1], 12 | 13 | 17)
            } else {
                face[1] == 11 && face[0] == old[0]
            };
            if !valid || face[0] <= 0 {
                continue;
            }
            row[0] = face[0];
            row[2] = i16::try_from(slot).map_err(|_| "Invalid access source slot")?;
            if row[3] == 0 {
                row[24..26].copy_from_slice(&face[2..4]);
            }
        }
        Ok(rows)
    }

    pub(super) fn shadow_choices(&self, focus: Option<usize>) -> Result<Vec<Choice>, &'static str> {
        let mut rows = self.choices.clone();
        let Some(slot) = focus else {
            return Ok(rows);
        };
        let face = slot
            .checked_sub(1)
            .and_then(|i| self.board.get(i))
            .filter(|b| b[0] > 0 && matches!(b[1], 3..=13 | 15..=17))
            .ok_or("Invalid physical focus")?;
        let slot = i16::try_from(slot).map_err(|_| "Invalid physical focus slot")?;
        for row in &mut rows {
            // Preserve every existing source, including synthetic accesses
            // and tools. A printed option can name a different card from
            // its source. Its own print and any explicit target win.
            if row[2] != 0 {
                continue;
            }
            row[2] = slot;
            if row[0] == 0 {
                row[0] = face[0];
            }
            if row[3] == 0 {
                row[24..26].copy_from_slice(&face[2..4]);
            }
        }
        Ok(rows)
    }

    /// Independent of the source experiment. Both edit streams are relative
    /// to the unmodified compact 8 frame, so they can be tested separately.
    pub(super) fn shadow_targets(
        &self,
        g: &Game,
        menu: &[Action],
        words: &[i16],
    ) -> Result<Vec<Choice>, &'static str> {
        if self.choices.len() != menu.len() {
            return Err("Misaligned legal target menu");
        }
        let mut rows = self.choices.clone();
        self.fill_targets(g, menu, words, &mut rows);
        Ok(rows)
    }

    pub(super) fn fill_targets(
        &self,
        g: &Game,
        menu: &[Action],
        words: &[i16],
        rows: &mut [Choice],
    ) {
        // Only scan the packed board if an option needs a current ICE.
        let mut ice = None;
        for (row, a) in rows.iter_mut().zip(menu) {
            if row[3] != 0 {
                continue;
            }
            let target = if let Some(subject) = a.trigger_subject {
                self.visible_subject(subject)
            } else if g.side != Side::Runner || a.server.is_some() || a.fixed_server.is_some() {
                None
            } else if a.sub_index.is_some()
                || a.break_count.is_some_and(|n| n > 0)
                || matches!(a.dynamic, Some("pump" | "auto-pump-and-break"))
            {
                *ice.get_or_insert_with(|| self.visible_ice(g, words))
            } else if g.phase == Phase::Action && g.run.is_none() {
                self.only_run_target(g, a, row)
            } else {
                None
            };
            if let Some(slot) = target {
                row[3] = slot;
                row[24..26].copy_from_slice(&self.board[slot as usize - 1][2..4]);
            }
        }
    }

    // The legal ordering menu already discloses the subject. Follow its
    // exact current path, including duplicate copies and hosted children.
    // It is distinct from the listener in the source column.
    fn visible_subject(&self, subject: TriggerSubject) -> Option<i16> {
        let discard = |zone, slot| {
            self.board
                .iter()
                .enumerate()
                .filter(|(_, f)| f[1] == zone)
                .nth(slot)
        };
        let (i, row) = match subject {
            TriggerSubject::Heap(slot) => discard(8, slot)?,
            TriggerSubject::Archive(slot) => discard(7, slot)?,
            TriggerSubject::Server((key, is_ice, offset)) => {
                let server = self.site(key).0;
                let pos = i16::try_from(offset.checked_add(1)?).ok()?;
                let zone = if is_ice { 15 } else { 16 };
                self.board
                    .iter()
                    .enumerate()
                    .find(|(_, f)| server > 0 && f[1..4] == [zone, server, pos])?
            }
        };
        if row[0] <= 0 {
            return None;
        }
        i16::try_from(i + 1).ok()
    }

    // live::fill normally supplies this already. The packed current marker
    // covers installations only. After a trash the visible run may still
    // name the exact departed copy through the movement window.
    fn visible_ice(&self, g: &Game, words: &[i16]) -> Option<i16> {
        // Column 16 is filled during enrichment of the packed faces only.
        let count = usize::try_from(*words.first()?).ok()?;
        let packed = words.get(52..52 + count * 32)?;
        let mut current = packed
            .chunks_exact(32)
            .enumerate()
            .filter(|(_, b)| b[1] == 15 && b[16] == 1);
        let Some((i, face)) = current.next() else {
            if !matches!(
                g.phase,
                Phase::ApproachIce | Phase::EncounterIce | Phase::Movement
            ) {
                return None;
            }
            let ice = g.run.as_ref()?.departed_ice(g)?;
            // View.run.ice and the matching Archives face share a handle
            // even when only the card back is projected. Follow the slot,
            // never the private print or the replacement at the same site.
            let (i, face) = packed
                .chunks_exact(32)
                .enumerate()
                .filter(|(_, b)| b[1] == 7)
                .nth(ice.slot)?;
            let expected = if ice.public {
                *g.discard[0].get(ice.slot)? as i16
            } else {
                0
            };
            if face[6] != i16::from(!ice.public)
                || face[0] != expected
                || self.board.get(i)?[..7] != face[..7]
            {
                return None;
            }
            return i16::try_from(i + 1).ok();
        };
        if current.next().is_some()
            || face[5] != 1
            || face[0] <= 0
            || self.board.get(i)?[..4] != face[..4]
        {
            return None;
        }
        i16::try_from(i + 1).ok()
    }

    fn only_run_target(&self, g: &Game, a: &Action, row: &Choice) -> Option<i16> {
        let source = self
            .board
            .get(usize::try_from(row[2]).ok()?.checked_sub(1)?)?;
        let id = a.id?;
        if source[0] <= 0 || source[0] != id as i16 || row[0] != source[0] {
            return None;
        }
        // These correspond to runAt/runOn quotes on the public *action*,
        // not all cards which can eventually make a run. Deliberate costs,
        // choices after reveals, and alternate non-run abilities abstain.
        let name = card(id).id.as_str();
        // A legal event play has the same quote from the grip or from a
        // faceup host. Preserve its actual source and only infer the target.
        let route = match (a.kind, source[1], name) {
            (
                "play",
                6 | 17,
                "chastushka" | "burner" | "transfer_of_wealth" | "eye_for_an_eye" | "tailgate",
            )
            | ("ability", 13 | 17, "beatriz_friere_gonzalez") => Route::One("hq"),
            ("play", 6 | 17, "joy_ride" | "khusyuk" | "illumination" | "trick_shot")
            | ("ability", 13 | 17, "stargate" | "conduit") => Route::One("rd"),
            ("play", 6 | 17, "maintenance_access" | "privileged_access" | "charm_offensive")
            | ("ability", 13 | 17, "baker") => Route::One("archives"),
            ("play", 6 | 17, "bravado" | "kompromat") => Route::Iced,
            ("play", 6 | 17, "aircheck" | "jailbreak" | "take_a_dive") => Route::Main,
            ("play", 6 | 17, "s_dobrado") => Route::Central,
            ("ability", 13 | 17, "red_team") => Route::Fresh,
            ("ability", 13 | 17, "hannah_wheels_pilintra") if a.ability_mode == Some("run") => {
                Route::Remote
            }
            (
                "play",
                6 | 17,
                "always_have_a_backup_plan"
                | "direct_access"
                | "pinhole_threading"
                | "into_the_depths"
                | "katorga_breakout"
                | "raindrops_cut_stone"
                | "shred"
                | "clean_getaway"
                | "bahia_bands"
                | "spree"
                | "tread_lightly"
                | "overclock",
            )
            | ("ability", 13 | 17, "debbie_downtown_moreira") => Route::Any,
            _ => return None,
        };
        // Match the public pre-play run quote, never simulate a payment.
        // Swift can refund a click. Maemi's play-only credits leave the pool
        // available for the toll and can trigger Keiko's first reward.
        let mut clicks = i16::from(g.clicks[1]) - row[6].max(1);
        let mut funds = g.credits[1];
        if a.kind == "play" {
            let play_only = credits::installed(g, credits::Purpose::Play);
            funds -= (row[5] - play_only).max(0);
            for (_, p) in g.rig.active(g.serial) {
                if g.rig.limit_used(p, g.serial) {
                    continue;
                }
                match card(p.id).id.as_str() {
                    "swift" if card(id).subtypes.iter().any(|s| s == "run") => clicks += 1,
                    "keiko" if row[5] > 0 && play_only > 0 && p.used != Some(g.serial) => {
                        funds += 1
                    }
                    _ => {}
                }
            }
            if name == "aircheck" {
                funds = 4;
            }
        } else if name == "hannah_wheels_pilintra" {
            clicks += 1;
        }
        let mut candidates = self.servers.iter().filter(|&&(server, slot)| {
            let eligible = match route {
                Route::One(key) => server == key,
                Route::Iced => self.board[slot as usize - 1][5] > 0,
                Route::Main => matches!(server, "hq" | "rd"),
                Route::Central => matches!(server, "hq" | "rd" | "archives"),
                Route::Fresh => rig::available_central(g, server),
                Route::Remote => server.starts_with("remote"),
                Route::Any => true,
            };
            if !eligible || !roots::can_run(g, server) {
                return false;
            }
            let tax = i16::from(roots::run_clicks(g, server));
            let price = if name == "direct_access" {
                tax + roots::reduced_service(g, server)
            } else {
                crate::identity::run_cost(g, server)
            };
            clicks >= tax && funds >= price
        });
        let &(_, target) = candidates.next()?;
        candidates.next().is_none().then_some(target)
    }
}

enum Route {
    One(&'static str),
    Iced,
    Main,
    Central,
    Fresh,
    Remote,
    Any,
}

#[derive(Clone, Copy)]
pub(super) enum Patch {
    Source,
    Target,
}

pub(super) type Link = [i16; 5];

fn link(row: &Choice) -> Link {
    [row[0], row[2], row[3], row[24], row[25]]
}

#[derive(Default, Serialize)]
struct Differences {
    options: usize,
    menus: usize,
    print: usize,
    source: usize,
    target: usize,
    coordinates: usize,
}

impl Differences {
    fn record(&mut self, row: Link, expected: Link) {
        self.options += usize::from(row != expected);
        self.print += usize::from(row[0] != expected[0]);
        self.source += usize::from(row[1] != expected[1]);
        self.target += usize::from(row[2] != expected[2]);
        self.coordinates += usize::from(row[3..] != expected[3..]);
    }
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    options: usize,
    before: Differences,
    after: Differences,
    // Sparse predictions for the offline recurrent probe. Only deal/step
    // coordinates, menu indices and visible compact tuples leave the verifier.
    edits: Vec<(usize, usize, usize, usize, Link, Link)>,
    patched: usize,
    repaired: usize,
    regressed: usize,
    wrong_patch: usize,
    residual: BTreeMap<&'static str, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    destinations: Option<BTreeMap<String, usize>>,
}

impl Report {
    pub(super) fn check(
        &mut self,
        e: &Encoder,
        rows: &[Choice],
        prefix: usize,
        label: &Label<'_>,
        patch: Patch,
    ) -> Result<Option<Value>, &'static str> {
        let links = label.links.as_deref().ok_or("Missing focus links")?;
        if links.len() != rows.len() || rows.len() != e.choices.len() {
            return Err("Misaligned focus link count");
        }
        let mut tags = match (patch, &label.destinations) {
            (Patch::Target, Some(tags)) => {
                self.destinations.get_or_insert_default();
                tags.iter()
            }
            _ => [].iter(),
        };
        let mut first_wrong = None;
        let before = self.before.options;
        let after = self.after.options;
        for (i, &expected) in links.iter().enumerate() {
            let [print, source, target, site, position] = expected;
            let fallback = label.fallback.binary_search(&i).is_ok();
            // The independent projection uses the same physical prefix.
            // A detached focus is a separate row even when its numeric
            // slot coincides with a compact synthetic access placeholder.
            let location = |slot: i16| match slot as usize {
                0 => Some([0, 0]),
                n if n <= prefix && e.board[n - 1][1] >= 3 => {
                    let b = &e.board[n - 1];
                    Some([b[2], b[3]])
                }
                n if label.zone == 18 && n == prefix + 1 => Some([0, 0]),
                _ => None,
            };
            if print < 0
                || location(source).is_none()
                || location(if target != 0 { target } else { source }) != Some([site, position])
                || fallback && source as usize != label.row
            {
                return Err("Inconsistent projected action link");
            }
            let old = link(&e.choices[i]);
            let new = link(&rows[i]);
            let valid_target = old[2] == 0 && new[..2] == old[..2] && new[2..] == expected[2..];
            // Score only after prediction. Consume exactly one ordered tag
            // per changed target, including targets neither pilot restores.
            if old[2] != target
                && let Some(counts) = &mut self.destinations
            {
                let &(index, role, applied) = tags.next().ok_or("Missing destination tag")?;
                // location() validated this address above. A detached row
                // can occupy the same slot as a synthetic compact access.
                let zone = match target as usize {
                    0 => 0,
                    n if n <= prefix => e.board[n - 1][1],
                    _ => 18,
                };
                let valid_role = match role {
                    "none" => zone == 0,
                    "server" | "soleRun" => zone == 14,
                    "target" | "subject" | "quotedIce" | "subIndex" | "dynamicIce" => {
                        matches!(zone, 3..=13 | 15..=18)
                    }
                    _ => false,
                };
                if index != i
                    || !valid_role
                    || applied && (label.seat != "runner" || role != "soleRun" || old[2] != 0)
                {
                    return Err("Inconsistent destination tag");
                }
                let category = match (applied, valid_target) {
                    (true, true) => "both",
                    (true, false) => "ts_only",
                    (false, true) => "rust_only",
                    (false, false) => "neither",
                };
                *counts
                    .entry(format!("{category}/{role}/{zone}"))
                    .or_default() += 1;
            }
            self.before.record(old, expected);
            self.after.record(new, expected);
            if old != new {
                self.edits
                    .push((label.deal, label.step, rows.len(), i, old, new));
                self.patched += 1;
                self.repaired += usize::from(new == expected);
                self.regressed += usize::from(old == expected && new != expected);
                // A preexisting target difference is a separate gap. Our
                // patch must always supply the exact source and print, plus
                // coordinates whenever the target already agrees.
                let wrong = match patch {
                    Patch::Source => {
                        let tool = label.seat == "runner"
                            && old[1] as usize == prefix + 1
                            && e.board.get(prefix).is_some_and(|r| r[1] == 18)
                            && new[1] > 0
                            && new[1] as usize <= prefix
                            && matches!(e.board[new[1] as usize - 1][1], 12 | 13 | 17);
                        (!fallback && !tool)
                            || new[..2] != expected[..2]
                            || new[2] == target && new[3..] != expected[3..]
                    }
                    // Existing source differences stay in the totals. An
                    // edited target must also give exact TS coordinates.
                    Patch::Target => !valid_target,
                };
                if wrong {
                    self.wrong_patch += 1;
                    first_wrong.get_or_insert_with(|| {
                        json!({
                            "seed":label.seed, "step":label.step, "option":i,
                            "original":old, "predicted":new, "expected":expected
                        })
                    });
                }
            }
            if new != expected {
                let cause = if matches!(patch, Patch::Target) {
                    if new[2] == target {
                        "unchanged_source"
                    } else {
                        "unresolved_target"
                    }
                } else if new[..2] == expected[..2] {
                    "target_or_coordinates"
                } else if !fallback {
                    "explicit_source_or_print"
                } else if label.zone == 18 {
                    "detached_focus"
                } else if old[1] != 0 {
                    "existing_source"
                } else if new == old {
                    "unresolved_focus"
                } else {
                    "wrong_focus"
                };
                *self.residual.entry(cause).or_default() += 1;
            }
        }
        if tags.next().is_some() {
            return Err("Extra destination tag");
        }
        self.options += links.len();
        self.before.menus += usize::from(self.before.options != before);
        self.after.menus += usize::from(self.after.options != after);
        Ok(first_wrong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, tensor::ACTION};

    #[test]
    fn access_tools_use_the_selected_copy_even_on_a_detached_deck_access() {
        let mut g = test_game(Side::Runner, &["sure_gamble"], 4, 12);
        let tool = id("gourmand").unwrap();
        let event = id("eye_for_an_eye").unwrap();
        let accessed = id("regolith_mining_license").unwrap();
        for _ in 0..2 {
            rig::place(&mut g, tool, 0, None).unwrap();
        }
        g.deal.corp.deck[0] = accessed;
        g.resolving = Some(event);
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "rd";
        r.slot = Some(0);
        let mut menu = vec![];
        g.actions(&mut menu);
        let mut e = Encoder::default();
        e.encode(&g, &[], &menu, None, &mut vec![]);
        let original = e.choices.clone();
        let rows = e.shadow_sources(&g, &menu, Some(accessed), None).unwrap();
        let mut tools = 0;
        for (i, a) in menu.iter().enumerate() {
            let slot = if let Some(j) = a.access_rig {
                e.rig_rows[j]
            } else if a.access_event {
                (e.board.iter().position(|b| b[1] == 12).unwrap() + 1) as i16
            } else {
                assert_eq!(rows[i], original[i]);
                continue;
            };
            tools += 1;
            assert_eq!(e.board[original[i][2] as usize - 1][1], 18);
            assert_eq!(rows[i][2], slot);
            assert_eq!(rows[i][0], if a.access_event { event } else { tool } as i16);
        }
        assert_eq!(tools, 3);
        assert_eq!(e.choices, original);
        assert_eq!(e.shadow_sources(&g, &menu, None, None).unwrap(), original);
        let second = menu.iter().position(|a| a.access_rig == Some(1)).unwrap();
        e.board[e.rig_rows[1] as usize - 1][0] = 0;
        let hidden = e.shadow_sources(&g, &menu, Some(accessed), None).unwrap();
        assert_eq!(hidden[second], original[second]);
    }

    #[test]
    fn paid_agenda_keeps_the_spent_copy_in_either_score_area() {
        let id = id("next_big_thing").unwrap();
        for owner in [Side::Corp, Side::Runner] {
            let mut g = test_game(Side::Corp, &[], 3, 10);
            g.scored = [vec![id; 2], vec![id; 2]];
            crate::corp::agendas::charge(&mut g, owner);
            let mut menu = vec![];
            g.actions(&mut menu);
            let use_copy = menu.into_iter().find(|a| a.id == Some(id)).unwrap();
            g.apply(use_copy).unwrap();
            assert_eq!(g.phase, Phase::Agenda);
            let mut e = Encoder::default();
            e.encode(&g, &[], &[], None, &mut vec![]);
            let expected = e
                .board
                .iter()
                .enumerate()
                .filter(|(_, b)| b[1] == 9 + owner as i16)
                .nth(1)
                .unwrap()
                .0
                + 1;
            assert_eq!(e.resolve(&g, Some(id)), Some(expected));
        }
    }

    #[test]
    fn ordering_links_to_the_chosen_copy_without_changing_the_listener() {
        let mut e = Encoder::default();
        let mut heap = [0; 32];
        heap[..2].copy_from_slice(&[42, 8]);
        let mut installed = [0; 32];
        installed[..4].copy_from_slice(&[42, 15, 2, 1]);
        e.board.extend([heap, [0; 32], heap, installed]);
        e.servers.extend([("hq", 0), ("rd", 0)]);
        let mut row = [0; ACTION];
        row[2] = 1;
        e.choices = vec![row; 3];
        let menu = [
            TriggerSubject::Heap(1),
            TriggerSubject::Server(("rd", true, 0)),
            TriggerSubject::Heap(2),
        ]
        .map(|subject| Action {
            kind: "choice",
            purpose: Some("order"),
            trigger_subject: Some(subject),
            ..Default::default()
        });
        for side in [Side::Runner, Side::Corp] {
            let g = test_game(side, &[], 1, 3);
            let edited = e.shadow_targets(&g, &menu, &[]).unwrap();
            assert_eq!(link(&edited[0]), [0, 1, 3, 0, 0]);
            assert_eq!(link(&edited[1]), [0, 1, 4, 2, 1]);
            assert_eq!(edited[2], row);
        }
        e.board[2][0] = 0;
        assert_eq!(e.visible_subject(TriggerSubject::Heap(1)), None);
        assert_eq!(
            e.visible_subject(TriggerSubject::Server(("hq", true, 0))),
            None
        );
    }

    #[test]
    fn destination_labels_cover_every_target_gap_without_guiding_the_prediction() {
        let mut e = Encoder::default();
        let mut server = [0; 32];
        server[1..3].copy_from_slice(&[14, 2]);
        e.board.push(server);
        e.choices.resize(5, [0; ACTION]);
        let mut rows = e.choices.clone();
        for i in [0, 2] {
            rows[i][3] = 1;
            rows[i][24] = 2;
        }
        let mut label = Label {
            seed: "test/0",
            deal: 0,
            step: 0,
            seat: "runner",
            row: 2,
            zone: 18,
            site: 0,
            position: 0,
            path: Some("focus"),
            id: None,
            current: None,
            fallback: vec![],
            links: Some(vec![
                [0, 0, 1, 2, 0],
                [0, 0, 1, 2, 0],
                [0, 0, 1, 2, 0],
                [0, 0, 2, 0, 0],
                [0; 5],
            ]),
            destinations: Some(vec![
                (0, "soleRun", true),
                (1, "soleRun", true),
                (2, "soleRun", false),
                (3, "subject", false),
            ]),
        };
        let score = |label: &Label<'_>| {
            let mut report = Report::default();
            report.check(&e, &rows, 1, label, Patch::Target)?;
            Ok::<_, &'static str>(report)
        };
        let report = score(&label).unwrap();
        assert_eq!(report.patched, 2);
        assert_eq!(
            json!(report.destinations),
            json!({
                "both/soleRun/14": 1, "ts_only/soleRun/14": 1,
                "rust_only/soleRun/14": 1, "neither/subject/18": 1
            })
        );
        label.seat = "corp";
        assert!(score(&label).is_err());
        label.seat = "runner";
        for invalid in [
            (2, "subject", false),
            (3, "soleRun", true),
            (3, "subject", true),
        ] {
            label.destinations.as_mut().unwrap()[3] = invalid;
            assert!(score(&label).is_err());
        }
        label.destinations.as_mut().unwrap().pop();
        assert!(score(&label).is_err());
        label
            .destinations
            .as_mut()
            .unwrap()
            .extend([(3, "subject", false), (4, "none", false)]);
        assert!(score(&label).is_err());
    }

    #[test]
    fn quote_a_sole_destination_after_event_cost_and_never_offer_a_deliberate_cost() {
        let mut g = test_game(Side::Runner, &["jailbreak", "finality"], 4, 20);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        let jail = id("jailbreak").unwrap();
        let cost = rig::event_price(&g, jail).unwrap();
        for (credits, sole) in [(20, false), (cost, true)] {
            g.credits[1] = credits;
            let mut e = Encoder::default();
            let mut menu = vec![];
            g.actions(&mut menu);
            let mut words = vec![];
            e.encode(&g, &[], &menu, None, &mut words);
            let rows = e.shadow_targets(&g, &menu, &words).unwrap();
            let index = |id| {
                menu.iter()
                    .position(|a| a.kind == "play" && a.id == Some(id))
                    .unwrap()
            };
            let i = index(jail);
            assert_eq!(e.choices[i][3], 0);
            if sole {
                let (server, slot) = e.site("rd");
                assert_eq!(rows[i][3], slot);
                assert_eq!(rows[i][24..26], [server, 0]);
                assert_eq!(rows[i][4], 0);
            } else {
                assert_eq!(rows, e.choices);
                assert_eq!(rows[index(id("finality").unwrap())][3], 0);
            }
        }
    }

    #[test]
    fn approach_replacement_links_the_card_back_without_revealing_its_print() {
        fn frame(g: &Game, slot: Option<usize>) -> Vec<i16> {
            let mut e = Encoder::default();
            let mut menu = vec![];
            g.actions(&mut menu);
            let pump = menu.iter().position(|a| a.dynamic == Some("pump")).unwrap();
            let mut words = vec![];
            e.encode(g, &[], &menu, None, &mut words);
            e.with_subroutines(g, &menu, &mut words, true).unwrap();
            e.current_links(g, &menu, &mut words).unwrap();
            let at = 52 + words[0] as usize * 32 + pump * ACTION;
            let target = words[at + 3] as usize;
            assert_eq!(e.choices[pump][3], 0); // compact 8 history stays intact
            if let Some(slot) = slot {
                let (i, row) = e
                    .board
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r[1] == 7)
                    .nth(slot)
                    .unwrap();
                assert_eq!((target, row[0], row[6]), (i + 1, 0, 1));
            } else {
                assert_eq!(target, 0);
            }
            words
        }

        let mut g = test_game(Side::Corp, &["winchester"], 3, 20);
        let mut menu = vec![];
        g.actions(&mut menu);
        g.apply(
            menu.into_iter()
                .find(|a| a.kind == "play" && a.server == Some("hq"))
                .unwrap(),
        )
        .unwrap();
        let site = ("hq", true, 0);
        let mut incoming = g.servers.get(site).unwrap().clone();
        let ice = incoming.id;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachIce;
        g.credits[1] = 20;
        rig::place(&mut g, id("rising_tide").unwrap(), 0, None).unwrap();
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.position = 1;
        r.approached_ice = Some(incoming.instance);
        r.vacated = true;
        g.archive(ice, false);
        roots::trash_installed(&mut g, site);
        incoming.instance += 1;
        incoming.id = id("kessleroid").unwrap();
        incoming.rezzed = true;
        g.servers.sites[0].ice.push(incoming);
        g.archive(ice, false);
        let observed = frame(&g, Some(1));
        g.discard[0][1] = id("karuna").unwrap();
        assert_eq!(observed, frame(&g, Some(1)));
        g.phase = Phase::Movement;
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 0);
        g.discard[0].remove(0);
        frame(&g, Some(0));
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 0);
        g.discard[0].remove(0);
        frame(&g, None);
    }

    #[test]
    fn pump_follows_the_departed_ice_handle_until_inward() {
        fn take(g: &mut Game, kind: &str) {
            let mut menu = vec![];
            g.actions(&mut menu);
            let a = menu
                .into_iter()
                .find(|a| a.kind == kind && a.server.is_none_or(|s| s == "hq"))
                .unwrap();
            g.apply(a).unwrap();
        }

        fn target(g: &Game) -> Option<usize> {
            let mut e = Encoder::default();
            let mut menu = vec![];
            g.actions(&mut menu);
            let i = menu.iter().position(|a| a.dynamic == Some("pump")).unwrap();
            let mut words = vec![];
            e.encode(g, &[], &menu, None, &mut words);
            e.with_subroutines(g, &menu, &mut words, true).unwrap();
            let rows = e.shadow_targets(g, &menu, &words).unwrap();
            assert_eq!(e.choices[i][3], 0);
            let index = (rows[i][3] as usize).checked_sub(1)?;
            assert_eq!(e.board[index][1], 7);
            assert_eq!(rows[i][24..26], [0, 0]);
            Some(e.board[..index].iter().filter(|row| row[1] == 7).count())
        }

        let mut g = test_game(Side::Corp, &["karuna"], 3, 20);
        take(&mut g, "play");
        let site = ("hq", true, 0);
        g.servers.get_mut(site).unwrap().rezzed = true;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.credits[1] = 20;
        g.deal.runner.hand = vec![id("rising_tide").unwrap()];
        take(&mut g, "play");
        if g.phase == Phase::Program {
            take(&mut g, "choice");
        }
        take(&mut g, "continue");
        take(&mut g, "continue");
        take(&mut g, "run");
        for _ in 0..4 {
            take(&mut g, "continue");
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        let ice = id("karuna").unwrap();
        // A forced encounter during access has no approached installation.
        // It can still offer a pump after the encountered copy moved.
        let mut breach = g.clone();
        let run = breach.run.as_mut().unwrap();
        run.approached_ice = None;
        run.encounter = None;
        run.position = 0;
        crate::encounter::from_access(&mut breach, site, id("ganked").unwrap()).unwrap();
        breach.archive(ice, true);
        crate::encounter::outer_install(&mut breach, "hq", &[0]);
        breach.run.as_mut().unwrap().vacated = true;
        roots::trash_installed(&mut breach, site);
        assert_eq!(target(&breach), Some(1));
        assert_eq!(breach.run.as_ref().unwrap().approached_ice, None);
        breach.archives_public[1] = false;
        assert_eq!(target(&breach), None);
        breach.archives_public[1] = true;
        breach.run.as_mut().unwrap().access_encounter = None;
        assert_eq!(target(&breach), None);

        g.archive(ice, false);
        g.archive(ice, true);
        crate::encounter::outer_install(&mut g, "hq", &[0]);
        g.run.as_mut().unwrap().vacated = true;
        let mut hidden = g.clone();
        hidden.servers.get_mut(site).unwrap().derez();
        roots::trash_installed(&mut hidden, site);
        assert_eq!(
            hidden.run.as_ref().unwrap().public_departed_ice(&hidden),
            None
        );
        assert_eq!(target(&hidden), Some(2));
        let old = roots::trash_installed(&mut g, site);
        assert!(g.reactions.advance_archived(old.instance).is_err());
        // A paid ability can also trash the approached copy before the
        // encounter opens. The Runner still sees its departed address.
        let mut approach = g.clone();
        approach.phase = Phase::ApproachIce;
        assert_eq!(target(&approach), Some(2));
        approach.archives_public[2] = false;
        assert_eq!(target(&approach), None);
        assert_eq!(target(&g), Some(2));
        take(&mut g, "continue");
        take(&mut g, "continue");
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(target(&g), Some(2));

        let mut concealed = g.clone();
        concealed.archives_public[2] = false;
        assert_eq!(target(&concealed), None);
        let mut changed = g.clone();
        changed.run.as_mut().unwrap().approached_ice = Some(old.instance + 1);
        assert_eq!(target(&changed), None);
        crate::approach::inward(&mut changed).unwrap();
        assert_eq!(changed.run.unwrap().archived_ice, None);

        // A child breach can remove a neighbor while the run is suspended.
        let parent = g.run.take();
        g.run.get_or_insert_default().suspended = parent.map(Box::new);
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 0);
        g.deal.corp.hand.push(g.discard[0].remove(0));
        g.run = g.run.take().unwrap().suspended.map(|r| *r);
        assert_eq!(target(&g), Some(1));

        // Shuffling the actual copy into R&D and trashing the same print
        // cannot revive the link, even in the same slot.
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 1);
        g.deal.corp.deck.push(g.discard[0].remove(1));
        g.deal.shuffle(true);
        g.archive(ice, true);
        assert_eq!(target(&g), None);
    }

    #[test]
    fn target_only_unique_visible_live_ice_and_keep_explicit_targets() {
        let g = test_game(Side::Runner, &[], 4, 20);
        let mut e = Encoder::default();
        let mut words = vec![0; 52];
        for address in [[7, 15, 2, 1], [7, 15, 2, 2]] {
            let mut face = [0; 32];
            face[..4].copy_from_slice(&address);
            face[5] = 1;
            words[0] += 1;
            words.extend(face);
            e.board.push(face);
        }
        let mut menu = [Action::default(); 5];
        menu[0].dynamic = Some("pump");
        menu[1].dynamic = Some("auto-pump-and-break");
        menu[2].sub_index = Some(0);
        menu[3].break_count = Some(1);
        menu[4].dynamic = Some("pump");
        e.choices.resize(menu.len(), [0; ACTION]);
        e.choices[4][3] = 1;
        let targets = |words: &[i16]| e.shadow_targets(&g, &menu, words).unwrap();
        assert_eq!(targets(&words), e.choices);
        words[52 + 32 + 16] = 1;
        let rows = targets(&words);
        assert!(rows[..4].iter().all(|a| a[3] == 2 && a[24..26] == [2, 2]));
        assert_eq!(rows[4], e.choices[4]);
        words[52 + 16] = 1;
        assert_eq!(targets(&words), e.choices);
        words[52 + 16] = 0;
        words[52 + 32 + 5] = 0;
        assert_eq!(targets(&words), e.choices);
    }

    #[test]
    fn only_fill_empty_sources_and_preserve_print_target_and_explicit_access() {
        let mut e = Encoder::default();
        // Two identical visible roots, a server and a synthetic access.
        for address in [
            [32, 16, 2, 1],
            [32, 16, 2, 2],
            [0, 14, 4, 0],
            [32, 18, 0, 0],
        ] {
            let mut face = [0; 32];
            face[..4].copy_from_slice(&address);
            e.board.push(face);
        }
        let mut raw = [0; ACTION];
        raw[21..24].copy_from_slice(&[2, 14, -7]);
        let mut marked = raw;
        marked[0] = 105;
        marked[3] = 3;
        marked[24] = 4;
        let mut explicit = raw;
        explicit[..3].copy_from_slice(&[32, 1, 1]);
        explicit[24..26].copy_from_slice(&[2, 1]);
        let mut access = raw;
        access[..3].copy_from_slice(&[32, 113, 4]);
        e.choices.extend([raw, marked, explicit, access]);
        let shadow = e.shadow_choices(Some(2)).unwrap();
        assert_eq!(link(&shadow[0]), [32, 2, 0, 2, 2]);
        assert_eq!(&shadow[0][21..24], &raw[21..24]);
        assert_eq!(link(&shadow[1]), [105, 2, 3, 4, 0]);
        assert_eq!(&shadow[2..], &[explicit, access]);
        assert_eq!(e.choices, [raw, marked, explicit, access]);
        assert_eq!(e.shadow_choices(None).unwrap(), e.choices);
        assert!(e.shadow_choices(Some(4)).is_err());
        e.board[1][0] = 0;
        assert!(e.shadow_choices(Some(2)).is_err());
    }
}

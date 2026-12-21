//! Combine the two independent edits with the acting seat's prompt marker.
//! The compact access placeholder is not proof of a focus. Only a visible
//! prompt detached from the board can introduce a new face here.
use super::{CardId, Encoder, Game, Label, Source, shadow::Link, source};
use crate::game::Action;
use crate::tensor::{ACTION, Choice, Face, UNRESOLVED_CURRENT, face};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) struct Proposal {
    marker: Option<usize>,
    extra: Option<Face>,
    links: Vec<Link>,
}

fn detached_prompt(g: &Game, origin: Option<Source>) -> bool {
    match origin {
        Some(Source::Deck) => true,
        // An explicit R&D reveal or access can give either player a prompt.
        // Never read the slot itself, or infer the visible print from the deck.
        Some(Source::Access) => g.run.as_ref().is_some_and(|r| {
            // Recovery into HQ resumes the access but does not reveal
            // the new hand slot. Its public prompt has a distinct handle.
            (r.deck_access(g)
                || matches!(r.moved_access,
                Some(crate::run::AccessLocation::Hq(i)) if r.slot == Some(i)))
                && r.slot.is_some()
                && r.access_encounter.is_none()
                && r.stolen_focus.is_none()
                && crate::reactions::access_trash(g).is_none()
        }),
        _ => false,
    }
}

fn detached_face(g: &Game, id: CardId) -> Option<Face> {
    let mut f = face(Some(id), 18);
    f[15] = 1;
    let origin = source(g, id);
    if let Some(Source::RetainedGrid(i)) = origin {
        // A pending listener can outlive its public Archives address.
        // Use only its own revealed snapshot, even with identical copies
        // in play. The physical card may already be hidden again.
        let grid = g.run.as_ref()?.persistent.get(i)?;
        let p = &grid.copy;
        if grid.archive.is_some() || !p.rezzed || p.id != id {
            return None;
        }
        f[5] = 1;
        f[7] = p.advancement as i16;
        f[8] = p.credit as i16;
        f[9] = p.power as i16;
        f[10] = p.extra.virus.unwrap_or(0) as i16;
    } else {
        if !detached_prompt(g, origin) {
            return None;
        }
        f[22] = i16::from(crate::servers::requirement(g, id).unwrap_or_default());
    }
    Some(f)
}

fn tuple(row: &Choice) -> Link {
    [row[0], row[2], row[3], row[24], row[25]]
}

pub(super) fn predict(
    g: &Game,
    e: &Encoder,
    seen: Option<CardId>,
    physical: Option<usize>,
    sources: &[Choice],
    targets: &[Choice],
) -> Result<Proposal, &'static str> {
    if sources.len() != e.choices.len() || targets.len() != sources.len() {
        return Err("Misaligned joint projection");
    }
    let extra = seen
        .filter(|_| physical.is_none())
        .and_then(|id| detached_face(g, id));
    // A new facedown Archives card or a reinstalled root can still have a
    // public physical address while the Runner is prompted. Keep that row
    // anonymous even when the synthetic access face contains a print.
    let hidden = seen
        .filter(|&id| {
            physical.is_none()
                && extra.is_none()
                && g.side == super::Side::Runner
                && matches!(g.phase, super::Phase::Access | super::Phase::AccessChoice)
                && matches!(source(g, id), Some(Source::Access))
        })
        .and_then(|_| e.access_face(g, &e.board))
        .filter(|&i| e.board[i][0] == 0 && matches!(e.board[i][1], 7 | 16))
        .map(|i| i + 1);
    let marker = physical
        .or(hidden)
        .or_else(|| extra.map(|_| e.board.iter().take_while(|b| b[1] <= 17).count() + 1));
    let mut links = Vec::with_capacity(sources.len());
    for (a, b) in sources.iter().zip(targets) {
        let mut row = tuple(a);
        if let Some(f) = extra
            && row[1] == 0
        {
            row[1] = i16::try_from(marker.unwrap()).map_err(|_| "Detached focus out of range")?;
            if row[0] == 0 {
                row[0] = f[0];
            }
        }
        if let Some(slot) = hidden
            && (row[1] == 0 || e.board.get(row[1] as usize - 1).is_some_and(|f| f[1] == 18))
        {
            row[0] = 0;
            row[1] = i16::try_from(slot).map_err(|_| "Access address out of range")?;
            if row[2] == 0 {
                row[3..].copy_from_slice(&e.board[slot - 1][2..4]);
            }
        }
        // The site and position always belong to the destination first.
        if b[3] != 0 {
            row[2..].copy_from_slice(&tuple(b)[2..]);
        }
        links.push(row);
    }
    Ok(Proposal {
        marker,
        extra,
        links,
    })
}

impl Encoder {
    /// Compact 11 reranks only otherwise identical visible choices, after
    /// captions and current pointers have settled. Indexed subroutines use
    /// word 21 for the end-the-run effect, not an ordinal.
    pub fn policy_links(
        &mut self,
        g: &Game,
        menu: &[Action],
        words: &mut Vec<i16>,
        linked_choices: bool,
    ) -> Result<(), &'static str> {
        self.current_links(g, menu, words)?;
        if linked_choices {
            // current_links validates this frame and may move its action
            // block by one face. Keep the compact 8 history except word 21.
            let start = 52 + words[0] as usize * 32;
            let rows = words[start..start + menu.len() * ACTION]
                .as_chunks_mut::<ACTION>()
                .0;
            let eligible = |a: &Action| a.kind == "choice" && a.sub_index.is_none();
            for (i, a) in menu.iter().enumerate() {
                if !eligible(a) {
                    continue;
                }
                let (prior, tail) = rows.split_at_mut(i);
                let row = &mut tail[0];
                row[21] = 0;
                for (j, other) in prior.iter_mut().enumerate().rev() {
                    if eligible(&menu[j]) && other[..21] == row[..21] && other[22..] == row[22..] {
                        other[21] = other[21].max(1);
                        self.choices[j][21] = other[21];
                        row[21] = other[21] + 1;
                        break;
                    }
                }
                self.choices[i][21] = row[21];
            }
        }
        Ok(())
    }

    /// Compact 9 edits the acting seat's wire frame only. In particular,
    /// choices still contains the compact 8 actions used to build zone 22.
    pub fn current_links(
        &self,
        g: &Game,
        menu: &[Action],
        words: &mut Vec<i16>,
    ) -> Result<(), &'static str> {
        const START: usize = 4 + 48;
        const WIDTH: usize = 32;
        if self.legacy_replay
            || words.len() < START
            || words[0] <= 0
            || words[1] <= 0
            || words[1] as usize != menu.len()
            || words[2..4] != [-1, 0]
            || self.choices.len() != menu.len()
        {
            return Err("Invalid current link header");
        }
        let n = words[0] as usize;
        let actions = START + n * WIDTH;
        let labels = actions + menu.len() * ACTION;
        if words.len() != labels + n
            || &words[actions..labels] != self.choices.as_flattened()
            || words[labels..].iter().any(|&x| x != -1)
        {
            return Err("Misaligned current link frame");
        }
        let board = words[START..actions].as_chunks::<WIDTH>().0;
        // The encoder recorded the first history or access position
        // before live strength, captions or subroutine rows were added.
        // Recheck the actual wire prefix and every link against that
        // boundary, including facts appended after the base board.
        let prefix = self.installed.end;
        let synthetic = usize::from(board.get(prefix).is_some_and(|b| b[1] == 18));
        let tail = prefix + synthetic;
        // Only an optional zone 18 can move. In particular, facts and
        // hosted cards must never be retargeted to a different instance.
        if prefix == 0
            || tail > n
            || self.board.len() < prefix
            || self.board.len() > n
            || self.board[..prefix].iter().zip(board).any(|(a, b)| {
                a[..4] != b[..4] || b[1] > 17 || b[20] as usize > prefix || b[21] as usize > prefix
            })
            || self.board[prefix..]
                .iter()
                .zip(&board[prefix..])
                .any(|(a, b)| a[..4] != b[..4])
            || board[tail..].iter().any(|b| b[1] <= 18)
            || board[prefix..]
                .iter()
                .any(|b| b[20] as usize > prefix || b[21] as usize > prefix)
        {
            return Err("Invalid current link board");
        }
        let seen = crate::verify::PromptView::project(g).id();
        // Without a prompt or placeholder there can be no source, marker
        // or face edits. Write destinations straight into the wire copy,
        // keeping the compact 8 choices intact for the next observation.
        if seen.is_none() && synthetic == 0 {
            let (packed, words) = words[..labels].split_at_mut(actions);
            let rows = words.as_chunks_mut::<ACTION>().0;
            self.fill_targets(g, menu, packed, rows);
            for row in rows {
                if row[2] as usize > prefix {
                    return Err("Invalid current action source");
                }
                if row[3] as usize > prefix {
                    return Err("Invalid current action target");
                }
            }
            return Ok(());
        }
        let physical = self.resolve(g, seen);
        let sources = self.shadow_sources(g, menu, seen, physical)?;
        let targets = self.shadow_targets(g, menu, words)?;
        let p = predict(g, self, seen, physical, &sources, &targets)?;
        let end = prefix + usize::from(p.extra.is_some());
        let rows = n - tail + end;
        let count = i16::try_from(rows).map_err(|_| "Too many current link faces")?;
        for &[_, from, to, _, _] in &p.links {
            if from as usize > end {
                if synthetic != 0 && from as usize == tail {
                    // A compact 8 access placeholder cannot stand in for
                    // a different card (or for the following history row).
                    return Err(UNRESOLVED_CURRENT);
                }
                return Err("Invalid current action source");
            }
            if to as usize > prefix {
                return Err("Invalid current action target");
            }
        }
        if seen.is_some() && p.marker.is_none() {
            return Err(UNRESOLVED_CURRENT);
        }

        // Shift history, subroutine facts, options and the unknown labels
        // together. Insert/remove exactly one label with its detached face.
        if tail != end {
            let old_len = words.len();
            let new_len = START + rows * (WIDTH + 1) + menu.len() * ACTION;
            words.resize(old_len.max(new_len), -1);
            words.copy_within(START + WIDTH * tail..old_len, START + WIDTH * end);
            words.truncate(new_len);
            words[0] = count;
        }
        if let Some(f) = p.extra {
            words[START + WIDTH * prefix..START + WIDTH * end].copy_from_slice(&f);
        } else if let Some(slot) = p.marker {
            words[START + WIDTH * (slot - 1) + 15] = 1;
        }
        let start = START + WIDTH * rows;
        for (row, [id, from, to, site, pos]) in words[start..].chunks_exact_mut(ACTION).zip(p.links)
        {
            row[0] = id;
            row[2..4].copy_from_slice(&[from, to]);
            row[24..26].copy_from_slice(&[site, pos]);
        }
        Ok(())
    }
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    menus: usize,
    exact_menus: usize,
    detached: usize,
    detached_exact: usize,
    missing_marker: usize,
    missing_by_prompt: BTreeMap<String, usize>,
    options: usize,
    original_gaps: usize,
    resolved: usize,
    detached_resolved: usize,
    unresolved: usize,
    unresolved_by_phase: BTreeMap<String, usize>,
}

impl Report {
    pub(super) fn check(
        &mut self,
        g: &Game,
        e: &Encoder,
        p: Proposal,
        label: &Label<'_>,
        prefix: usize,
    ) -> Result<Option<Value>, &'static str> {
        let extra = label
            .current
            .as_deref()
            .ok_or("Missing current face label")?;
        let links = label.links.as_deref().ok_or("Missing current links")?;
        if links.len() != p.links.len()
            || if label.zone == 18 {
                extra.len() != 32
                    || extra[1] != 18
                    || extra[15] != 1
                    || extra[2..4] != [0, 0]
                    || extra[20..22] != [0, 0]
            } else {
                !extra.is_empty()
            }
        {
            return Err("Misaligned current face or links");
        }
        if p.marker.is_some_and(|m| m != label.row)
            || p.extra.as_ref().is_some_and(|f| f.as_slice() != extra)
        {
            return Ok(Some(
                json!({"seed":label.seed, "step":label.step, "phase":format!("{:?}",g.phase),
                "marker":p.marker, "expected":label.row, "face":p.extra, "expectedFace":extra}),
            ));
        }
        self.menus += 1;
        self.options += links.len();
        let complete = p.marker.unwrap_or(0) == label.row;
        if !complete {
            self.missing_marker += 1;
            // A prompt can be linked to a facedown Archives row.
            // Leave the label anonymous even when the prompt reveals a print.
            let id = label.id.unwrap_or("hidden");
            *self
                .missing_by_prompt
                .entry(format!("{:?}/{}/{}", g.phase, label.zone, id))
                .or_default() += 1;
        }
        self.detached += usize::from(label.zone == 18);
        self.detached_exact += usize::from(p.extra.is_some());
        let mut exact = complete;
        for (i, (&got, &want)) in p.links.iter().zip(links).enumerate() {
            let old = tuple(&e.choices[i]);
            let changed = got != old;
            // An unchanged synthetic address can numerically equal a
            // detached label. Count it only if we restored the face too.
            let aliases = got[1..3].iter().any(|&n| n as usize > prefix) && p.extra.is_none();
            if changed
                && (got != want
                    || aliases
                    || got[1] as usize > prefix && label.fallback.binary_search(&i).is_err())
            {
                return Ok(Some(
                    json!({"seed":label.seed, "step":label.step, "option":i,
                    "phase":format!("{:?}",g.phase),"old":old, "got":got, "expected":want}),
                ));
            }
            self.original_gaps += usize::from(old != want);
            if got != want {
                self.unresolved += 1;
                *self
                    .unresolved_by_phase
                    .entry(format!("{:?}/{}", g.phase, label.zone))
                    .or_default() += 1;
            } else if changed {
                self.resolved += 1;
                self.detached_resolved += usize::from(got[1] as usize > prefix);
            }
            exact &= got == want && !aliases;
        }
        self.exact_menus += usize::from(exact);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{Side, id},
        game::Phase,
        menu::test_game,
    };

    fn compact_eight(g: &Game, previous: Option<Choice>) -> (Encoder, Vec<Action>, Vec<i16>) {
        let mut menu = vec![];
        g.actions(&mut menu);
        let mut e = Encoder::default();
        let mut words = Vec::new();
        e.encode(g, &[], &menu, previous, &mut words);
        e.with_subroutines(g, &menu, &mut words, true).unwrap();
        crate::tensor::RunHistory::default()
            .observe(g, &mut words)
            .unwrap();
        e.access_links(g, &menu, &mut words).unwrap();
        (e, menu, words)
    }

    #[test]
    fn linked_choices_rerank_only_ties_left_after_target_projection_and_remember_the_new_rank() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.discard[1] = vec![id("muse").unwrap(); 3];
        let menu = [0, 1, 0, 2, 0].map(|slot| Action {
            kind: "choice",
            purpose: Some("order"),
            trigger_subject: Some(crate::game::TriggerSubject::Heap(slot)),
            ..Default::default()
        });
        let mut e = Encoder::default();
        let mut words = vec![];
        e.encode(&g, &[], &menu, None, &mut words);
        e.with_subroutines(&g, &menu, &mut words, true).unwrap();
        let old = e.choices.clone();
        assert_eq!(
            old.iter().map(|a| a[21]).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        let mut expected = words.clone();
        e.policy_links(&g, &menu, &mut expected, false).unwrap();
        assert_eq!(e.choices, old);
        e.policy_links(&g, &menu, &mut words, true).unwrap();
        let start = 52 + 32 * words[0] as usize;
        let mut history = old;
        for (i, rank) in [1, 0, 2, 0, 3].into_iter().enumerate() {
            expected[start + i * ACTION + 21] = rank;
            history[i][21] = rank;
        }
        assert_eq!(words, expected);
        assert_eq!(e.choices, history);
        assert_ne!(words[start + 3], words[start + ACTION + 3]);
        for i in [1, 4] {
            let (next, _, _) = compact_eight(&g, Some(e.choices[i]));
            let previous = next.board.iter().find(|row| row[1] == 22).unwrap();
            assert_eq!(previous[17], history[i][21]);
        }
    }

    #[test]
    fn linked_choices_use_visible_deck_positions_but_never_private_slots() {
        let g = test_game(Side::Runner, &[], 4, 10);
        let mut menu = [Action {
            kind: "choice",
            ..Default::default()
        }; 3];
        menu[0].stack_slot = Some(19);
        menu[1].deck_position = Some(2);
        menu[2].stack_slot = Some(3);
        let mut e = Encoder::default();
        let mut words = vec![];
        e.encode(&g, &[], &menu, None, &mut words);
        e.with_subroutines(&g, &menu, &mut words, true).unwrap();
        assert_eq!(e.choices[1][11], 2);
        e.policy_links(&g, &menu, &mut words, true).unwrap();
        assert_eq!(
            e.choices.iter().map(|a| a[21]).collect::<Vec<_>>(),
            [1, 0, 2]
        );
    }

    #[test]
    fn hosted_event_and_grip_copy_share_the_run_quote_but_keep_distinct_sources() {
        let mut g = test_game(Side::Runner, &["privileged_access"], 4, 8);
        crate::rig::place(&mut g, id("bling").unwrap(), 0, None).unwrap();
        g.rig.bling.push(id("privileged_access").unwrap());
        let (e, menu, mut words) = compact_eight(&g, None);
        e.current_links(&g, &menu, &mut words).unwrap();
        let mut zones = vec![];
        let at = 52 + words[0] as usize * 32;
        let (server, slot) = e.site("archives");
        for (i, a) in menu.iter().enumerate().filter(|(_, a)| a.kind == "play") {
            let row = &words[at + i * ACTION..];
            assert_eq!(row[2], e.choices[i][2]);
            assert_eq!(e.choices[i][3], 0);
            assert_eq!((row[3], row[24]), (slot, server));
            zones.push(e.board[row[2] as usize - 1][1]);
            assert_eq!(a.rig_hosted.is_some(), zones.last() == Some(&17));
        }
        assert_eq!(zones, [6, 17]);
    }

    #[test]
    fn prompt_free_wire_resolves_a_run_destination_only_for_the_current_menu() {
        let g = test_game(Side::Runner, &["trick_shot"], 4, 20);
        let (mut e, menu, mut words) = compact_eight(&g, Some([0; ACTION]));
        let i = menu.iter().position(|a| a.kind == "play").unwrap();
        let start = 52 + words[0] as usize * 32 + i * ACTION;
        let old = e.choices.clone();
        assert_eq!(old[i][3], 0);
        let mut expected = words.clone();
        let (server, slot) = e.site("rd");
        assert!(slot > 0);
        expected[start + 3] = slot;
        expected[start + 24..start + 26].copy_from_slice(&[server, 0]);
        e.current_links(&g, &menu, &mut words).unwrap();
        assert_eq!(words, expected);
        assert_eq!(e.choices, old);

        // A malformed link into the history row must still be rejected,
        // even when the option in the frame agrees with the encoder.
        for column in [2, 3] {
            let mut frame = words.clone();
            e.choices[i] = old[i];
            e.choices[i][column] = frame[0];
            frame[start..start + ACTION].copy_from_slice(&e.choices[i]);
            assert_eq!(
                e.current_links(&g, &menu, &mut frame),
                Err(if column == 2 {
                    "Invalid current action source"
                } else {
                    "Invalid current action target"
                })
            );
        }
    }

    #[test]
    fn naming_either_live_identity_links_to_the_operation_without_selecting_the_identity() {
        let mut g = test_game(Side::Corp, &["complete_image"], 3, 20);
        // The two tutorial identities in test_game are outside the Open pool.
        g.identities = [
            id("nbn_reality_plus").unwrap(),
            id("tao_salonga_telepresence_magician").unwrap(),
        ];
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        g.points[1] = 3;
        g.success = true;
        let mut actions = Vec::new();
        g.actions(&mut actions);
        g.apply(*actions.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        let (e, menu, mut words) = compact_eight(&g, None);
        assert_eq!(menu.len(), 611);
        e.current_links(&g, &menu, &mut words).unwrap();
        for identity in g.identities {
            let i = menu.iter().position(|a| a.id == Some(identity)).unwrap();
            assert_eq!(e.choices[i][2], 0);
            let at = 52 + words[0] as usize * 32 + i * ACTION;
            let source = words[at + 2] as usize;
            assert_eq!(words[at], identity as i16);
            assert_ne!(source, 0);
            assert_eq!(
                words[52 + (source - 1) * 32],
                id("complete_image").unwrap() as i16
            );
        }
    }

    #[test]
    fn current_links_add_a_deck_prompt_but_remember_the_unlinked_selection() {
        let mut g = test_game(Side::Corp, &["palisade"], 3, 8);
        let ice = id("palisade").unwrap();
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.deal.corp.deck[0] = ice;
        g.phase = Phase::Identity;
        g.identity.top = Some(crate::identity::top::Stage::Destination(0));
        let (e, menu, mut words) = compact_eight(&g, None);
        let old = e.choices.clone();
        let slot = words[0] as usize + 1;
        e.current_links(&g, &menu, &mut words).unwrap();
        assert_eq!(words[0] as usize, slot);
        let at = 52 + (slot - 1) * 32;
        assert_eq!(&words[at..at + 2], &[ice as i16, 18]);
        assert_eq!(words[at + 15], 1);
        assert_eq!(words[at + 32 + 2], slot as i16);
        assert_eq!(words[at + 32], ice as i16);
        assert!(words[words.len() - slot..].iter().all(|&l| l == -1));
        assert_eq!(e.choices, old);
        assert_eq!(old[0][0], 0);
        let (e, menu, mut next) = compact_eight(&g, Some(e.choices[0]));
        e.current_links(&g, &menu, &mut next).unwrap();
        assert_eq!(&next[at + 32..at + 34], &[0, 22]);
    }

    #[test]
    fn current_links_remove_the_placeholder_and_preserve_history_and_private_cards() {
        let mut g = test_game(Side::Runner, &[], 4, 12);
        let agenda = id("offworld_office").unwrap();
        g.deal.corp.hand = vec![agenda; 3];
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.slot = Some(2);
        r.accessed_hq = vec![(1, agenda), (2, agenda)];
        let mut previous = [0; ACTION];
        previous[22] = 17;
        let wire = |g: &Game| {
            let (e, menu, mut words) = compact_eight(g, Some(previous));
            let mut expected = words.clone();
            let slot = e
                .board
                .iter()
                .enumerate()
                .filter(|(_, b)| b[1] == 5)
                .nth(2)
                .unwrap()
                .0;
            expected[52 + 32 * slot + 15] = 1;
            let at = 52 + 32 * e.board.iter().position(|b| b[1] == 18).unwrap();
            expected.drain(at..at + 32);
            expected.pop();
            expected[0] -= 1;
            e.current_links(g, &menu, &mut words).unwrap();
            assert_eq!(words, expected);
            assert_eq!((words[at + 1], words[at + 15]), (22, 17));
            words
        };
        let a = wire(&g);
        g.deal.corp.hand[0] = id("hedge_fund").unwrap();
        assert_eq!(wire(&g), a);
        g.run.as_mut().unwrap().accessed_hq.pop();
        let (e, menu, mut invalid) = compact_eight(&g, None);
        let original = invalid.clone();
        assert_eq!(
            e.current_links(&g, &menu, &mut invalid),
            Err(UNRESOLVED_CURRENT)
        );
        assert_eq!(invalid, original);
        invalid.pop();
        assert_eq!(
            e.current_links(&g, &menu, &mut invalid),
            Err("Misaligned current link frame")
        );
    }

    #[test]
    fn set_aside_access_targets_the_selected_copy_but_tools_keep_their_own_source() {
        let mut g = test_game(Side::Runner, &[], 4, 8);
        let asset = id("urtica_cipher").unwrap();
        let tool = id("gourmand").unwrap();
        crate::rig::place(&mut g, tool, 0, None).unwrap();
        g.resolving = Some(id("khusyuk").unwrap());
        g.phase = Phase::Access;
        g.servers.removed.push(asset);
        g.effect.set_aside([asset, asset]);
        g.effect.aside_access = true;
        g.revealed = Some(asset);
        let r = g.run.get_or_insert_default();
        r.server = "rd";
        r.slot = Some(1);

        let (e, menu, mut words) = compact_eight(&g, None);
        let slots: Vec<_> = e
            .board
            .iter()
            .enumerate()
            .filter(|(_, b)| b[1] == 11)
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(slots.len(), 4); // removal, two set aside, later reveal
        let old = e.choices.clone();
        assert!(old.iter().all(|a| e.board[a[2] as usize - 1][1] == 18));
        assert!(menu.iter().any(|a| a.access_rig.is_some()));
        assert!(menu.iter().any(|a| a.access == Some("leave")));
        assert!(
            menu.iter()
                .any(|a| a.access == Some("trash") && a.access_rig.is_none())
        );
        e.current_links(&g, &menu, &mut words).unwrap();
        let start = 52 + 32 * words[0] as usize;
        for slot in &slots {
            assert_eq!(
                words[52 + (slot - 1) * 32 + 15],
                i16::from(*slot == slots[2])
            );
        }
        for (a, row) in menu.iter().zip(words[start..].chunks_exact(ACTION)) {
            if a.access_rig.is_some() {
                assert_eq!((row[0], row[2]), (tool as i16, e.rig_rows[0]));
            } else {
                assert_eq!((row[0], row[2]), (asset as i16, slots[2] as i16));
            }
        }
        assert_eq!(e.choices, old);
        // A stale set-aside slot must not resolve to an identical later reveal.
        g.run.as_mut().unwrap().slot = Some(2);
        assert_eq!(e.resolve(&g, Some(asset)), None);
    }

    #[test]
    fn facedown_archives_gets_an_address_without_copying_the_prompt_print() {
        let mut g = test_game(Side::Runner, &[], 4, 8);
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "archives";
        r.slot = Some(1);
        let mut e = Encoder::default();
        e.board.extend([face(None, 7), face(None, 7)]);
        for (name, phase) in [
            ("nanomanagement", Phase::Access),
            ("hedge_fund", Phase::Access),
            ("nightmare_archive", Phase::AccessChoice),
        ] {
            g.phase = phase;
            let seen = id(name).unwrap();
            e.board.truncate(2);
            e.board.push(face(Some(seen), 18));
            let mut row = [0; ACTION];
            row[0] = seen as i16;
            row[2] = 3;
            e.choices = vec![row];
            let p = predict(&g, &e, Some(seen), None, &e.choices, &e.choices).unwrap();
            assert_eq!(p.marker, Some(2));
            assert!(p.extra.is_none());
            assert_eq!(p.links, [[0, 2, 0, 0, 0]]);
        }
    }

    #[test]
    fn a_revealed_top_card_does_not_point_at_its_twin_or_the_synthetic_access() {
        let mut g = test_game(Side::Corp, &["palisade"], 3, 8);
        let ice = id("palisade").unwrap();
        g.phase = Phase::Identity;
        g.identity.top = Some(crate::identity::top::Stage::Destination(0));
        let mut e = Encoder::default();
        e.board.push(face(Some(ice), 5));
        e.board.push(face(Some(id("hedge_fund").unwrap()), 18));
        e.choices.push([0; ACTION]);
        let proposal = |seen| predict(&g, &e, seen, None, &e.choices, &e.choices).unwrap();
        let p = proposal(Some(ice));
        assert_eq!(p.marker, Some(2));
        assert_eq!(p.links, [[ice as i16, 2, 0, 0, 0]]);
        let f = p.extra.unwrap();
        assert_eq!([f[1], f[15], f[23]], [18, 1, 1]);
        assert_eq!(proposal(None).marker, None);
        assert_eq!(proposal(None).links, [[0; 5]]);
        let mut label = Label {
            seed: "test/0",
            deal: 0,
            step: 0,
            seat: "corp",
            row: 2,
            zone: 18,
            site: 0,
            position: 0,
            path: Some("focus"),
            id: Some("palisade"),
            fallback: vec![0],
            links: Some(p.links.clone()),
            current: Some(f.to_vec()),
            destinations: None,
        };
        let mut check = Report::default();
        assert!(check.check(&g, &e, p, &label, 1).unwrap().is_none());
        assert_eq!((check.exact_menus, check.detached_resolved), (1, 1));
        label.current.as_mut().unwrap()[23] = 0;
        assert!(
            check
                .check(&g, &e, proposal(Some(ice)), &label, 1)
                .unwrap()
                .is_some()
        );
        assert_eq!(e.choices, [[0; ACTION]]);
    }

    #[test]
    fn rd_focus_uses_the_disclosed_face_and_an_explicit_destination_wins() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        let run = g.run.insert(Default::default());
        run.server = "rd";
        run.slot = Some(0);
        g.phase = Phase::Access;
        let mut e = Encoder::default();
        let mut site = [0; 32];
        site[1..3].copy_from_slice(&[14, 2]);
        e.board.push(site);
        e.choices.push([0; ACTION]);
        let mut target = e.choices.clone();
        target[0][3] = 1;
        target[0][24] = 2;
        let seen = id("offworld_office").unwrap();
        let p = predict(&g, &e, Some(seen), None, &e.choices, &target).unwrap();
        assert_eq!(p.links, [[seen as i16, 2, 1, 2, 0]]);
        assert_eq!(p.extra.unwrap()[22], 4);
        g.run.as_mut().unwrap().server = "archives";
        assert!(detached_face(&g, seen).is_none());
    }
}

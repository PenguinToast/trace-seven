//! Combine the two independent edits with the acting seat's prompt marker.
//! The compact access placeholder is not proof of a focus. Only a visible
//! prompt whose owner is still in a deck can introduce a new face here.
use super::{CardId, Encoder, Game, Label, Source, shadow::Link, source};
use crate::tensor::{Choice, Face, face};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) struct Proposal {
    marker: Option<usize>,
    extra: Option<Face>,
    links: Vec<Link>,
}

fn deck_prompt(g: &Game, visible: CardId) -> bool {
    match source(g, visible) {
        Some(Source::Deck) => true,
        // An explicit R&D reveal or access can give either player a prompt.
        // Never read the slot itself, or infer the visible print from the deck.
        Some(Source::Access) => g.run.as_ref().is_some_and(|r| {
            r.deck_access(g)
                && r.slot.is_some()
                && r.access_encounter.is_none()
                && r.stolen_focus.is_none()
                && crate::reactions::access_trash(g).is_none()
        }),
        _ => false,
    }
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
        .filter(|&id| physical.is_none() && deck_prompt(g, id))
        .map(|id| {
            let mut f = face(Some(id), 18);
            f[15] = 1;
            f[22] = i16::from(crate::servers::requirement(g, id).unwrap_or_default());
            f
        });
    // A new facedown Archives card can still have a public physical
    // address while the Runner is prompted. The compact synthetic face
    // may contain a print, but the projected Archives row stays anonymous.
    let hidden = seen
        .filter(|&id| {
            physical.is_none()
                && extra.is_none()
                && g.side == super::Side::Runner
                && g.phase == super::Phase::Access
                && matches!(source(g, id), Some(Source::Access))
        })
        .and_then(|_| e.access_face(g, &e.board))
        .filter(|&i| e.board[i][0] == 0 && e.board[i][1] == 7)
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
            row[1] = i16::try_from(slot).map_err(|_| "Archives address out of range")?;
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
        tensor::ACTION,
    };

    #[test]
    fn facedown_archives_gets_an_address_without_copying_the_prompt_print() {
        let mut g = test_game(Side::Runner, &[], 4, 8);
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "archives";
        r.slot = Some(1);
        let mut e = Encoder::default();
        e.board.extend([face(None, 7), face(None, 7)]);
        for name in ["nanomanagement", "hedge_fund"] {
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
        assert!(!deck_prompt(&g, seen));
    }
}

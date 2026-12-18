//! Compact 8 keeps the compact 6 access face, but ordinary Runner actions
//! can point back to the same card on the projected board.
use super::{ACTION, Encoder, Face};
use crate::catalog::Side;
use crate::game::{Action, Game, Phase};

impl Encoder {
    // The access cursor addresses one physical card. Never search by print:
    // an identical agenda can be visible elsewhere, even on an R&D access.
    pub(super) fn access_face(&self, g: &Game, board: &[Face]) -> Option<usize> {
        let run = g.run.as_ref()?;
        let slot = run.slot?;
        if run.stolen_focus.is_some()
            || run.access_encounter.is_some()
            || crate::reactions::access_trash(g).is_some()
            || crate::reactions::ordering(g)
            || g.rig.carnivore.is_some()
            || g.effect.eye
        {
            return None;
        }
        let (zone, slot) = if g.effect.aside_access {
            // Khusyuk and Deep Dive select a physical card within the
            // public set-aside suffix of other_cards, before later reveals.
            if run.root || slot >= g.effect.aside.len() {
                return None;
            }
            let offset = crate::run::other_cards(g, Side::Corp)
                .count()
                .checked_sub(g.effect.aside.len())?;
            (11, offset + slot)
        } else if run.root {
            let (server, _) = self.site(run.access_server());
            let position = i16::try_from(slot + 1).ok()?;
            return board
                .iter()
                .position(|row| row[1] == 16 && row[2] == server && row[3] == position);
        } else {
            match run.access_server() {
                "hq" => (5, slot),
                "archives" => (7, slot),
                _ => return None,
            }
        };
        // Hidden cards keep their own rows. Count every slot, then check
        // visibility against the already projected synthetic access face.
        board
            .iter()
            .enumerate()
            .filter(|(_, row)| row[1] == zone)
            .nth(slot)
            .map(|(i, _)| i)
    }

    /// Apply after captions (which use the zone 18 print) and before saving
    /// this seat's chosen action. No change to the board or option ordering.
    pub fn access_links(
        &mut self,
        g: &Game,
        menu: &[Action],
        words: &mut [i16],
    ) -> Result<(), &'static str> {
        if g.side != Side::Runner || g.phase != Phase::Access {
            return Ok(());
        }
        if words.len() < 52
            || words[0] < 0
            || words[1] as usize != menu.len()
            || words.len() != 52 + words[0] as usize * 33 + menu.len() * ACTION
            || self.choices.len() != menu.len()
        {
            return Err("Invalid compact access frame");
        }
        // Compact 8 and its history only relink HQ, Archives and roots.
        if g.effect.aside_access {
            return Ok(());
        }
        let n = words[0] as usize;
        let (faces, tail) = words[52..].split_at_mut(n * 32);
        let board = faces.as_chunks::<32>().0;
        let Some(index) = self.access_face(g, board) else {
            return Ok(());
        };
        let print = board[index][0];
        if print <= 0 {
            return Ok(());
        }
        for (a, row) in menu.iter().zip(tail.chunks_exact_mut(ACTION)) {
            if !matches!(a.access, Some("steal" | "trash" | "leave"))
                || a.access_rig.is_some()
                || a.access_event
            {
                continue;
            }
            if row[2] <= 0
                || !board
                    .get(row[2] as usize - 1)
                    .is_some_and(|r| r[1] == 18 && r[0] == print)
            {
                continue;
            }
            row[2] = (index + 1) as i16;
            let target = if row[3] == 0 { row[2] } else { row[3] };
            let face = board
                .get(target as usize - 1)
                .ok_or("Invalid access target link")?;
            row[24..26].copy_from_slice(&face[2..4]);
        }
        self.remember(menu, words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, tensor::RunHistory};

    // Compare the complete post-caption frame, including the unchanged
    // synthetic access face, labels, tool choices and saved action history.
    fn check(g: &Game, expected: Option<(i16, usize)>) -> Vec<i16> {
        let mut e = Encoder::default();
        let mut menu = Vec::new();
        let mut words = Vec::new();
        g.actions(&mut menu);
        e.encode(g, &[], &menu, None, &mut words);
        e.with_subroutines(g, &menu, &mut words, true).unwrap();
        RunHistory::default().observe(g, &mut words).unwrap();
        let mut reference = words.clone();
        let start = 52 + 32 * words[0] as usize;
        let old = e.choices.clone();
        e.access_links(g, &menu, &mut words).unwrap();
        let mut basics = 0;
        for (j, a) in menu.iter().enumerate() {
            if a.access_rig.is_some() || a.access_event {
                continue;
            }
            assert!(matches!(a.access, Some("trash" | "leave" | "steal")));
            basics += 1;
            let from = old[j][2] as usize;
            assert_eq!(e.board[from - 1][1], 18);
            if let Some((zone, which)) = expected {
                let (slot, face) = e
                    .board
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f[1] == zone)
                    .nth(which)
                    .unwrap();
                assert!(face[0] > 0);
                assert_eq!(face[0], e.board[from - 1][0]);
                let i = start + j * ACTION;
                reference[i + 2] = (slot + 1) as i16;
                reference[i + 24..i + 26].copy_from_slice(&face[2..4]);
            }
        }
        assert!(basics > 0);
        assert_eq!(words, reference);
        assert_eq!(
            e.choices.as_flattened(),
            &words[start..start + menu.len() * ACTION]
        );
        if let Some((16, _)) = expected {
            assert!(menu.iter().any(|a| a.access_rig.is_some()));
            assert!(menu.iter().any(|a| a.access_event));
            let selected = e.choices[0];
            e.encode(g, &[], &menu, Some(selected), &mut Vec::new());
            let last = e.board.last().unwrap();
            assert_eq!(
                [last[1], last[4], last[5]],
                [22, selected[24], selected[25]]
            );
        }
        words
    }

    #[test]
    fn other_server_root_links_leave_and_trash_but_keeps_access_tools_synthetic() {
        let mut g = test_game(Side::Corp, &["regolith_mining_license"; 2], 3, 12);
        for _ in 0..2 {
            g.phase = Phase::Action;
            let mut menu = vec![];
            g.actions(&mut menu);
            g.apply(
                *menu
                    .iter()
                    .find(|a| a.kind == "play" && a.server == Some("new"))
                    .unwrap(),
            )
            .unwrap();
        }
        g.side = Side::Runner;
        g.active = Side::Runner;
        crate::rig::place(&mut g, id("gourmand").unwrap(), 0, None).unwrap();
        g.resolving = Some(id("eye_for_an_eye").unwrap());
        g.phase = Phase::Access;
        g.credits[1] = 10;
        let r = g.run.get_or_insert_default();
        r.server = "remote1";
        r.other_root = Some("remote2");
        r.root = true;
        r.slot = Some(0);
        for s in &mut g.servers.sites[3..] {
            s.root[0].seen = true;
        }
        check(&g, Some((16, 1)));
        // A different visible copy never justifies revealing the focus.
        g.servers.sites[4].root[0].seen = false;
        check(&g, None);
    }

    #[test]
    fn duplicate_agendas_use_exact_hq_and_archives_slots_and_never_alias_rd() {
        let mut g = test_game(Side::Runner, &[], 4, 12);
        let agenda = id("offworld_office").unwrap();
        g.deal.corp.hand = vec![agenda; 3];
        g.deal.corp.deck[0] = agenda;
        g.archive(agenda, true);
        g.archive(agenda, true);
        g.phase = Phase::Access;
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.slot = Some(2);
        r.accessed_hq = vec![(1, agenda), (2, agenda)];
        let shown = check(&g, Some((5, 2)));
        g.deal.corp.hand[0] = id("hedge_fund").unwrap();
        assert_eq!(check(&g, Some((5, 2))), shown);
        g.run.as_mut().unwrap().accessed_hq.pop();
        check(&g, None);
        let r = g.run.as_mut().unwrap();
        r.server = "archives";
        r.slot = Some(1);
        check(&g, Some((7, 1)));
        let r = g.run.as_mut().unwrap();
        r.server = "rd";
        r.slot = Some(0);
        check(&g, None);
    }
}

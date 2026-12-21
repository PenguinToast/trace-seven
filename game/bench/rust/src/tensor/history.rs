//! Manual compact 6 adds only facts available to this deal's Runner.
//! Never update this memory for a Corp observation or a bypassed pass.
use crate::catalog::Side;
use crate::game::{Game, Phase};

#[derive(Default)]
pub struct RunHistory {
    turn: Option<u32>,
    previous: Option<&'static str>,
    targets: Vec<Target>,
    // Opaque installation handle and the first turn observed on an action.
    // Reuse the two buffers when replacing the set of observed roots.
    roots: Vec<(u32, u32)>,
    next_roots: Vec<(u32, u32)>,
}

struct Target {
    server: &'static str,
    visits: i16,
    reached: bool,
}

impl RunHistory {
    fn visit(
        &mut self,
        server: Option<&'static str>,
        turn: u32,
        phase: i16,
    ) -> Result<(), &'static str> {
        if self.turn != Some(turn) {
            self.turn = Some(turn);
            self.targets.clear();
            self.previous = None;
        }
        let previous = std::mem::replace(&mut self.previous, server);
        let Some(server) = server else { return Ok(()) };
        let target = match self.targets.iter_mut().find(|t| t.server == server) {
            Some(t) => t,
            None => {
                self.targets.push(Target {
                    server,
                    visits: 0,
                    reached: false,
                });
                self.targets.last_mut().unwrap()
            }
        };
        if previous != Some(server) {
            target.visits = target
                .visits
                .checked_add(1)
                .ok_or("Too many observed runs")?;
        }
        // Projected access, success or breach. Reaching a server need not
        // mean the run was successful (e.g. Flagship).
        target.reached |= matches!(phase, 4 | 14 | 15);
        Ok(())
    }

    /// Apply once to a complete compact-5 frame, before sending or comparing
    /// it. The previous action belongs to the unmodified menu in both profiles.
    pub fn observe(&mut self, g: &Game, words: &mut [i16]) -> Result<(), &'static str> {
        self.observe_rows(g, words, None)
    }

    pub(super) fn observe_rows(
        &mut self,
        g: &Game,
        words: &mut [i16],
        installed: Option<std::ops::Range<usize>>,
    ) -> Result<(), &'static str> {
        if g.side != Side::Runner {
            return Ok(());
        }
        let (prefix, rest) = words
            .split_at_mut_checked(52)
            .ok_or("Missing history state")?;
        let rows = usize::try_from(prefix[0]).map_err(|_| "Invalid history board size")?;
        let board = rest.get_mut(..rows * 32).ok_or("Missing history board")?;
        let state = &mut prefix[4..];
        // Corp turns never carry these flags. The central mask can still
        // belong to last turn until start-window priority has finished.
        if g.active == Side::Runner && g.success {
            state[28] = 1;
            for (field, bit) in state[29..32].iter_mut().zip([1, 2, 4]) {
                *field = i16::from(g.rig.successful_centrals & bit != 0);
            }
        }
        // Profiles 6–9 infer visits only from observations. Compact 10
        // counts public events even during skipped priority windows.
        if g.structured_runs.is_none() {
            let server = g.run.as_ref().filter(|r| !r.outside_run).map(|r| r.server);
            self.visit(server, g.turn, state[24])?;
        }
        let action = g.phase == Phase::Action;
        let board = board.as_chunks_mut::<32>().0;
        for row in board
            .get_mut(installed.unwrap_or(0..rows))
            .ok_or("Invalid history span")?
        {
            if !matches!(row[1], 14 | 16) {
                continue;
            }
            let site = usize::try_from(row[2] - 1).map_err(|_| "Invalid history server")?;
            let s = g.servers.sites.get(site).ok_or("Missing history server")?;
            if row[1] == 14 {
                if let Some(runs) = &g.structured_runs {
                    row[16..18].copy_from_slice(runs.get(s.id).unwrap_or(&[0, 0]));
                } else if let Some(t) = self.targets.iter().find(|t| t.server == s.id) {
                    row[16] = t.visits;
                    row[17] = i16::from(t.reached);
                }
                continue;
            }
            let slot = usize::try_from(row[3] - 1).map_err(|_| "Invalid history root")?;
            let handle = s.root.get(slot).ok_or("Missing history root")?.instance;
            let first = self
                .roots
                .iter()
                .find(|(key, _)| *key == handle)
                .map_or(g.turn, |&(_, turn)| turn);
            row[17] = i16::try_from(g.turn - first).map_err(|_| "Invalid observed root age")?;
            if action {
                self.next_roots.push((handle, first));
            }
        }
        if action {
            std::mem::swap(&mut self.roots, &mut self.next_roots);
            self.next_roots.clear();
        }
        Ok(())
    }
}

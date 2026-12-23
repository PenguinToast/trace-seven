use super::{Ice, Job, Route, Site, deal::Shuffle};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum District {
    River,
    Underway,
    Beanstalk,
    Floodplain,
}

impl District {
    fn tour(seed: u32, round: u64) -> [Self; 8] {
        let mut random = Shuffle::new(
            seed.wrapping_add((round as u32).wrapping_add(1).wrapping_mul(0x85ebca6b)),
        );
        let mut districts = [
            Self::River,
            Self::Underway,
            Self::Beanstalk,
            Self::Floodplain,
        ];
        random.apply(&mut districts);
        let [a, b, c, d] = districts;
        let mut returns = [a, c];
        random.apply(&mut returns);
        [a, b, c, d, b, returns[0], d, returns[1]]
    }

    pub(crate) fn for_attempt(attempt: u64, city_seed: Option<u32>) -> Self {
        use District::*;
        if attempt <= 2 {
            return River;
        }
        if let Some(seed) = city_seed.filter(|_| attempt > 5) {
            let round = (attempt - 6) / 8;
            let mut tour = Self::tour(seed, round);
            let prior = if round == 0 {
                Floodplain
            } else {
                Self::tour(seed, round - 1)[7]
            };
            // Swapping only odd-numbered stops avoids repeating the previous
            // district without changing which nights have an audit.
            if tour[0] == prior {
                tour.swap(0, 2);
            }
            return tour[((attempt - 6) % 8) as usize];
        }
        [
            Underway, Beanstalk, Floodplain, River, Beanstalk, Underway, River, Floodplain,
        ][((attempt - 3) % 8) as usize]
    }
    pub(super) fn landmark(self) -> Option<(usize, Job)> {
        match self {
            Self::River => None,
            Self::Underway => Some((1, Job::Switchyard)),
            Self::Beanstalk => Some((3, Job::Skyhook)),
            Self::Floodplain => Some((5, Job::Sluice)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bank {
    Left,
    Center,
    Right,
}

impl Route {
    pub fn district(&self) -> District {
        self.sites
            .iter()
            .find_map(|s| match s.job {
                Job::Switchyard => Some(District::Underway),
                Job::Skyhook => Some(District::Beanstalk),
                Job::Sluice => Some(District::Floodplain),
                _ => None,
            })
            .unwrap_or(District::River)
    }

    fn positions(&self) -> impl Iterator<Item = (&Site, u8, Bank)> {
        let extra = self.district().landmark().map(|(i, _)| i);
        self.sites.iter().enumerate().map(move |(i, site)| {
            if self.attempt == 1 && i == 0 {
                return (site, 1, Bank::Center);
            }
            if Some(i) == extra {
                return (site, (i / 2 + 1) as u8, Bank::Center);
            }
            let slot =
                i + usize::from(self.attempt == 1) - usize::from(extra.is_some_and(|j| i > j));
            (
                site,
                (slot / 2 + 1) as u8,
                if slot.is_multiple_of(2) {
                    Bank::Left
                } else {
                    Bank::Right
                },
            )
        })
    }
    pub fn choices(&self) -> Vec<&Site> {
        self.reachable(false)
    }
    pub fn next(&self) -> Vec<&Site> {
        self.reachable(true)
    }
    fn reachable(&self, after: bool) -> Vec<&Site> {
        let mut visited = Vec::with_capacity(3);
        let mut row = Vec::with_capacity(3);
        for (site, stage, bank) in self.positions() {
            if site.result.is_some() || (after && self.job == site.job) {
                visited.push(bank);
            }
            if stage == self.stage.saturating_add(u8::from(after)) {
                row.push(site);
            }
        }
        match visited.last() {
            None | Some(Bank::Center) => return row,
            Some(Bank::Right) => row.reverse(),
            Some(Bank::Left) => {}
        }
        let second = self.stage + u8::from(after) == 2;
        match self.district() {
            District::Underway if second || visited.first() == Some(&Bank::Center) => {
                row.truncate(1)
            }
            District::Beanstalk => row.truncate(if second { 2 } else { 1 }),
            District::Floodplain => row.truncate(2),
            District::River if visited.contains(&Bank::Left) && visited.contains(&Bank::Right) => {
                row.truncate(1)
            }
            _ => {}
        }
        row
    }

    fn live_feeds(&self) -> impl Iterator<Item = &Site> {
        let bank = if self.district() == District::Floodplain {
            self.positions()
                .find(|(s, stage, _)| *stage == 2 && (s.result.is_some() || s.job == self.job))
                .map(|(_, _, b)| b)
        } else {
            None
        };
        self.positions().filter_map(move |(s, stage, b)| {
            (stage == 3 && (b == Bank::Center || bank.is_none_or(|selected| selected == b)))
                .then_some(s)
        })
    }
    pub fn headquarters_sites(&self) -> impl Iterator<Item = &Site> {
        self.sites
            .iter()
            .filter(|s| s.result.is_some() || self.live_feeds().any(|feed| feed.job == s.job))
    }
    pub fn local_lift(&self) -> bool {
        self.district() == District::Beanstalk
            && self.stage >= 2
            && self.job != Job::Skyhook
            && !self
                .sites
                .iter()
                .any(|s| s.job == Job::Skyhook && s.result.is_some())
    }
    pub fn grid_shift(&self) -> Option<(Ice, Ice)> {
        let cut = self
            .live_feeds()
            .find(|s| s.result.is_some() || s.job == self.job)?
            .grid?;
        let boosted = self
            .live_feeds()
            .find_map(|s| s.grid.filter(|&g| g != cut))?;
        Some((cut, boosted))
    }
}

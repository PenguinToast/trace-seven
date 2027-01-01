//! Strength forecasts start from the viewing seat's facts. A proposed
//! face never grants access to the hidden installation in the game.
use super::*;

impl StrengthQuote {
    /// Price a new attachment without replaying existing modifiers.
    /// Before a possible rez the host's protective text may still be inactive.
    pub fn attachment(
        source: &trace7_cards::Definition,
        host: crate::PrintId,
        viruses: i16,
        can_lower: bool,
    ) -> Option<Self> {
        let target = StrengthTarget {
            encountered: false,
            card: host.card(),
            host: true,
            hosted: false,
            protects_host_server: host.card().kind == crate::Kind::Ice,
            viruses,
        };
        Self::modifier(source, target, can_lower)
    }

    fn modifier(
        source: &trace7_cards::Definition,
        target: StrengthTarget,
        can_lower: bool,
    ) -> Option<Self> {
        let mut encounter_delta = 0;
        let (amount, _) = contribution(
            source.modify_strength?,
            target,
            || can_lower,
            Some(&mut encounter_delta),
        );
        Some(Self {
            current: i64::from(amount),
            encounter_delta,
        })
    }
}

impl Observation {
    /// Keep the authoritative total for an existing defender. Only the
    /// difference caused by spending is new. For a proposed rez there is
    /// no such total, so collect all visible sources on the proposed face.
    pub fn ice_strength_at<'a, C: Strength>(
        &self,
        ice: &Card,
        site: &Server,
        rig: impl Iterator<Item = &'a Card> + Clone,
        remaining: i64,
        context: impl Fn(i64) -> C,
    ) -> Option<StrengthQuote> {
        let id = ice.id.or(ice.seen_id)?;
        let text = ice.live_text();
        let global = |ctx: &C| {
            [
                self.corp.active_identity,
                self.corp.active_current,
                self.runner.active_current,
                self.active_lockdown,
            ]
            .into_iter()
            .flatten()
            .filter_map(definition)
            .chain(self.corp.scored.iter().filter_map(Card::live_text))
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter_map(Card::rezzed_text),
            )
            .flat_map(|d| d.modifiers)
            .filter_map(|&m| global_bonus(m, ctx.corp_credits(), |name| ice.ice_has_type(name)))
            .map(i64::from)
            .sum::<i64>()
        };
        let base =
            |ctx: &C| Some(global(ctx) + i64::from(printed(id, ctx, ice.suppressed, |_, _| {})?));
        let ctx = context(remaining.max(0));
        if ice.rezzed
            && let Some(current) = ice.strength
        {
            let offset = if remaining == self.corp.credits {
                0
            } else {
                base(&ctx)? - base(&context(self.corp.credits))?
            };
            return Some(StrengthQuote {
                current: current + offset,
                encounter_delta: ice.encounter_delta,
            });
        }
        let mut current = base(&ctx)?;
        for piece in ice.hosted.iter().filter(|p| p.hosted_condition.is_some()) {
            for &m in piece.live_text().into_iter().flat_map(|d| d.modifiers) {
                current +=
                    i64::from(host_bonus(m, piece.counters.power as i16).unwrap_or_default());
            }
        }
        for source in site
            .root
            .iter()
            .chain(&site.ice)
            .filter_map(Card::rezzed_text)
            .chain(text.filter(|_| !ice.rezzed))
        {
            for &m in source.modifiers {
                current +=
                    i64::from(server_bonus(m, ice.counters.advancement > 0).unwrap_or_default());
            }
        }
        Some(StrengthQuote::with_rig(current, id, ice, Some(site), rig))
    }
}

impl StrengthQuote {
    /// A temporary encounter copy has its own identity and no protected
    /// server, counters, or host. It still sees the active Runner rig.
    pub fn encounter_copy<'a>(
        id: crate::PrintId,
        rig: impl Iterator<Item = &'a Card> + Clone,
    ) -> Option<Self> {
        let ice = Card {
            id: Some(id),
            ..Default::default()
        };
        Some(Self::with_rig(
            i64::from(id.card().strength?),
            id,
            &ice,
            None,
            rig,
        ))
    }

    fn with_rig<'a>(
        mut current: i64,
        id: crate::PrintId,
        ice: &Card,
        site: Option<&Server>,
        rig: impl Iterator<Item = &'a Card> + Clone,
    ) -> Self {
        let mut encounter_delta = 0;
        for source in rig.clone() {
            let Some(rule) = source.live_text() else {
                continue;
            };
            for &m in rule.modifiers {
                if let Some(value) = virus_bonus(m, ice.counters.virus as i16) {
                    current += i64::from(value);
                }
            }
            if rule.modify_strength.is_none() {
                continue;
            }
            let attached = |host: &Card| host.hosted.iter().any(|p| p.uid == source.uid);
            let host = attached(ice);
            if host
                && ice
                    .live_text()
                    .is_some_and(|d| d.modifiers.contains(&Modifier::SuppressHosted))
                || !host
                    && site.is_some_and(|s| s.ice.iter().any(|p| p.uid == ice.uid && attached(p)))
            {
                // The proposed face can turn off a program that was active before rez.
                continue;
            }
            let shared = source
                .virus_donor(rig.clone())
                .map_or(0, |p| p.counters.virus);
            let target = StrengthTarget {
                encountered: false,
                card: id.card(),
                host,
                hosted: false,
                protects_host_server: host || site.is_some_and(|s| s.has_installation(&source.uid)),
                viruses: (source.counters.virus + shared)
                    .try_into()
                    .unwrap_or(i16::MAX),
            };
            if let Some(change) =
                StrengthQuote::modifier(rule, target, ice.can_lower_in_encounter())
            {
                current += change.current;
                encounter_delta += change.encounter_delta;
            }
        }
        Self {
            current,
            encounter_delta,
        }
    }
}

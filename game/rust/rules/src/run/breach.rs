//! Keep the central quota separate from the root. Recompute the candidates
//! from live zones after every access. Only rolling HQ consumes randomness.
use super::*;
use trace7_cards::{Access, Modifier};
pub(crate) mod aside;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Payment {
    count: u8,
    selected: Vec<Uid>,
}

impl Payment {
    fn remaining<'a>(&'a self, grip: &'a [Piece]) -> impl Iterator<Item = Uid> + 'a {
        grip.iter()
            .map(|p| p.uid)
            .filter(|uid| !self.selected.contains(uid))
    }
}

impl Run {
    pub(crate) fn grip_progress(&self) -> Option<(u8, &[Uid])> {
        let cost = self.grip.as_ref()?;
        Some((cost.count, &cost.selected))
    }
}

pub fn access_visible(g: &Game, side: Side) -> bool {
    let Some(uid) = g.accessed_card() else {
        return false;
    };
    side == Side::Runner
        || !g.corp.deck.iter().any(|p| p.uid == uid)
        || g.piece(uid)
            .and_then(|p| definition(p.id))
            .is_some_and(|d| d.modifiers.contains(&Modifier::RevealFromRd))
}

#[derive(Default)]
pub(crate) struct Taxes {
    pub credits: i16,
    pub clicks: u8,
    pub net: u8,
    pub grip: u8,
    pub grip_sources: Vec<crate::PrintId>,
}

impl Taxes {
    fn add(&mut self, id: crate::PrintId) {
        for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
            match *m {
                Modifier::StealCreditsHere(n) => self.credits = self.credits.saturating_add(n),
                Modifier::StealClicksHere(n) => self.clicks = self.clicks.saturating_add(n),
                Modifier::StealNetHere(n) => self.net = self.net.saturating_add(n),
                Modifier::StealGripHere(n) => {
                    self.grip = self.grip.saturating_add(n);
                    self.grip_sources.push(id);
                }
                _ => {}
            }
        }
    }
}

pub struct StealQuote {
    pub(crate) taxes: Taxes,
    pub fee: i16,
    pub available: i16,
    pub clicks: u8,
    pub net: u8,
    pub trash: Option<&'static str>,
    pub missing_target: bool,
}

impl StealQuote {
    fn payable(&self, g: &Game) -> bool {
        self.fee <= self.available
            && self.clicks <= g.runner.clicks
            && usize::from(self.net) + usize::from(self.taxes.grip) <= g.runner.hand.len()
            && !self.missing_target
    }
}

impl Game {
    pub(crate) fn trash_grip(&self, p: &Piece) -> u8 {
        if !p.rezzed || self.runner_trash_blocked(p) || self.suppressed(p.uid) {
            return 0;
        }
        definition(p.id)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .find_map(|m| {
                if let Modifier::TrashGrip(n) = m {
                    Some(*n)
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }

    /// Draw without replacement and put each physical card on the bottom
    /// in sampled order. Rotate public handles on the hidden-zone transfer.
    pub(crate) fn return_random_grip(&mut self, count: u8) -> Result<()> {
        if usize::from(count) > self.runner.hand.len() {
            return Err("Insufficient grip");
        }
        for _ in 0..count {
            let i = self.random(self.runner.hand.len());
            let mut piece = self.runner.hand.remove(i);
            piece.faceup = false;
            self.rotate(&mut piece);
            self.runner.deck.push(piece);
        }
        Ok(())
    }

    /// The accessed card's actual origin determines its protections even
    /// during a single access redirected to a different central server.
    pub(crate) fn steal_taxes(&self, p: &Piece) -> Taxes {
        let mut taxes = Taxes::default();
        let Some(run) = &self.run else { return taxes };
        let site = self.servers.iter().find(|s| {
            let cards = match s.id.as_str() {
                "hq" => &self.corp.hand,
                "rd" => &self.corp.deck,
                "archives" => &self.corp.discard,
                _ => &s.root,
            };
            cards.iter().any(|q| q.uid == p.uid)
        });
        if let Some(site) = site {
            for source in &site.root {
                if source.rezzed && !self.suppressed(source.uid) {
                    taxes.add(source.id);
                }
            }
            for (server, id) in &run.lingering {
                if server == &site.id {
                    taxes.add(*id);
                }
            }
        }
        taxes
    }

    pub(crate) fn steal_clicks(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_clicks)
        }
    }

    pub(crate) fn steal_net(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_net)
        }
    }

    pub(crate) fn steal_trash(&self, p: &Piece) -> Option<&'static str> {
        if self.suppressed(p.uid) {
            return None;
        }
        Some(definition(p.id)?.steal_trash?.0)
    }

    pub(crate) fn steal_quote(&self, p: &Piece) -> StealQuote {
        let taxes = self.steal_taxes(p);
        let trash = self.steal_trash(p);
        StealQuote {
            fee: self.steal_fee_with(p, taxes.credits),
            available: available(self),
            clicks: self.steal_clicks(p).saturating_add(taxes.clicks),
            net: self.steal_net(p).saturating_add(taxes.net),
            trash,
            missing_target: trash.is_some()
                && if crate::corp_extra::selection::grip_cost(p) {
                    usize::from(taxes.net) + usize::from(taxes.grip) >= self.runner.hand.len()
                } else {
                    !crate::corp_extra::selection::has_target(self, p)
                },
            taxes,
        }
    }

    /// The same private quote drives the Runner's access hint and disabled
    /// steal action. Only quote the actual, already disclosed agenda.
    pub fn steal_shortfall(&self, print: crate::PrintId) -> Option<StealQuote> {
        if self.side != Side::Runner
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.locked || r.phase != Window::Access)
        {
            return None;
        }
        let p = self.piece(self.accessed_card()?)?;
        if p.id != print || p.id.card().kind != Kind::Agenda {
            return None;
        }
        let quote = self.steal_quote(p);
        (!quote.payable(self)).then_some(quote)
    }
}

/// The access decision closes before its consequences. Keep the Runner's
/// inspection visible while a stolen agenda's own ability is pending.
/// This never reopens the access or exposes a hidden R&D card to the Corp.
pub(crate) fn viewed_access(g: &Game, seat: Side) -> Option<&Piece> {
    if let Some(uid) = g.accessed_card() {
        return access_visible(g, seat).then(|| g.piece(uid)).flatten();
    }
    let r = g.run.as_ref()?;
    if seat != Side::Runner || r.phase != Window::Breach {
        return None;
    }
    let source = g.prompt?.source;
    if r.visited.last() != Some(&source) {
        return None;
    }
    g.runner.scored.iter().find(|p| p.uid == source && p.faceup)
}

/// Resume the same breach after an access reaction moved the card.
pub fn finish_access(g: &mut Game, uid: Uid) -> Result<()> {
    if let Some(state) = g.runner_state.aside.as_mut() {
        if state.current.take() != Some(uid) {
            return Err("Unexpected set-aside access");
        }
        return Ok(());
    }
    let run = current(g)?;
    if run.access != Some(uid) {
        return Err("Unexpected access target");
    }
    run.access = None;
    run.open(Window::Breach);
    Ok(())
}

fn additional(g: &Game, run: &Run, server: &str) -> usize {
    let mut quota = 0;
    if matches!(server, "hq" | "rd") {
        quota += usize::from(g.central_extra_access);
    }
    let first_hq = server == "hq" && !g.breached.iter().any(|s| s == "hq");
    for modifier in g
        .rig
        .iter()
        .filter(|p| p.faceup)
        .filter_map(|p| definition(p.id))
        .flat_map(|d| d.modifiers)
    {
        match *modifier {
            Modifier::FirstBreachHq(n) if first_hq => quota += usize::from(n),
            Modifier::ExtraBreach(target, n)
                if crate::runner::targets(g, target).any(|s| s == server) =>
            {
                quota += usize::from(n)
            }
            _ => {}
        }
    }
    quota += match run.spec.extra_access {
        Access::None | Access::Bottom => 0,
        Access::Extra(n) if run.success_target() => usize::from(n),
        Access::UnusedMemory(limit) if run.success_target() => {
            let free = crate::runner::max_memory(g) - crate::runner::memory(g);
            free.clamp(0, i16::from(limit)) as usize
        }
        Access::Extra(_) | Access::UnusedMemory(_) => 0,
        Access::Virus => run
            .source
            .and_then(|uid| g.piece(uid))
            .map_or(0, |p| g.viruses(p).max(0) as usize),
    };
    quota
}

/// Worst-case price of a breach, from the Runner's public information.
/// Avoid reading hidden print identities or the opponent's credit needs.
pub(crate) fn needs_access_credits(g: &Game) -> bool {
    let Some(run) = &g.run else {
        return false;
    };
    if run.locked {
        return false;
    }
    let money = available(g);
    let fee = |card: &Piece, agenda: bool| {
        if !card.rezzed && !card.faceup {
            if agenda {
                g.steal_price(5, card.advancement).max(6)
            } else {
                6
            }
        } else if card.id.card().kind == Kind::Agenda {
            if agenda { g.steal_fee(card) } else { 0 }
        } else {
            g.trash_cost(card).unwrap_or_default()
        }
    };
    let toll: i16 = g
        .server(&run.server)
        .into_iter()
        .flat_map(|s| toll::approach_offers(g, s))
        .filter_map(|(_, offer)| match offer {
            trace7_cards::ApproachOffer::Runner { credits, .. } => Some(credits),
            _ => None,
        })
        .sum();
    let replacement = run.replacement(g);
    g.servers
        .iter()
        .filter(|s| routes::root_at_risk(g, run, &s.id))
        .any(|s| {
            let root = s
                .root
                .iter()
                .filter(|p| run.access_only.is_empty() || run.access_only.contains(&p.uid))
                .map(|p| fee(p, !central(&s.id)))
                .sum::<i16>();
            let central = if !run.access_only.is_empty() {
                0
            } else if s.id == "archives" {
                g.corp
                    .discard
                    .iter()
                    .map(|p| {
                        if !p.faceup {
                            g.steal_price(5, 0)
                        } else if p.id.card().kind == Kind::Agenda {
                            g.steal_fee(p)
                        } else {
                            0
                        }
                    })
                    .sum()
            } else {
                let extra = replacement.map_or(0, |(_, extra)| usize::from(extra));
                let quota =
                    (1 + additional(g, run, &s.id) + extra).min(central_pile(g, &s.id).len());
                g.steal_price(5, 0).max(6).saturating_mul(quota as i16)
            };
            root.saturating_add(central).saturating_add(toll) > money
        })
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
    if routes::replace(g)? || crate::resource::replace(g)? {
        return Ok(());
    }
    let mut quota = 1;
    if let Some((target, extra)) = active(g)?.replacement(g) {
        current(g)?.breach_target = Some(target);
        quota += usize::from(extra);
    }
    let run = active(g)?;
    quota += additional(g, run, run.breach_server());
    let site = g
        .server(run.breach_server())
        .ok_or("Attacked server disappeared")?;
    let persistent = site
        .root
        .iter()
        .filter(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && effects(p.id, Event::RunEndedWithSteal).next().is_some()
        })
        .map(|p| p.uid)
        .collect();
    let one_other = run
        .root_modifier(g, Modifier::LimitOtherAccess)
        .map(|p| (p.uid, p.id));
    let server = run.breach_server().to_owned();
    if let Some(m) = &mut g.mission {
        m.begin_breach(g.corp.discard.len());
    }
    quota += g.begin_raid_breach(&server)?;
    g.breached.push(server);
    let observed = g
        .rig
        .iter()
        .any(|p| p.faceup && g.matches_trigger(p, Event::CleanBreach));
    let run = current(g)?;
    run.one_other = one_other;
    run.clean_breach = observed;
    run.breached_target |= run.breach_server() == run.server;
    run.remaining += quota;
    run.persistent = persistent;
    routes::begin(g)
}

fn unseen<'a>(cards: &'a [Piece], run: &'a Run) -> impl Iterator<Item = &'a Piece> {
    let only = run
        .one_other
        .filter(|&(uid, _)| run.visited.iter().any(|&seen| seen != uid));
    cards.iter().filter(move |p| {
        only.is_none_or(|(uid, _)| p.uid == uid)
            && !run.visited.contains(&p.uid)
            && (run.access_only.is_empty() || run.access_only.contains(&p.uid))
    })
}

fn central_pile<'a>(g: &'a Game, server: &str) -> &'a [Piece] {
    match server {
        "hq" => &g.corp.hand,
        "rd" => &g.corp.deck,
        _ => &[],
    }
}

fn complete(g: &mut Game) -> Result<()> {
    if std::mem::take(&mut current(g)?.clean_breach) {
        g.queue.push(crate::effects::Task::FinishBreach);
        return crate::runner::notify(g, Event::CleanBreach);
    }
    finish(g)
}

pub(super) fn next(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if r.single_access {
        return finish(g);
    }
    if r.breaks.no_access || r.access_limit.is_some_and(|max| r.index >= max) {
        return complete(g);
    }
    let mut choices = Vec::new();
    if let Some(site) = g.server(r.breach_server()) {
        choices.extend(unseen(&site.root, r).map(|p| Choice::Root(p.uid)));
    }
    let mut deferred = 0;
    if r.breach_server() == "archives" {
        // Smart timing resolves plain public discards together at the end
        // of the breach. Re-evaluate after each interactive access. Do not
        // inspect a new facedown discard before the Runner chooses it.
        let manual = r.one_other.is_some()
            || r.access_limit.is_some()
            || g.manual_windows[Side::Runner as usize];
        for p in unseen(&g.corp.discard, r) {
            if manual
                || !p.faceup
                || p.id.card().kind == Kind::Agenda
                || effects(p.id, Event::Accessed).next().is_some()
            {
                choices.push(Choice::Archives(p.uid));
            } else {
                deferred += 1;
            }
        }
    }
    let hidden = unseen(central_pile(g, r.breach_server()), r)
        .take(r.remaining)
        .count();
    let total = r.index + choices.len() + hidden;
    if hidden > 0 {
        choices.push(Choice::Central);
    }
    let run = current(g)?;
    run.total = total;
    match choices.as_slice() {
        [] => {
            // These are accesses, but they never contribute to the count
            // shown while the Runner is choosing an interactive target.
            run.index += deferred;
            complete(g)
        }
        &[one] => access(g, one),
        _ => {
            run.open(Window::SelectAccess);
            run.choices = choices;
            Ok(())
        }
    }
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    use Action::Encounter;
    if r.phase == Window::SelectAccess {
        out.extend(r.choices.iter().copied().map(Encounter));
        return;
    }
    if let Some(cost) = &r.grip {
        out.extend(cost.remaining(&g.runner.hand).map(Action::Select));
        return;
    }
    card_options(g, out);
}

fn card_options(g: &Game, out: &mut Vec<Action>) {
    use Action::Encounter;
    let Some(p) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
        return;
    };
    let c = p.id.card();
    let discard = g.corp.discard.iter().any(|q| q.uid == p.uid);
    let blocked = g.runner_trash_blocked(p);
    let grip = usize::from(g.trash_grip(p));
    if blocked {
        out.push(Encounter(Choice::Leave));
    } else if c.kind == Kind::Agenda {
        let quote = g.steal_quote(p);
        if quote.payable(g) {
            out.push(Encounter(Choice::Steal));
        }
        if quote.fee > 0
            || quote.clicks > 0
            || quote.net > 0
            || quote.taxes.grip > 0
            || quote.trash.is_some()
        {
            out.push(Encounter(Choice::Leave));
        }
    } else {
        out.push(Encounter(Choice::Leave));
        if let Some(cost) = g.trash_cost(p)
            && cost <= crate::pay::trash(g)
            && grip <= g.runner.hand.len()
            && !discard
        {
            out.push(Encounter(Choice::Trash(cost)));
        }
    }
    if !discard {
        for tool in g
            .rig
            .iter()
            .filter(|p| p.faceup && p.used != Some(g.serial))
        {
            let Some(d) = definition(tool.id) else {
                continue;
            };
            for modifier in d.modifiers {
                if let Modifier::TrashToAccessTrashDraw(count) = *modifier
                    && !blocked
                    && grip <= g.runner.hand.len()
                    && c.kind != Kind::Agenda
                {
                    out.push(Encounter(Choice::TrashToDraw {
                        uid: tool.uid,
                        count,
                    }));
                }
                if *modifier == Modifier::AccessTrashWithVirus
                    && !blocked
                    && grip <= g.runner.hand.len()
                    && g.viruses(tool) > 0
                {
                    out.push(Encounter(Choice::TrashWithVirus(tool.uid)));
                }
                if let Modifier::AccessTrashWithGrip(count) = *modifier
                    && !blocked
                    && g.runner.hand.len() >= usize::from(count) + grip
                {
                    out.push(Encounter(Choice::TrashWithGrip {
                        uid: tool.uid,
                        count,
                    }));
                }
            }
        }
    }
}

pub(super) fn apply(g: &mut Game, choice: Choice) -> Result<()> {
    if g.run
        .as_ref()
        .is_some_and(|r| r.phase == Window::SelectAccess)
    {
        return access(g, choice);
    }
    let uid = g.accessed_card().ok_or("Missing access")?;
    if matches!(
        choice,
        Choice::Trash(_)
            | Choice::TrashWithVirus(_)
            | Choice::TrashWithGrip { .. }
            | Choice::TrashToDraw { .. }
    ) {
        let grip = g.trash_grip(g.piece(uid).ok_or("Missing trash target")?);
        g.return_random_grip(grip)?;
    }
    if let Choice::TrashWithVirus(source) = choice {
        use crate::runner::virus::{Then, spend};
        g.piece_mut(source).ok_or("Missing access ability")?.used = Some(g.serial);
        return spend(g, source, 1, Then::TrashAccess(uid));
    }
    if let Choice::TrashWithGrip { uid, count } = choice {
        let payment = Payment {
            count,
            selected: Vec::new(),
        };
        g.piece_mut(uid).ok_or("Missing access ability")?.used = Some(g.serial);
        if let Some(state) = g.runner_state.aside.as_mut() {
            state.grip = Some(payment);
            return g.ask(
                Side::Runner,
                Side::Runner,
                uid,
                Effect::Aside(trace7_cards::selection::Aside::Grip),
            );
        }
        let run = current(g)?;
        run.open(Window::GripCost);
        run.focus = Some(uid);
        run.grip = Some(payment);
        return Ok(());
    }
    if choice == Choice::Steal {
        let p = g.piece(uid).ok_or("Missing agenda")?;
        let taxes = g.steal_taxes(p);
        let fee = g.steal_fee_with(p, taxes.credits);
        if taxes.clicks > 0 {
            g.spend(Side::Runner, taxes.clicks)?;
        }
        g.return_random_grip(taxes.grip)?;
        payment(g, fee)?;
        if taxes.net > 0 {
            // This is a separate damage event from a printed cost. Its
            // reactions resolve before paying any cost on the agenda.
            g.queue.push(crate::effects::Task::PayPrintedSteal(uid));
            return g.damage_cost(usize::from(taxes.net), trace7_cards::behavior::Damage::Net);
        }
        return pay_printed(g, uid);
    }
    finish_access(g, uid)?;
    match choice {
        Choice::TrashToDraw { uid: source, count } => {
            g.trash_as_cost(source)?;
            g.effects(Side::Runner, source, &[Effect::Draw(count)])?;
            trash(g, uid)
        }
        Choice::Leave => Ok(()),
        Choice::Trash(cost) => {
            crate::pay::trash_pay(g, cost)?;
            trash(g, uid)
        }
        _ => Err("Invalid access action"),
    }
}

pub(crate) fn pay_printed(g: &mut Game, uid: Uid) -> Result<()> {
    let p = g.piece(uid).ok_or("Missing agenda")?;
    let clicks = g.steal_clicks(p);
    let net = g.steal_net(p);
    let trash = g.steal_trash(p);
    if clicks > 0 {
        g.spend(Side::Runner, clicks)?;
    }
    if trash.is_some() {
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.ask(
            Side::Runner,
            Side::Corp,
            uid,
            Effect::Corp(trace7_cards::CorpEffect::SelectCards(
                trace7_cards::Selection::PayTrash,
            )),
        );
    }
    if net > 0 {
        // The unpreventable cost can still trigger a damage reaction.
        // Keep the card under access until those choices resolve.
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.damage_cost(usize::from(net), trace7_cards::behavior::Damage::Net);
    }
    complete_steal(g, uid)
}

pub(crate) fn complete_steal(g: &mut Game, uid: Uid) -> Result<()> {
    finish_access(g, uid)?;
    if let Some(run) = &mut g.run {
        run.stolen = true;
        run.clean_breach = false;
    }
    g.steal(uid)
}

pub(super) fn select(g: &mut Game, uid: Uid) -> Result<()> {
    let payment = if let Some(state) = &mut g.runner_state.aside {
        &mut state.grip
    } else {
        &mut g.run.as_mut().ok_or("Missing access")?.grip
    };
    let cost = payment.as_mut().ok_or("Missing grip cost")?;
    cost.selected.push(uid);
    // The first loss always needs confirmation. After it, only a lone
    // forced final card can be selected automatically under Smart timing.
    if !g.manual_windows[Side::Runner as usize]
        && cost.selected.len() + 1 == usize::from(cost.count)
        && g.runner.hand.len() == usize::from(cost.count)
    {
        let last = cost
            .remaining(&g.runner.hand)
            .next()
            .ok_or("Missing grip card")?;
        cost.selected.push(last);
    }
    if cost.selected.len() != usize::from(cost.count) {
        return Ok(());
    }
    let paid = payment.take().ok_or("Missing grip cost")?;
    let uid = g.accessed_card().ok_or("Missing access")?;
    finish_access(g, uid)?;
    for card in paid.selected {
        g.trash(card)?;
    }
    // Under a prohibition the Runner may still pay the cost.
    if g.piece(uid).is_some_and(|p| !g.runner_trash_blocked(p)) {
        trash(g, uid)?;
    }
    Ok(())
}

pub(crate) fn trash_with_virus(g: &mut Game, uid: Uid) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        return Err("Access ended before paying the virus counter");
    }
    finish_access(g, uid)?;
    trash(g, uid)
}

fn trash(g: &mut Game, uid: Uid) -> Result<()> {
    // Only the Runner trashing the revealed, active upgrade during
    // access can leave a lasting rule. Keep the original server.
    if let Some(p) = g.piece(uid)
        && p.rezzed
        && !g.suppressed(uid)
        && let Some(site) = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|q| q.uid == uid))
        && let Some(d) = definition(p.id)
        && (d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::StealClicksHere(_)
                    | Modifier::StealCreditsHere(_)
                    | Modifier::StealNetHere(_)
                    | Modifier::StealGripHere(_)
            )
        }) || effects(p.id, Event::RunEndedWithSteal).next().is_some())
    {
        let entry = (site.id.clone(), p.id);
        current(g)?.lingering.push(entry);
    }
    if let Some(run) = &mut g.run {
        run.clean_breach = false;
    }
    g.mission_collect(uid);
    g.trash_accessed(uid)?;
    crate::runner::notify_on(g, Event::AccessTrash, Some(uid))?;
    let p = &mut g.runner.identity;
    if p.used != Some(g.serial) && effects(p.id, Event::FirstAccessTrash).next().is_some() {
        p.used = Some(g.serial);
        let source = p.uid;
        g.trigger(source, Event::FirstAccessTrash)?;
    }
    Ok(())
}

pub(super) fn access(g: &mut Game, choice: Choice) -> Result<()> {
    let r = active(g)?;
    let uid = match choice {
        Choice::Root(uid) | Choice::Archives(uid) => uid,
        Choice::Central => {
            let index = if r.breach_server() == "hq" {
                let count = unseen(&g.corp.hand, r).count();
                if count == 0 {
                    return Err("Empty HQ");
                }
                g.random(count)
            } else if r.spec.extra_access == Access::Bottom && r.breach_server() == "rd" {
                unseen(&g.corp.deck, r)
                    .count()
                    .checked_sub(1)
                    .ok_or("Empty R&D")?
            } else {
                0
            };
            let r = active(g)?;
            let uid = unseen(central_pile(g, r.breach_server()), r)
                .nth(index)
                .ok_or("Missing central access")?
                .uid;
            let r = current(g)?;
            r.remaining = r
                .remaining
                .checked_sub(1)
                .ok_or("No remaining central access")?;
            if r.breach_server() == "hq" {
                r.seen_hq.push(uid);
            }
            uid
        }
        _ => return Err("Invalid access slot"),
    };
    let run = current(g)?;
    run.open(Window::Access);
    run.access = Some(uid);
    run.index += 1;
    run.visited.push(uid);
    g.raid_access(uid);
    g.trigger(uid, Event::Accessed)?;
    // Accessing a root of Archives still counts as an installed access.
    if !matches!(choice, Choice::Archives(_)) {
        g.trigger(uid, Event::AccessedOutsideArchives)?;
    }
    if let Choice::Root(_) = choice {
        g.piece_mut(uid).ok_or("Missing root")?.runner_seen = true;
        g.trigger(uid, Event::AccessedInstalled)?;
        if g.piece(uid)
            .is_some_and(|p| p.faceup && p.id.card().kind == Kind::Agenda)
        {
            g.trigger(g.corp.identity.uid, Event::FaceupAgendaAccessed)?;
        }
    }
    Ok(())
}

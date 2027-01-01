//! Name a decision by the instruction that currently owns the answer.
//! The address separately carries the turn, window, visible focus, ice and
//! occurrence. Individual responses bind amounts and operands independently.
use crate::{Game, Phase, pay::FundingKind, resolution::Answer, run::Window, runner::Pending};
use trace7_cards::{
    CorpEffect, Effect, RunnerEffect, Selection,
    selection::{Instead, RunnerPile as Pile, StackChoice, ToGrip as Grip},
};
mod tag;
use tag::tag;

type Role = (&'static str, &'static str);

// Some saved instructions advance in place. A bound first pick changes
// which question is being answered. The identity of that pick is private.
fn pair<T>(first: Option<T>) -> &'static str {
    if first.is_some() { "second" } else { "first" }
}

fn selection(s: Selection) -> Option<Role> {
    use Selection::*;
    Some(match s {
        PreserveAdvancement { target: None, .. } => ("preserveAdvancement", "target"),
        PreserveAdvancement { .. } => ("preserveAdvancement", "amount"),
        Transfer { from: None, .. } => ("transfer", "source"),
        Transfer { to: None, .. } => ("transfer", "destination"),
        Transfer { .. } => ("transfer", "amount"),
        OfferRun(None) => ("offerRun", "server"),
        OfferRun(Some(_)) => ("offerRun", "confirm"),
        SwapRoot(first) => ("swapRoot", pair(first)),
        SwapScored(first) => ("swapScored", pair(first)),
        SwapWithRd { chosen, .. } => ("swapWithRd", pair(chosen)),
        ExchangeIce(first) => ("exchangeIce", pair(first)),
        TrashKinds { kind, .. } => ("trashKinds", tag(&kind)?),
        _ => ("selection", tag(&s)?),
    })
}

fn replacement(rule: Instead) -> Option<Role> {
    use Instead::*;
    Some(match rule {
        PlaceHq { card: None, .. } => ("placeHq", "card"),
        PlaceHq { .. } => ("placeHq", "position"),
        RemoveAdvancement { target: None, .. } => ("removeAdvancement", "target"),
        RemoveAdvancement { .. } => ("removeAdvancement", "amount"),
        SwapPairs(first) => ("swapPairs", pair(first)),
        Execute(i) => ("breachInstruction", tag(&i)?),
        _ => ("breach", tag(&rule)?),
    })
}

fn instruction(effect: Effect) -> Option<Role> {
    use Effect::*;
    Some(match effect {
        Corp(e) => match e {
            CorpEffect::SelectCards(s) => return selection(s),
            CorpEffect::Partition(None) => ("partition", "divide"),
            CorpEffect::Partition(Some(_)) => ("partition", "choose"),
            CorpEffect::MoveAdvancement(None) => ("moveAdvancement", "source"),
            CorpEffect::MoveAdvancement(Some(_)) => ("moveAdvancement", "destination"),
            CorpEffect::SwapIce(first) => ("swapIce", pair(first)),
            CorpEffect::OfferExposure { prevent: true, .. } => ("exposure", "prevent"),
            CorpEffect::OfferExposure { .. } => ("exposure", "expose"),
            CorpEffect::Orders(o) => ("orders", tag(&o)?),
            CorpEffect::Batch(b) => ("batch", tag(&b)?),
            CorpEffect::Build(b) => ("build", tag(&b)?),
            CorpEffect::SpendDividend(d) => ("spendDividend", tag(&d)?),
            CorpEffect::ResolveDividend(d) => ("resolveDividend", tag(&d)?),
            CorpEffect::ToHq(s) => ("search", tag(&s)?),
            _ => ("corp", tag(&e)?),
        },
        Forfeit(f) => ("forfeit", tag(&f)?),
        Predict(p) => ("prediction", tag(&p)?),
        OnPass { offer, .. } => ("onPass", tag(&offer)?),
        ChooseTags(t) => ("tags", tag(&t)?),
        Trace(b) => ("trace", pair(b.corp.or(b.runner))),
        Psi(first) => ("psi", pair(first)),
        Wager(None) => ("wager", "bid"),
        Wager(Some(_)) => ("wager", "guess"),
        OfferBothDraw(first) => ("bothDraw", pair(first)),
        OfferResourceSearch(None) => ("resourceSearch", "subtype"),
        OfferResourceSearch(Some(_)) => ("resourceSearch", "confirm"),
        Runner(RunnerEffect::Response(r)) => ("response", tag(&r)?),
        Runner(RunnerEffect::SearchStack(s)) => ("searchStack", tag(&s)?),
        Runner(r) => ("runner", tag(&r)?),
        RunnerPile(Pile::Storage(s)) => ("storage", tag(&s)?),
        RunnerPile(Pile::MoveCards { movement, .. }) => ("move", tag(&movement)?),
        RunnerPile(p) => ("pile", tag(&p)?),
        OfferReplacement(r) => ("offerReplacement", tag(&r)?),
        ReplaceBreach(r) => return replacement(r),
        RunInstruction(i) => ("run", tag(&i)?),
        ToGrip(Grip::Heap { first_virus }) => ("heap", pair(first_virus)),
        ToGrip(g) => ("grip", tag(&g)?),
        Inspect(i) => ("inspect", tag(&i)?),
        SiftRd { step, .. } => ("sift", tag(&step)?),
        Aside(a) => ("aside", tag(&a)?),
        Interrupt(i) => ("interrupt", tag(&i)?),
        IcePick(i) => ("ice", tag(&i)?),
        Resolve(e) => ("trigger", tag(&e)?),
        Order(e) => ("order", tag(&e)?),
        _ => ("effect", tag(&effect)?),
    })
}

fn pending(p: &Pending) -> Option<Role> {
    use Pending::*;
    Some(match p {
        Resource(r) => ("resource", tag(&r.question)?),
        Temporary { prompt, .. } => ("temporary", tag(prompt)?),
        Stack {
            search: StackChoice::MillCopies(_),
            ..
        } => ("stack", "MillCopies"),
        Stack {
            search,
            offer: true,
            ..
        } => ("stackOffer", tag(search)?),
        Stack { search, .. } => ("stack", tag(search)?),
        Protection(offer) => ("protection", tag(&offer.step)?),
        PaintIce { ice: None, .. } => ("paintIce", "target"),
        PaintIce { .. } => ("paintIce", "subtype"),
        HostFromPile { area: None, .. } => ("hostFromPile", "area"),
        HostFromPile { .. } => ("hostFromPile", "program"),
        Swap { first, .. } => ("swap", pair(*first)),
        InstallFromHeap { offer, .. } => ("installFromHeap", tag(offer)?),
        InstallHeld { grant, .. } => ("installHeld", tag(grant)?),
        PlaceVirus { kind, .. } => ("placeVirus", tag(kind)?),
        DiscountCost(payment) if payment.is_virus() => ("discount", "virus"),
        DiscountCost(_) => ("discount", "source"),
        InterfaceCost(payment) => ("interface", tag(&payment.terms.cost)?),
        _ => ("pending", tag(p)?),
    })
}

impl Game {
    /// Called only for an acting seat's choice. No caption, candidate
    /// list, private operand, or implementation-dependent debug string.
    pub fn puzzle_question(&self) -> Option<(&'static str, &'static str)> {
        Some(match self.answer_owner() {
            Some(Answer::Funding) => (
                "payment",
                match self.funding.as_ref()?.kind() {
                    FundingKind::Ability => "ability",
                    FundingKind::Advance => "advance",
                    FundingKind::Install => "install",
                    FundingKind::Ordinary => "ordinary",
                    FundingKind::Play => "play",
                    FundingKind::RemoveTag => "removeTag",
                    FundingKind::Rez => "rez",
                    FundingKind::Steal => "steal",
                    FundingKind::Stealth => "stealth",
                    FundingKind::Trace => "trace",
                    FundingKind::Trash => "trash",
                },
            ),
            Some(Answer::Prevention) => {
                let hit = self.prevention.as_ref()?;
                use crate::prevention::Inspection;
                if let Some(stage @ (Inspection::Offer | Inspection::Choose)) = hit.inspection {
                    ("inspection", tag(&stage)?)
                } else if hit.selection.is_some() {
                    ("prevention", "select")
                } else if hit.choosing_trash {
                    ("prevention", "trash")
                } else if hit.selected.is_none() {
                    ("preventionSource", tag(&hit.kind)?)
                } else {
                    ("prevention", tag(&hit.kind)?)
                }
            }
            Some(Answer::Prompt) => return instruction(self.prompt?.effect),
            Some(Answer::Runner) => return pending(self.runner_pending.as_ref()?),
            Some(Answer::Replacement) => ("install", "replacement"),
            Some(Answer::Raid) => ("raid", "payout"),
            Some(Answer::Entry) => ("entry", tag(&self.run.as_ref()?.phase)?),
            Some(Answer::Break) => ("encounter", "break"),
            None => match self.phase {
                Phase::Discard => ("turn", "discard"),
                Phase::Run => match self.run.as_ref()?.phase {
                    Window::Pick(p) => ("ice", tag(&p)?),
                    window => ("window", tag(&window)?),
                },
                Phase::Start | Phase::End => {
                    let q = self.start_question()?;
                    match q.key {
                        trace7_cards::TurnQuestion::Instruction(e) => return instruction(e),
                        other => ("preview", tag(&other)?),
                    }
                }
                _ => return None,
            },
        })
    }
}

#[test]
fn advancing_an_instruction_changes_the_question_without_naming_the_answer() {
    use trace7_cards::selection::StorageStep;
    let select = |s| instruction(Effect::Corp(CorpEffect::SelectCards(s))).unwrap();
    let transfer = |from, to| select(Selection::Transfer { from, to });
    assert_eq!(transfer(None, None), ("transfer", "source"));
    assert_eq!(transfer(Some(3), None), ("transfer", "destination"));
    assert_eq!(transfer(Some(3), Some(9)), ("transfer", "amount"));
    assert_eq!(transfer(Some(6), Some(11)), transfer(Some(3), Some(9)));
    let store = |s| instruction(Effect::RunnerPile(Pile::Storage(s))).unwrap();
    assert_eq!(store(StorageStep::Host), ("storage", "Host"));
    assert_eq!(store(StorageStep::SpendPower), ("storage", "SpendPower"));
    let search = |offer| {
        pending(&Pending::Stack {
            source: 1,
            search: StackChoice::Take,
            offer,
        })
        .unwrap()
    };
    assert_eq!(search(true), ("stackOffer", "Take"));
    assert_eq!(search(false), ("stack", "Take"));
    let paint = |ice| pending(&Pending::PaintIce { source: 2, ice }).unwrap();
    assert_eq!(paint(None), ("paintIce", "target"));
    assert_eq!(paint(Some(3)), ("paintIce", "subtype"));
    let wager = |amount| instruction(Effect::Wager(amount)).unwrap();
    assert_eq!(wager(None), ("wager", "bid"));
    assert_eq!(wager(Some(0)), ("wager", "guess"));
    assert_eq!(wager(Some(0)), wager(Some(7)));
}

import { psiStep, traceStep } from '../../nativeCards.ts'
import { traceRule, traceSuccess, type TraceOrigin, type TraceResult, type TraceSource } from '../../trace.ts'
export { traceRule, type TraceOrigin } from '../../trace.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { isTagged } from '../../requirements.ts'
import { pickGroup } from './selection.ts'
import { modePlan, targetPlan } from './selectionPlan.ts'
import { addCounters } from './counters.ts'
import { drawCards } from './abilityRules.ts'
import { gainCredits, termsOffer } from '../../actionTerms.ts'
import { affordableSite } from '../../installPlan.ts'
import { repeatedQuestion } from '../../publicQuestion.ts'
import type { Activity } from '../../effects.ts'
import type { Interruption } from '../../interruption.ts'
import { bidPaymentEvent } from '../../payments.ts'
import { reply, ask, domainQuestion, mechanic, offer, publish } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardAlias, english, joinMessages, catalogKey, labeled, msg, named, type Message } from '../../messages.ts'
import { canAdvance, def, printed, reverseIdentity } from '../../pieces.ts'
import { centralIds as central, other } from '../../state.ts'
import type { Side } from '../../../types.ts'
import { amounts, choiceValue, choosePrints, orderAs, promptFields, registry } from '../../api.ts'
import type { CardContext, CardModes, Decision, Definition, Effect, Flow, Game, Option, PickDetails, Piece, Site } from '../../api.ts'

export const C = 'corp'

export const R = 'runner'

export { central }

export const centralSite = (s: Site) => central.includes(s.id)

export const remote = (s: Site) => !centralSite(s)

export const iced = (s: Site) => s.ice.length > 0

export const site = (g: Game) => g.servers.find((s) => s.id === g.run?.server)

export const advanceable = canAdvance

export const counter = (p: Piece, n: number, key: string) => {
  p.counters[key] = (p.counters[key] || 0) + n
}

export const remove = (g: Game, p: Piece) => {
  g.removeFromGame(p, L.line(p.owner, 'other', L.text('{card} leaves the game', { card: L.card(p) })))
}

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const needAllCentrals = (g: Game) => central.every(id => g.flags['success:' + id])
  ? undefined : msg('Requires a successful run on each central server this turn.')
export const needFirstAction = (g: Game) => g.flags.spentBeforeActions ? msg('Play only as your first [click].')
  : g.flags.acted ? msg('Play only if you have not finished an action yet this turn.') : undefined
export const needLastSuccess = (g: Game) => g.flags.lastSuccess ? undefined : msg('Play only if the Runner made a successful run during their last turn.')
export const needLastSteal = (g: Game) => g.flags.lastSteal ? undefined : msg('Play only if the Runner stole an agenda during their last turn.')
export const needThreat = (g: Game, n: number) => threat(g) >= n ? undefined : msg('Requires Threat {0}.', n)

export const hasTag = (g: Game) => isTagged(g)
export const needTag = (g: Game) => hasTag(g) ? undefined : msg('The Runner must be tagged.')
export { needUntagged } from '../../requirements.ts'

export const defended = (g: Game) => g.servers.filter((s) => remote(s) && iced(s) && s.root.length).length

export const types = ['event', 'hardware', 'program', 'resource'] as const

export const hwProg = (p: Piece) => ['program', 'hardware'].includes(printed(p)?.type ?? '')

export const prog = (p: Piece) => p.card.type === 'program'

export const agenda = (p: Piece) => p.card.type === 'agenda'

const root = (p: Piece) => ['asset', 'upgrade', 'agenda'].includes(p.card.type)

export const ice = (p: Piece) => p.card.type === 'ice'

export function reveal(g: Game, list: Piece[]) {
  if (list.length) g.revealCards(g.active, list)
}

export function sample(g: Game, pieces: Piece[], n: number) {
  const list = [...pieces],
    out: Piece[] = []
  while (out.length < n && list.length) out.push(list.splice(g.random(list.length), 1)[0])
  return out
}

type RDOrder = { g: Game; top: Piece[]; source?: Piece; trashed?: string; added?: string }
type Arrangement = RDOrder & { order: Piece[] }
type ArrangementRule = {
  inPlace?: boolean
  includeLast?: boolean
  hint?: (data: RDOrder) => Message | undefined
  steps?: (data: RDOrder) => PickDetails['steps']
}

export function cultivateSteps(count: number, trashed?: string, added?: string) {
  const step = (zoneMessage: Message, taskMessage: Message, id?: string) => ({
    zone: english(zoneMessage), zoneMessage, task: english(taskMessage), taskMessage, id,
  })
  return [
    step(msg('Archives'), msg('Trash {0}', 1), trashed),
    step(msg('HQ'), msg('Add 1'), added),
    step(msg('R&D'), msg('Order {0}', count - 2)),
  ].slice(0, count)
}

// Order and revealed cards are facts. The printed ability determines how
// they are presented, when the ordering ends and when to move the cards.
export function defineRDOrder(
  card: string,
  side: Side, rule: ArrangementRule = {},
) {
  const selectPosition = ask<Arrangement, Piece | Piece[], Piece[]>({ card, choose: 'arrange-rd' },
    (data) => {
      const { g, top, source, order } = data
      const { remaining, ordered, complete } = targetPlan(top, order, { kind: 'arrange', includeLast: !!rule.includeLast })
      const prompt = order.length ? msg('Which card goes in position {0}?', order.length + 1) : msg('Which card goes on top of R&D?')
      const details = {
        group: pickGroup(data, 'Apply order'),
        hint: rule.hint?.(data),
        steps: rule.steps?.(data),
        fromTop: rule.inPlace ? ordered : top,
        progress: { picked: side === C ? order.map(p => p.uid) : [], limit: top.length, orderedPrints: order.map(p => p.id) },
      }
      // Keep copy handles private when the Runner arranges the Corp's deck.
      const next = side === C
        ? g.pick(side, prompt, remaining, false, source, { ...details, purpose: 'order' })
        : choosePrints(side, prompt, remaining, source, undefined, details)
      const piece = (choice: number | Piece | undefined) => typeof choice === 'number' ? remaining[choice] : choice!
      return offer<Piece | Piece[]>(next.open, (i, d) => piece(next.take(i, d)), () => {
        // begin runs only on entry. Reopening a saved menu must never
        // splice the pile again or disclose its private order.
        if (rule.inPlace && order.length) g.corp.deck.splice(0, top.length, ...ordered)
        if (complete) return { value: ordered }
        const automatic = next.begin?.()
        if (automatic) return { value: piece(automatic.value) }
      })
    },
    function* (data, choice): Flow<Piece[]> {
      if (Array.isArray(choice)) {
        publish({ kind: 'ordered', cards: choice })
        return choice
      }
      data.order.push(choice)
      return yield* selectPosition(data)
    })

  return (data: RDOrder) => selectPosition({ ...data, order: [] })
}

export { amounts }

// A copied ability uses the original print's rules but the current source
// for attribution. Most abilities need only the source.
type Source = { g: Game; p: Piece; copiedFrom?: string }
type PsiBid = 0 | 1 | 2
type Psi = { g: Game; p?: Piece; copiedFrom?: string; corp?: PsiBid }
type PsiPayment = Source & { corp: PsiBid; runner: PsiBid; payer: Side; revealed?: true }

// During a split payment the contest supplies all the funding terms.
// Only the actual allocations belong to the open choice.
export function bidFunding(parent?: Activity) {
  if (!parent || !('mechanic' in parent.owner)) return
  const purpose = parent.owner.mechanic
  if (purpose === 'psi') {
    const bids = parent.state as PsiPayment
    return { purpose, side: bids.payer, amount: bids[bids.payer] } as const
  }
  if (purpose === 'trace') {
    const bids = parent.state as ActiveTrace
    if ('base' in bids) {
      const { paid } = traceStep(bids)
      if (paid) return { purpose, side: paid, amount: bids[paid]! } as const
    }
  }
}

// An allocation still owes the bid. A reaction means the debit has
// happened, even when both players committed exactly the same amount.
function payingBid(child: Interruption) {
  const terms = bidFunding(child.parent)
  if (!terms || !(terms.amount > 0)) throw Error('Invalid committed bid')
  if (child.funding) {
    if (!child.pays(terms.side, undefined, terms.amount, terms.purpose)) throw Error('Invalid bid funding')
  } else if (child.event !== bidPaymentEvent(terms.purpose, terms.side)) throw Error('Invalid payment reaction')
  return true
}

export function psiRule(print: string) {
  const rule = registry[print]?.psi
  if (!rule?.resolve) throw Error('Missing printed psi game')
  return rule
}

export function psi(id: string): Effect {
  return function* (g, p) {
    return yield* askPsi({ g, p: p === g.effectSource ? undefined : p, copiedFrom: p.id !== id ? id : undefined })
  }
}

// An off-source effect must identify its card. The active ability
// already owns the source for an ordinary contest.
function psiSource({ g, p }: Psi) {
  const card = p ?? g.effectSource
  if (!card) throw Error('Missing psi source')
  return card
}

// Bids, results and their payment receipts are public. A central
// access reveals the design, never a handle that tracks the hidden copy.
function contestSource(p: Piece) {
  return { id: p.id, uid: p.zone === 'deck' || p.zone === 'hand' ? 'access' : p.uid }
}

function psiOffer(data: Psi) {
  const { g } = data
  const available = { corp: g.money(C), runner: g.money(R) }
  const step = psiStep(data, available, !!g.mod('noSecretTwo'), psiSource(data).card.type === 'operation')
  if (step.kind !== 'bid') throw Error('Invalid psi commitments')
  return { ...step, available }
}

const onPsiBid = reply((data: Psi, option: Option) => commitPsi(data, Number(option[choiceValue])))
const psiBid = domainQuestion({ choose: 'bid', contest: 'psi' }, (data: Psi) => {
  const { g, copiedFrom } = data, p = psiSource(data)
  const stakes = psiRule(copiedFrom ?? p.id)
  // The first bid is sealed. Neither player has paid yet. Use the
  // same public credit sources and restrictions as the legal menu.
  const { side, limit, max, available } = psiOffer(data)
  const psiBid = { ...contestSource(p), match: english(stakes.match), differ: english(stakes.differ),
    available, ...(limit < 2 && { limit }), ...(g.flags.freezePool && { poolLocked: true as const }),
    ...(copiedFrom && { copiedFrom }),
    matchMessage: stakes.match, differMessage: stakes.differ }
  const prompt = msg('Psi game · Matching bids · {0} · Different bids · {1}', stakes.match, stakes.differ)
  // Keep the original source and amount identities in saved choices.
  const agenda = p.card.type === 'agenda'
  const focus = agenda || p.card.type === 'ice' ? p : undefined
  const choices = amounts(max, '₡')
  return g.choiceMenu(side, prompt, agenda ? choices.map(c => ({ ...c, value: c.mode })) : choices,
    focus, 'psiBid', { psiBid })
}, onPsiBid)

function* askPsi(data: Psi): Flow {
  if (psiSource(data).card.type === 'operation' && psiOffer(data).automatic) return yield* commitPsi(data, 0)
  return yield* psiBid(data)
}

// A nested game owns its own bids. Neither credit pool changes until
// both sides commit, and the first (possibly zero) bid stays private.
function* commitPsi(data: Psi, bid: number): Flow {
  if (bid !== 0 && bid !== 1 && bid !== 2) throw Error('Invalid psi bid')
  const { g, copiedFrom, corp } = data
  if (corp === undefined) return yield* askPsi({ ...data, corp: bid })
  // Both seats bid in the same game, even if a bid was forced. Count
  // it once before either payment can suspend or trigger another game.
  g.flags.psiGames = (g.flags.psiGames ?? 0) + 1
  g.disclose()
  const step = psiStep({ corp, runner: bid })
  if (step.kind !== 'pay') throw Error('Invalid psi commitments')
  return yield* psiGame.resolve({ g, p: psiSource(data), copiedFrom, corp, runner: bid, payer: step.side },
    g.fund(step.side, step.amount, { purpose: 'psi' }))
}

const psiGame = mechanic('psi', function* (data: PsiPayment): Flow {
  const { g, p, copiedFrom, corp, runner } = data
  const step = psiStep(data)
  if (step.kind === 'bid') throw Error('Missing psi commitments')
  if (step.kind === 'pay') return yield* psiGame.resolve({ ...data, payer: step.side },
    g.fund(step.side, step.amount, { purpose: 'psi' }))
  const rule = psiRule(copiedFrom ?? p.id)
  if (step.kind === 'resolve') return yield* rule.resolve({ g, p }, step.different)
  const effectMessage = step.different ? rule.differ : rule.match
  g.report(
    { kind: 'psi', ...contestSource(p), corp, runner, effect: english(effectMessage), effectMessage },
    L.source(p, L.msg(step.different ? 'Psi bids differ' : 'Psi bids match'),
      L.text('Corp {credits} / Runner {credits2}', { credits: L.credits(corp), credits2: L.credits(runner) })),
  )
  for (const payer of g.activeCards(C)) {
    const income = registry[payer.id].psiIncome
    if (income) g.gain(C, income, payer)
  }
  if (g.observes('secretBid', p)) {
    g.flags.secretCorp = corp
    g.flags.secretRunner = runner
    return yield* psiGame.resolve({ ...data, revealed: true }, g.emit('secretBid', p))
  }
  return yield* rule.resolve({ g, p }, step.different)
}, (child, { p, copiedFrom, revealed }) => {
  psiRule(copiedFrom ?? p.id)
  return revealed ? child.event === 'secretBid' : payingBid(child)
})

// The matched copy may have left the heap or Archives during an earlier reaction.
export const canInstallFromDiscard = ({ g, p }: CardContext) => p.zone === 'discard' && g.canInstall(p)

// canInstall alone only requires one affordable destination, which can be a
// different server from the one required by the ability.
export const canInstallAt = (g: Game, t: Piece, server: string, discount = 0) =>
  g.canInstall(t, discount) && g.installServers(t).some(s => s.id === server) && affordableSite(g, t, server, discount)

type InstallOffer = {
  cards: Piece[]; discount?: number; optional?: boolean; server?: string; source?: Piece
  prompt?: Message; hint?: Message; declineLabel?: Message
}

// The eligible pool and quoted costs come from the ability, including on a
// cold resume. Persist only its inputs, e.g. the set trashed by The Price.
type InstallRule = string | { card: string; cardType: 'resource' | 'program' } | { mechanic: 'install'; from: 'hq' }
export function defineInstall<D extends { g: Game }>(
  rule: InstallRule, side: Side, build: (data: D) => InstallOffer, search = false,
) {
  const source = typeof rule === 'string' ? { card: rule } : rule
  const install = reply(function* (data: D, q?: Piece): Flow {
    const { g } = data
    const { server, discount = 0 } = build(data)
    // CR 8.7.2–3. Set aside the found card and shuffle before install costs
    // or reactions (including draws) can see the stack.
    if (search) {
      if (q) g.move(q, 'other')
      g.shuffle(side)
    }
    if (q) return yield* g.install(q, server, discount)
  })
  return ask({ ...source, choose: 'install-card' }, (data: D) => {
    const { g } = data
    const { cards, discount = 0, optional = true, server, source, prompt, hint, declineLabel } = build(data)
    const eligible = cards.filter(t => server ? canInstallAt(g, t, server, discount) : g.canInstall(t, discount))
    return g.pick(side, prompt ?? msg('Choose a card to install'), eligible, optional, source, {
      installDiscount: discount, server,
      declineLabel: declineLabel ?? (search ? 'Shuffle only' : 'Skip install'),
      // Skipping a private search would tell the Corp there was no legal install.
      emptyHint: search ? msg('No card can be installed now') : undefined,
      hint: hint ?? (!search && side === R && discount > 0 && Number.isFinite(discount)
        ? msg('Costs shown include the {0}₡ discount.', discount) : undefined),
    })
  }, install)
}

export const installHQ = defineInstall({ mechanic: 'install', from: 'hq' }, C, ({ g }) => ({ cards: g.corp.hand }))

export function searchAndInstall<D extends { g: Game }>(id: string, build: (data: D) => InstallOffer) {
  return stackSearch(id, defineInstall(id, R, build, true))
}

type RemoteInstall = { g: Game; zone: 'hand' | 'discard' }
export function* installRemote(g: Game, zone: RemoteInstall['zone'] = 'hand'): Flow {
  const data = { g, zone }
  return yield* chooseRemoteCard(data)
}

const chooseRemoteCard = ask({ choose: 'install-in-remote' }, ({ g, zone }: RemoteInstall) => {
  const list = g.corp[zone].filter(t => root(t) && g.canInstall(t) && g.installServers(t).some(s => !central.includes(s.id)))
  const hint = zone === 'discard' ? msg('The card gets 2 advancement counters. Then {0} leaves the game.', cardAlias('Kakurenbo')) : undefined
  return g.pick(C, msg('Install in the root of a remote server?'), list, true, undefined,
    { installDiscount: 0, hint, declineLabel: 'Skip install' })
},
  function* ({ g }, q?: Piece): Flow {
    if (!q) return
    const data = { g, q }
    return yield* chooseRemote(data)
  })

const chooseRemote = ask({ choose: 'remote-destination' }, ({ g, q }: { g: Game; q: Piece }) =>
  g.installDestination(q, msg('Choose a remote'), g.installServers(q).filter(s => !central.includes(s.id))),
  function* ({ g, q }, server): Flow {
    return yield* g.install(q, server)
  })

export const drawWarning = (g: Game, count: number) => () =>
  g.corp.deck.length < count ? msg('{0} left in R&D · drawing {1} risks defeat', g.corp.deck.length, count) : undefined

export type ModeOrder = Source & { count: number; taken: string[] }

// Preserve each event or operation's source and any agenda/operation trigger.
export function incomeMode(side: Side, amount: number) {
  return {
    ...termsOffer(gainCredits(amount)),
    ...(side === C && { during: (child: Interruption) => child.event === 'agendaOpCredit' }),
    effect: gain(side, amount),
  }
}

export function drawMode(g: Game, side: Side, amount: number) {
  const draw = drawCards(side, amount)
  return {
    ...termsOffer(draw.terms),
    during: (child: Interruption) => child.draw,
    ...(side === C && { warning: drawWarning(g, amount) }),
    effect: draw.apply,
  }
}

export function defineModes(id: string, event: CardModes['event'], build: CardModes['build'], options: Omit<CardModes, 'build' | 'event'> = {}) {
  function* start(g: Game, p: Piece, count: number): Flow {
    return yield* chooseMode({ g, p, ...(id !== p.id && { copiedFrom: id }), count, taken: [] })
  }
  function fixed(g: Game, p: Piece, mode: string) {
    return modes.resolve({ g, p, count: 1, taken: [mode], ...(id !== p.id && { copiedFrom: id }) },
      build(g, p)[mode].effect(g, p))
  }
  return Object.assign(start, { event, build, fixed, ...options })
}

function modeChoices({ g, p, copiedFrom, taken, count }: ModeOrder) {
  const rule = registry[copiedFrom ?? p.id]?.modes
  if (!rule?.build) throw Error('Invalid saved printed modes')
  const { build, repeatAfterFirst, first, optional } = rule
  const choices = build(g, p)
  const modes = Object.keys(choices)
  const mayStop = !!optional?.(count)
  const plan = modePlan(modes, taken, count, !!repeatAfterFirst, mayStop, g.manualTiming(p.owner))
  return { ...plan, choices, modes, repeatAfterFirst, first, optional: mayStop }
}

// Both the open choice and an interrupted benefit use the same printed
// names and limit as live play. Only a benefit can occupy the last slot.
export function checkModes(order: ModeOrder, resolving: boolean) {
  const plan = modeChoices(order)
  if (!(resolving ? plan.resolving : plan.pending)) throw Error('Invalid saved chosen modes')
  return plan.choices
}

function modeMenu({ p, count }: ModeOrder, plan: ReturnType<typeof modeChoices>): Decision {
  const { choices, modes, available, limit, step, first, optional, repeatAfterFirst, counts } = plan
  const rows = modes.map((mode, i) => {
    const { label, labelMessage, warning } = choices[mode]
    const warningMessage = counts[i] && !repeatAfterFirst ? undefined : warning?.()
    return { mode, label, labelMessage, taken: counts[i], warningMessage,
      warning: warningMessage && english(warningMessage) }
  })
  const options = available.map(mode => ({
    kind: 'choice' as const, pickPurpose: 'mode' as const, mode, [choiceValue]: mode,
    label: choices[mode].label, labelMessage: choices[mode].labelMessage,
    ...(choices[mode].terms && { terms: choices[mode].terms }),
  }))
  if (optional) options.push({
    kind: 'choice', pickPurpose: 'mode', ...labeled(msg(step === 1 ? 'Skip all' : 'Done')), mode: 'done', [choiceValue]: 'done',
  })
  const prompt = step === 1
    ? first?.(count) ?? (limit === 1 ? msg('Choose one effect') : msg('Choose what happens first'))
    : repeatAfterFirst ? msg('Repeat or switch effects')
    : options.length === 1 ? msg('Resolve the last effect') : msg('Choose a different effect')
  return {
    side: p.owner, phase: 'choice', ...promptFields(prompt), focus: p, options,
    effectChoices: { step, limit: repeatAfterFirst && step === 1 ? undefined : limit, rows },
  }
}

type Mode = { name: string; effect: Effect }

const chooseMode = repeatedQuestion({ choose: 'card-mode' }, (order: ModeOrder) => {
  const plan = modeChoices(order)
  const select = (name: string) => plan.available.includes(name) ? { name, effect: plan.choices[name].effect } : undefined
  return offer<Mode | undefined>(() => modeMenu(order, plan), (i, d) => select(String(d.options[i][choiceValue])), () => {
    if (plan.step > plan.limit) return { value: undefined }
    if (plan.automatic) {
      const name = plan.available[0]
      order.g.logSelection(order.p.owner, L.source(order.p, plan.choices[name].labelMessage))
      return { value: select(name) }
    }
  })
}, takeMode)

// Only the first mode can share priority. Later modes keep the same
// progress record and follow the effects of earlier choices.
export const firstMode = (count: (g: Game, p: Piece) => number) =>
  chooseMode.first((g, p) => ({ g, p, count: count(g, p), taken: [] }), count)

function* takeMode(order: ModeOrder, mode?: Mode): Flow {
  if (!mode) return
  const { g, p, taken } = order
  // A reaction to the last mode must remain distinguishable from a
  // reaction to the same mode chosen first. Keep the actual choices.
  taken.push(mode.name)
  return yield* modes.resolve(order, mode.effect(g, p))
}

const modes = mechanic('card-modes', function* (order: ModeOrder): Flow {
  const { repeatAfterFirst } = registry[order.copiedFrom ?? order.p.id].modes!
  if (repeatAfterFirst && order.taken.length === 1) order.count += repeatAfterFirst(order.g, order.p)
  if (order.taken.length < order.count) return yield* chooseMode(order)
}, (child, order) => {
  const choices = checkModes(order, true)
  return !!choices[order.taken.at(-1)!].during?.(child)
})

export const draw = (side: Side, n: number): Effect =>
  function* (g) {
    return yield* g.draw(side, n)
  }

export const gain = (side: Side, n: number): Effect =>
  function* (g, p) {
    if (side === C && side === p.owner) return yield* g.gainFrom(p, n)
    else g.gain(side, n)
  }

export { run, freeRun, runOn, runAt } from './runs.ts'

type ExtraCost = { g: Game; p: Piece; type: string }
const additionalTarget = ask({ choose: 'additional-cost-card' }, ({ g, p, type }: ExtraCost) =>
  g.pick(R, msg('Trash an installed {0}', msg(catalogKey(type))), g.rig.filter(t => printed(t)?.type === type), false, p, { purpose: 'trash' }),
  function* ({ g }, q?: Piece): Flow {
    if (q) return yield* g.trashAsCost(q)
  })

export const additionalCost = (type: 'resource' | 'program', payout: number, draws: number): Definition => ({
  runnerPayoff: { credits: payout > 0, draw: draws > 0 },
  payExtraRestriction: g => g.rig.some(q => printed(q)?.type === type) ? undefined
    : type === 'program' ? msg('Requires an installed program.') : msg('Requires an installed resource.'),
  payExtra: function* (g, p) {
    const data = { g, p, type }
    return yield* additionalTarget(data)
  },
  play: function* (g) {
    g.gain(R, payout)
    if (draws) return yield* g.draw(R, draws)
  },
})

type Advancement = { g: Game; p: Piece; amount: number }
const placeAdvancement = reply(function* ({ g, p, amount }: Advancement, q?: Piece): Flow {
  if (q) g.placeAdvancement(q, amount, p)
})

const advanceTarget = ask({ choose: 'place-advancement' }, ({ g, p, amount }: Advancement) =>
  g.pick(C, amount === 1 ? msg('Place {0} advancement counter', amount) : msg('Place {0} advancement counters', amount),
    g.installed(C).filter(advanceable), false, p, { purpose: 'advance' }), placeAdvancement)

export const advance = (amount: number): Effect =>
  function* (g, p) {
    const data = { g, p, amount }
    return yield* advanceTarget(data)
  }

export const actionChange = (g: Game, p: Piece, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
  g.log(L.lower(L.line(other(g.active), 'economy', L.changeClicks(other(g.active), n, true), L.card(p))))
}

export function* sabotage(g: Game, amount: number, detonating?: Piece): Flow {
  return yield* sabotageTarget({ g, amount, detonating, selectedHQ: [] })
}

type Sabotage = { g: Game; amount: number; detonating?: Piece; selectedHQ: Piece[] }

const sabotageTarget = ask<Sabotage, Piece | number, void>({ choose: 'sabotage-hq' }, ({ g, amount, selectedHQ }) => {
  const i = selectedHQ.length
  const plan = targetPlan(g.corp.hand, selectedHQ, { kind: 'sabotage', count: amount, deck: g.corp.deck.length })
  const { required: needHQ, fromDeck: remaining } = plan
  const pick = g.pick(
    C,
    msg('Sabotage {0} · Choose cards to trash', amount),
    plan.remaining,
    plan.mayStop,
    undefined,
    {
      purpose: 'trash',
      progress: { picked: selectedHQ.map(t => t.uid), limit: plan.limit },
      hint: needHQ <= 0 ? msg('Pick from HQ. Any remaining cards come from the top of R&D, unseen.')
        : i ? msg('R&D has too few cards. Choose at least {0} more from HQ.', needHQ)
          : msg('R&D has too few cards. Choose at least {0} from HQ.', needHQ),
      declineLabel: i ? msg('Trash {0} from HQ + {1} from R&D', i, remaining) : msg('Trash {0} from R&D', remaining),
    },
  )
  return offer(pick.open, (i, d) => pick.take(i, d) ?? remaining, () => {
    if (plan.complete) return { value: remaining }
    const automatic = pick.begin?.()
    if (automatic) return { value: automatic.value ?? remaining }
  })
},
  function* (data, q): Flow {
    if (typeof q === 'number') return yield* trashSabotage(data, q)
    data.selectedHQ.push(q)
    return yield* sabotageTarget(data)
  })

function* trashSabotage({ g, selectedHQ, detonating }: Sabotage, fromDeck: number): Flow {
  const trash = [...selectedHQ, ...g.corp.deck.slice(0, fromDeck)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) trash.unshift(detonating)
  return yield* g.trashMany(trash, detonating ? (t) => t === detonating ? R : C : C, 'sabotage')
}

export function defineSearch<D extends { g: Game }>(id: string, side: Side,
  build: (data: D) => { matches: (p: Piece) => boolean; prompt?: Message; hint?: Message },
) {
  const revealCard = reply(function* ({ g }: D, card?: Piece): Flow<Piece | undefined> {
    if (card) g.move(card, 'other')
    g.shuffle(side)
    if (card) {
      g.revealCards(side, [card])
      g.move(card, 'hand')
    }
    return card
  })
  return ask({ card: id, choose: 'search-deck' }, (data: D) => {
    const { matches, prompt, hint } = build(data)
    const { g } = data
    return g.pick(side, prompt ?? msg('Search for a card to reveal'), g[side].deck.filter(matches), true, undefined, {
      purpose: 'recover', verb: 'Reveal', declineLabel: 'Shuffle only',
      hint: hint ?? msg('Reveal one and add it to {0}.', side === R ? msg('your grip') : msg('HQ')),
    })
  }, revealCard)
}

export function* setAsideAccess(g: Game, n: number, secondAccess?: Piece): Flow {
  const set = g.corp.deck.slice(0, n)
  for (const q of set) {
    g.move(q, 'other')
    q.marks.setAsideRD = 1
  }
  if (set.length) g.report({ kind: 'aside', side: set[0].owner, from: 'deck', ids: set.map(p => p.id) },
    L.event(L.msg('Set aside faceup'), L.list(set)))
  const data = { g, set, secondAccess }
  if (g.run?.flags.onlyAccess) return yield* offerSecond(data)
  return yield* firstSetAside(data)
}

type SetAside = { g: Game; set: Piece[]; secondAccess?: Piece; first?: Piece }
const firstSetAside = ask({ choose: 'access-set-aside', ordinal: 1 }, ({ g, set, secondAccess }: SetAside) =>
  g.pick(R, msg('Access one of the set-aside cards'), set, false, undefined, {
    verb: 'Access',
    hint: secondAccess && set.length > 1 ? msg('A second access costs {0} click. Cards left here shuffle back into R&D.', 1) : msg('Cards left here shuffle back into R&D.'),
  }),
  function* (data, q?: Piece): Flow {
    if (!q) return yield* offerSecond(data)
    return yield* aside.resolve({ ...data, first: q, clicksSpent: 0 }, data.g.access(q))
  })

const aside = mechanic('set-aside-access', function* ({ clicksSpent, ...cards }: SetAside & { clicksSpent: 0 | 1 }): Flow {
  if (clicksSpent) return yield* shuffleBack(cards)
  return yield* offerSecond(cards)
}, child => child.access)

function* offerSecond(data: SetAside): Flow {
  if (data.secondAccess && data.g.runner.clicks > 0) return yield* secondSetAside(data)
  return yield* shuffleBack(data)
}

const secondSetAside = ask({ choose: 'access-set-aside', ordinal: 2 }, ({ g, set, first }: SetAside) =>
  g.pick(R, msg('Spend one click to access a second card?'), set.filter(t => t !== first && t.zone === 'other'), true, undefined,
    { verb: 'Access', declineLabel: 'Keep click', hint: msg('Cards left here shuffle back into R&D.') }),
  function* (data, extra?: Piece): Flow {
    if (!extra) return yield* shuffleBack(data)
    data.g.spendClicks(R, 1, data.secondAccess!)
    return yield* aside.resolve({ ...data, clicksSpent: 1 }, data.g.access(extra))
  })

function* shuffleBack({ g, set }: SetAside): Flow {
  const rest = set.filter((t) => t.zone === 'other')
  if (rest.length) {
    for (const t of rest) g.move(t, 'deck')
    g.shuffle(C)
  }
}

type TrashPayout = { type: 'gain' | 'draw'; amount: number }
export function trashHand(id: string, prompt: Message, payout: TrashPayout): Effect {
  const onReward = reply(function* ({ g }: Source, accepted: boolean): Flow {
    if (!accepted) return
    if (payout.type === 'draw') return yield* g.draw(R, payout.amount)
    g.gain(R, payout.amount)
  })
  const reward = ask({ card: id, choose: 'trash-reward' }, ({ g, p }: Source) => g.yes(R, prompt, p), onReward)
  return function* (g, p) {
    if (!p.marks.trashedFromHandOrDeck) return
    const data = { g, p }
    return yield* reward(data)
  }
}

export function mark(g: Game) {
  const existing = central.find((id) => g.flags['mark:' + id])
  if (existing) return existing
  const s = g.servers[g.random(3)]
  g.flags['mark:' + s.id] = 1
  g.logBoard({ kind: 'mark', server: s.id }, L.event(L.msg('Mark'), L.text('{server}', { server: L.server(s) })))
  return s.id
}

export const identifyMark = orderAs(
  g => central.some(id => g.flags['mark:' + id]) ? 'inert' : 'mark',
  function* (g) { mark(g) },
)

export const placePower: Effect = function* (g, p) {
  addCounters(g, p, 'power', 1, g.effectSource)
  if (registry[p.id].on?.powerAdded) return yield* g.emit('powerAdded', p)
}

type Charge = { g: Game; p: Piece; optional: boolean }
const chargeTarget = ask({ choose: 'charge' }, ({ g, p, optional }: Charge) =>
  g.pick(R, msg('Charge an installed card'), g.rig.filter(c => c.counters.power > 0), optional, p),
  function* ({ g }, q?: Piece): Flow {
    if (q) return yield* placePower(g, q)
  })

const chargeCard = (optional: boolean): Effect =>
  orderAs((g) => g.rig.some(c => c.counters.power > 0) ? undefined : optional ? 'unavailable' : 'dormant', function* (g, p) {
    const data = { g, p, optional }
    return yield* chargeTarget(data)
  })

export const charge = chargeCard(true)
export const chargeOne = chargeCard(false)

export const link = (g: Game) =>
  (reverseIdentity(g.runner.identity) ?? g.runner.identity.card).link + g.mod('link', undefined, R)

export type Trace = TraceSource & { base: number; corp?: number; runner?: number; runnerFirst?: true; noLink?: true }
type ActiveTrace = TraceSource | Trace
export function checkTrace(trace: Trace | ActiveTrace) {
  if (!traceRule(trace.origin).success) throw Error('Missing printed trace')
  if ('base' in trace && (trace.base < 0 || (trace.corp ?? 0) < 0 || 'runner' in trace && (trace.runner ?? 0) < 0))
    throw Error('Invalid trace commitments')
}

export function resolveTrace(origin: TraceOrigin, printed: number | ((g: Game, p: Piece) => number)): Effect {
  return function* (g, p) {
    g.flags.trace = typeof printed === 'number' ? printed : printed(g, p)
    g.flags.trace += g.mod('traceStrength', p)
    g.flags.traces = (g.flags.traces || 0) + 1
    if ('arrow' in origin) g.flags.trace += g.mod('subTraceStrength', p)
    return yield* tracing.resolve({ g, p, origin }, g.emit('beforeTrace', p))
  }
}

function traceInfo({ p, origin, base }: Trace) {
  const { consequenceMessage } = traceRule(origin)
  return { ...contestSource(p), base, consequence: english(consequenceMessage), consequenceMessage }
}

const onTraceBid = reply((data: Trace, option: Option) => commitTrace(data, Number(option[choiceValue])))
const traceBid = domainQuestion({ choose: 'bid', contest: 'trace' }, (data: Trace) => {
  const { g, p, corp } = data
  const { side, strength } = traceStep(data)
  const trace = traceInfo(data)
  // Preserve the focus, wording and zero-credit stops of saved decisions.
  const focus = p.card.type === 'ice' ? p : undefined
  const max = g.money(side, 'trace')
  const info = { ...trace, link: data.noLink ? 0 : link(g), ...(corp !== undefined && { corp }),
    ...(data.runnerFirst && { runnerFirst: true as const }), ...(data.runner !== undefined && { runner: data.runner }) }
  const contest = side !== R ? msg('Trace {0}', strength) : focus
    ? named('Trace {n} vs link {n2}', { n: strength, n2: info.link })
    : joinMessages([msg('Trace {0}', strength), msg('vs {0} link', info.link)], ' ')
  const prompt = joinMessages([contest, focus ? msg('spend credits') : msg('spend how many credits?')])
  return g.choiceMenu(side, prompt, amounts(max, '₡'), focus, undefined, { traceBid: info })
}, onTraceBid)

function* spendTrace(data: Trace): Flow {
  const { side } = traceStep(data)
  if (data.p.card.type !== 'ice' && !data.g.money(side, 'trace')) return yield* commitTrace(data, 0)
  return yield* traceBid(data)
}

function* commitTrace(data: Trace, bid: number): Flow {
  const { side } = traceStep(data)
  return yield* tracing.resolve({ ...data, [side]: bid }, data.g.fund(side, bid, { purpose: 'trace' }))
}

const tracing = mechanic('trace', function* (data: ActiveTrace): Flow {
  if (!('base' in data)) return yield* spendTrace({
    ...data, base: data.g.flags.trace,
    ...(data.g.mod('reverseTrace') && { runnerFirst: true as const }),
    ...(data.g.mod('ignoreTraceLink', data.p) && { noLink: true as const }),
  })
  const { g, p, corp, runner } = data
  // Credit the payment immediately: in a reversed trace these credits
  // are available when the Corp chooses its own bid.
  const { incomeBid } = traceStep(data)
  if (incomeBid) {
    for (const source of g.activeCards(C)) {
      const income = def(source).runnerTraceIncome?.(incomeBid)
      if (income) g.gain(C, income, source)
    }
  }
  if (corp === undefined || runner === undefined) return yield* spendTrace(data)
  const trace = traceInfo(data)
  // Payment can trigger reactions. Compare the strengths after they resolve.
  const finalLink = data.noLink ? 0 : link(g)
  const rule = traceRule(data.origin)
  const result = traceStep(data, finalLink, rule.repeatAt)
  const { strength, resistance, bonus } = result
  const success = result.outcome === 'traceWon'
  const outcome = success ? L.msg('Trace successful') : strength === resistance ? L.join([L.msg('Tie'), L.msg('Runner evades')]) : L.msg('Runner evades')
  g.report(
    { kind: 'trace', ...trace, link: finalLink, corp, runner, success },
    L.source(p, L.text('Trace {n} vs link {n2}', { n: strength, n2: resistance }), outcome,
      L.text('Corp paid {credits} / Runner paid {credits2}', { credits: L.credits(corp), credits2: L.credits(runner) })),
  )
  if (success) {
    const trace: TraceResult = { origin: data.origin, margin: strength - resistance, ...(bonus && { bonus: true as const }) }
    if (g.observes('successfulTrace', p)) {
      if (g.legacyChoices) return yield* traceEffects.resolve({ g, p, ...trace }, g.emit('successfulTrace', p))
      return yield* g.successfulTrace(p, trace)
    }
    return yield* traceSuccess({ g, p, ...trace })
  }
  if (result.outcome === 'bonus') return yield* rule.success(g, p)
  if (rule.failure) return yield* rule.failure(g, p)
}, (child, data) => {
  checkTrace(data)
  return 'base' in data ? payingBid(child) : child.event === 'beforeTrace'
})

const traceEffects = mechanic('trace-effects', traceSuccess, child => child.event === 'successfulTrace')

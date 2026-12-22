import { startBasic } from './nativeActionExecution.ts'
import { nativeActions } from './native.ts'
import { nativeBasics, nativePriority, nativeRez, nativeSelect, nativeTarget, type BasicFacts } from './nativeActions.ts'
import { namedReason, needClicks, needCredits, sourcedReason } from './requirements.ts'
import { reply, ask, mechanic } from './effects.ts'
import { appendLabel, cardName, english, msg, named, serverName } from './messages.ts'
import * as L from './logMessages.ts'
import { cards } from '../catalog.ts'
import type { Side } from '../types.ts'
import { choiceValue, grantAbility, grantedAbility, includesBreakFees, sourcePiece, type CardWindow, type Flow, type ModifierObserver, type Piece, type Option } from './api.ts'
import type { Interruption } from './interruption.ts'
import { taxedInterface, breakers, outsidePumps, rankPumps, checkBreakerActivation } from './breakers.ts'
import { handReason, isEventOrOperation, playQuote } from './playPlan.ts'
import { offerInstalls } from './installPlan.ts'
import type { Match } from './match.ts'
import type { EventRef } from './transcript.ts'
import { priorityPhase, type Stop } from './timing.ts'
import { gripForInstall, canAdvance, action, def, priced, printed, sub, warn, programLocked } from './pieces.ts'
import { rezCandidate, rezQuote, rezReason } from './rez.ts'
import { addedCost, collectPrice, menuPrice, publicPart, quotePrice, recordPrice } from './priceDetails.ts'
import { additionalCost, boardShortcut, hqRequirement, trashFromHQ, trashResourceCredits, trashResourceMessage } from './actionTerms.ts'
import { scoreCandidate, scoreReason } from './agenda.ts'
import { advanceCost, poolAfter } from './payments.ts'
import { purge, sharedVirusPool } from './purge.ts'
import { canPayRun, runCostExplanation, runCosts } from './run.ts'
import { abilityKind } from './abilityIdentity.ts'
import { semanticId } from './choices.ts'

// Printed plays from discard are abilities of that copy. Expend is
// the same action regardless of which card pays its cost.
export const printedActionKind = (copy: string, mode?: string | number, kind?: string) =>
  kind === 'expend' ? kind : abilityKind(copy, mode)

// A basic action is the same regardless of its target. An ability belongs
// to a specific copy and mode. Neither depends on the button's wording.
export function actionKind(o: Pick<Option, 'kind' | 'card' | 'id' | 'dynamic' | typeof choiceValue>) {
  if (o.dynamic === 'discard-action' || o.kind === 'ability' || o.kind === 'expend')
    return printedActionKind(o.card!, o[choiceValue], o.kind)
  if (o.kind === 'play') {
    const type = o.id && cards[o.id].type
    return type === 'operation' || type === 'event' ? type : 'install'
  }
  return o.kind
}

// A score or rez opens the same transactions from either kind of window.
// The paid origin survives even after the cost finishes and a different
// card is responding to the event.
export function paidOrigin(option: Option) {
  return option.kind === 'score' || option.kind === 'rez' ? option.kind : 'paid-ability'
}

export function priorityOrigin(option: Option, planned: boolean) {
  if (planned) return 'planned-break'
  if (option.breakCount !== undefined) return 'break'
  if (option.dynamic === 'pump') return (option[grantedAbility]?.mode ?? option[choiceValue]) === 'stealth' ? 'stealth' : 'pump'
  return paidOrigin(option)
}

export type PaidOrigin = ReturnType<typeof paidOrigin>
export type PriorityOrigin = ReturnType<typeof priorityOrigin>

export function checkActivation(child: Interruption, side: Side, origin: PriorityOrigin) {
  if (child.parent.control?.side !== side) return false
  const { source, selection, mechanic, event } = child
  switch (origin) {
    case 'score':
      // A score selected during priority need not attribute a paid card.
      // A scored agenda can install itself on its reverse during that score.
      return side === 'corp' && (!source || source.card.type === 'agenda' ||
        event === 'score' && cards[def(source).front ?? '']?.type === 'agenda') &&
        (event === 'score' || mechanic === 'mission' || mechanic === 'agenda' &&
          (!source || selection.p === source) && selection.side !== 'runner')
    case 'rez':
      return side === 'corp' && source?.owner === 'corp' &&
        (event === 'rez' || mechanic === 'rez' && selection.p === source)
    case 'paid-ability': return !!source && child.ability
    default: return side === 'runner' && checkBreakerActivation(child, origin)
  }
}

export function playableHand(g: Match, side: Side) {
  const pl = g[side]
  const hand = side === 'runner' ? gripForInstall(g) : pl.hand
  return [...hand, ...pl.other.filter(t => t.host && def(t.host).mod?.hostedAsHand?.(g, t.host, t))]
}

// Enabled actions and the disabled-action projection must use the same
// price, funding purpose and precedence when several costs are short.
function targetPrice(g: Match, full: number, discount: number, hq: number, advance?: Piece) {
  const { clicks, hand } = g.corp
  const money = clicks < 1 ? 0 : g.money('corp', advance ? 'advance' : '', advance)
  if (nativeActions) return nativeTarget(clicks, money, hand.length, hq, full, discount)
  const price = Math.max(0, full - discount)
  const reason = clicks < 1 ? 'clicks' : money < price ? 'credits' : hand.length < hq ? 'hq' : undefined
  return { price, reason, money, alternative: !reason && full > price && money >= full }
}

export const advanceCandidate = canAdvance
export function advanceReason(g: Match, p: Piece) {
  if (g.flags.cannotAdvance) return msg('Cannot advance this turn.')
  const restriction = g.abilitiesOf(p).advanceRestriction?.(g, p)
  if (restriction) return restriction
  const { reason, price, money } = targetPrice(g, advanceCost, 0, 0, p)
  if (reason === 'clicks') return needClicks(1, g.corp.clicks)
  if (reason === 'credits') return needCredits(price, money)
}

export function trashResourceTargets(g: Match) {
  if (!g.runner.tags && !g.mod('alwaysTagged') && !g.mod('additionalTags')) return []
  return g.rig.filter(p => printed(p)?.type === 'resource' && !g.mod('corpCannotTrash', p))
}

const trashResourceAdjustment = (g: Match, p: Piece) =>
  (observe: ModifierObserver) => g.mod('trashResource', p, undefined, observe)

export function trashResourceQuote(g: Match, p: Piece) {
  const { cost, added, parts } = menuPrice(g, p, 0, trashResourceAdjustment(g, p))
  const sources = parts?.map(part => part.label) ?? []
  const full = trashResourceCredits + g.mod('resourceTrashCredits', p)
  const { price, reason: blocked, alternative, money } = targetPrice(g, full, g.mod('resourceTrashDiscount', p), cost)
  const reason = blocked === 'clicks' ? needClicks(1, g.corp.clicks)
    : blocked === 'credits' ? needCredits(price, money)
    : blocked === 'hq' ? namedReason(msg('Not enough cards in HQ.'), sources) : undefined
  const explanation = added && !reason
    ? namedReason(additionalCost(trashFromHQ(added)), sources) : undefined
  return { cost, reason, explanation, price, full, alternative }
}

const actionUsed = (g: Match, kind: string) => !!g.flags['action:' + kind]

export function repeatRestriction(g: Match, kind: string) {
  if (g.distinctAction && actionUsed(g, kind)) {
    const reason = msg('Requires a different action this turn.')
    return g.distinctAction.source ? sourcedReason(g, reason, g.distinctAction.source) : reason
  }
}

function basicPlan(g: Match, side: Side, delayed: Piece[]) {
  const pl = g[side]
  const runner = side === 'runner'
  const clicks = pl.clicks
  const hand = pl.hand.length
  const limit = clicks <= 0 ? g.handSize(side) : -1
  const postpone = !!g.flags.skipDiscard || limit >= 0 && hand > limit &&
    (g.activeCards().some(p => def(p).on?.actionEnd) || delayed.some(p => def(p).on?.actionEnd))
  const deck = pl.deck.length
  const draws = clicks > 0 && runner && deck ? g.runnerDrawLimit() : 0
  const sites: BasicFacts['sites'] = []
  let runMoney = 0, tagMoney = 0, remove = 0
  if (runner && clicks > 0) {
    const corp = g.activeCards('corp')
    let toll = false
    for (const site of g.servers) {
      const cost = runCosts(g, site.id, corp, true)
      sites.push(cost)
      if (cost.fee && !cost.restriction) toll = true
    }
    if (toll) runMoney = g.money(side, 'run')
    if (pl.tags) {
      remove = 2 + g.mod('removeTagCredits')
      tagMoney = g.money(side, 'removeTag')
    }
  }
  const tags = pl.tags
  if (nativeActions)
    return nativeBasics({ runner, clicks, hand, limit, postpone, deck, draws, tags, remove, tagMoney, runMoney, sites })
  for (let i = 0; i < sites.length; i++) if (!canPayRun(sites[i]!, clicks - 1, () => runMoney)) sites[i] = undefined
  return {
    end: clicks <= 0, discard: !postpone && limit >= 0 && hand > limit ? hand - limit : 0,
    draw: !!deck && (!runner || !!draws), remove: runner && tags > 0 && tagMoney >= remove,
    purge: !runner && clicks >= 3, sites, price: remove,
  }
}

export function basics(g: Match, side: Side, delayed: Piece[]): Option[] {
  const pl = g[side]
  const plan = basicPlan(g, side, delayed)
  if (plan.end) {
    const end = action('end-turn', msg('End turn'))
    if (plan.discard) end.discardCount = plan.discard
    return [end]
  }
  const options: Option[] = []
  const add = (o: Option, cost = 1, target?: Piece) => {
    if (cost > pl.clicks) return
    if (cost !== 1) o.clickCost = cost
    options.push({ ...o, exec: () => executeBasic(g, side, o, target) })
  }
  add(action('credit', msg('Gain 1 credit')))
  if (plan.draw)
    add(action('draw', msg('Draw {0} card', 1 + g.mod('basicDraw', pl.identity, side))))
  for (const p of playableHand(g, side)) {
    const d = def(p)
    options.push(...(d.handAbilities?.(g, p, side, clickWindow.phase) ?? []))
    const { playWarning } = d
    const addPlay = playWarning ? (o: Option, cost = 1) => {
      const warning = playWarning(g, p)
      if (warning) {
        warn(o, warning)
        if (typeof o.creditCost === 'number' && !d.payExtra) {
          const purpose = isEventOrOperation(p) ? 'play' : 'install'
          o.poolAfter = poolAfter(g, side, o.creditCost, g.money(side, purpose, p), purpose)
        }
        appendLabel(o, warning)
      }
      add(o, cost)
    } : add
    const quote = isEventOrOperation(p) ? playQuote(g, p) : undefined
    if (handReason(g, p, quote)) continue
    if (quote) {
      const { cost, clicks, price } = quote
      const play = priced(action('play', msg('Play {0}', cardName(p)), p, () => g.play(p)), price)
      if (quote.credits.added || quote.time.added) play.costExplanation = addedCost(quote.credits.parts, quote.time.parts)
      if (d.play?.runQuote) Object.assign(play, d.play.runQuote(g, clicks, { event: p, cost, blanksIdentities: d.blanksIdentities }))
      if (play.playWarningMessage) warn(play, play.playWarningMessage)
      addPlay(play, clicks)
    } else {
      offerInstalls(g, side, p, addPlay)
    }
  }
  for (const p of pl.discard) options.push(...(def(p).discardAbilities?.(g, p, side, clickWindow.phase) ?? []))
  if (side === 'runner') {
    for (let i = 0; i < plan.sites.length; i++) {
      const cost = plan.sites[i]
      if (cost) {
        const s = g.servers[i]
        const { fee, clicks } = cost
        const run = action('run', msg('Run {0}', serverName(s.label)), undefined, () => g.makeRun(s.id), s.id)
        if (fee) priced(run, fee)
        if (cost.agenda) appendLabel(run, msg('Trash an agenda from your score area'))
        if (cost.charges) run.costExplanation = runCostExplanation(g, cost.charges)
        if (clicks) {
          // makeRun pays the extra clicks after the basic action's click.
          run.clickCost = 1 + clicks
          appendLabel(run, named('{n} clicks', { n: run.clickCost }))
        }
        add(run)
      }
    }
    const { price } = plan
    if (plan.remove) add(priced(action('remove-tag', msg('Remove a tag')), price))
  } else {
    for (const p of g.installed(side))
      if (advanceCandidate(p) && !advanceReason(g, p))
        add(priced(action('advance', msg('Advance {0}', cardName(p)), p), advanceCost), 1, p)
    for (const p of trashResourceTargets(g)) {
      const { cost, reason, explanation, price: minimum, full, alternative } = trashResourceQuote(g, p)
      if (reason) continue
      for (const price of alternative ? [minimum, full] : [minimum]) {
        const trash = action('trash-resource', msg('Trash {0}', cardName(p)), p)
        // Saved action keys do not include prices. Give the optional
        // undiscounted payment its own durable choice on the same target.
        if (price !== minimum) trash[choiceValue] = 'full-price'
        if (cost) trash.trashFromHQ = cost
        if (explanation) trash.costExplanation = explanation
        add(priced(trash, price), 1, p)
      }
    }
    if (plan.purge) add(action('purge', msg('Purge virus counters · 3 clicks')), 3)
  }
  return options
}

// Distinct actions compare saved copy/mode identities. Forced runs apply
// only to basic runs and Run events in grip that are still legal.
export function clickActions(g: Match, side: Side, options: Option[], printed: Option[]) {
  options.push(...printed)
  const first = side === 'runner' && !g.flags.acted && !!g.mod('runFirstAction')
  if (!first && !g.distinctAction) return options
  const used = (o: Option) => actionUsed(g, actionKind(o))
  const runEvent = (o: Option) => g.runner.hand.some(p => p.uid === o.card && sub(p, 'run'))
  if (nativeActions) return nativeSelect(options, !!g.distinctAction, first, used, runEvent)
  const all = g.distinctAction ? options.filter(o => !used(o)) : options
  if (first) {
    const runs = all.filter(o => o.kind === 'run' || o.kind === 'play' && runEvent(o))
    if (runs.length) return runs
  }
  return all
}

// Commit the base click once. The action can then suspend under its
// existing transaction owner without replaying this step on recovery.
function* executeBasic(g: Match, side: Side, option: Option, target?: Piece): Flow {
  const { spend, effect, amount, draws, corpDraws } = startBasic(g, side, option)
  g.changeClicks(side, -spend, undefined, 'included')
  if (effect === 'draw' || effect === 'run' || effect === 'purge')
    g.transcript.basicCost = { side, amount: spend, kind: effect }
  switch (effect) {
    case 'gain': {
      const entry = g.effect('gain', L.lower(L.line(side, 'economy', L.gain(side, amount))))
      g.transcript.detail(entry, { kind: 'clickCost', side, amount: -spend })
      g.gain(side, amount, undefined, { at: entry, activation: 'credit' })
      return yield* g.emit('basicCredit', g[side].identity)
    }
    case 'draw':
      g.flags.basicDraw = draws
      if (side === 'runner') for (const p of g.activeCards('runner')) {
        const reward = g.abilitiesOf(p).mod?.basicDrawReward?.(g, p)
        if (reward) g.gain(side, reward, p)
      }
      if (corpDraws) g.flags.basicCorpDraw = corpDraws
      return yield* g.draw(side, amount)
    case 'play':
      if (option.card) g.recordCardClicks(option.card, spend)
      return yield* option.exec!()
    case 'run': return yield* option.exec!()
    case 'purge': return yield* purge(g)
    case 'payTag':
      return yield* basicCost.resolve({ g, kind: 'remove-tag', ...(amount !== 2 && { price: amount }) },
        g.fund(side, amount, { receipt: 'included', reason: 'removeTag' }))
    case 'payAdvance':
      return yield* basicCost.resolve({ g, p: target!, kind: 'advance' }, g.payments.advance(g, target!))
    case 'payTrash':
      return yield* basicCost.resolve({ g, p: target!, kind: 'trash-resource',
        ...(amount !== trashResourceCredits && { price: amount }) }, g.fund(side, amount, { receipt: 'included' }))
  }
}

// Older paused selections have no recorded owner. Never guess one from
// a log cursor that may already include reactions and private captions.
type TrashCost = { g: Match; p: Piece; remaining: number; owner?: EventRef }
type BasicCost =
  | { kind: 'remove-tag'; g: Match; price?: number }
  | { kind: 'advance'; g: Match; p: Piece; payer?: Piece | 'pool' }
  | { kind: 'trash-resource'; g: Match; p: Piece; price?: number; remaining?: number; owner?: EventRef }

const basicCost = mechanic('basic-action', function* (data: BasicCost): Flow {
  const { g } = data
  if (data.kind === 'remove-tag') return yield* g.removeTags(1, undefined, 'basic', data.price)
  const { p } = data
  if (data.kind === 'advance') {
    if (!data.payer) throw Error('Missing advancement payment')
    p.marks.lastAdvance = g.serial
    g.placeAdvancement(p, 1, data.payer, 'included')
    const entry = g.logBoard({ kind: 'counter', uid: p.uid, counter: 'advancement', amount: 1 }, L.corp(p.rezzed ? L.text('Corp advances {card}', { card: L.card(p) })
      : L.text('Corp advances {server}', { server: g.hiddenMessage(p) })))
    g.resources.claim(entry, 'advance', p)
    g.transcript.detail(entry, { kind: 'clickCost', side: 'corp', amount: -1 })
    return yield* g.emit('advance', p)
  }
  if (data.remaining !== undefined) return yield* payTrashCost({ g, p, remaining: data.remaining, owner: data.owner })
  const hq = quotePrice(0, collectPrice(g, p, trashResourceAdjustment(g, p)).parts)
  const entry = g.effect('payment', L.line('corp', 'economy', trashResourceMessage(data.price), ...g.attribution(undefined, p),
    hq.paid > 0 && trashFromHQ(hq.paid)))
  if (hq.paid) {
    const contributions = hq.parts.map(part => hqRequirement(part.amount, publicPart(part).label))
    recordPrice(g, entry, quotePrice(data.price ?? trashResourceCredits, []), L.join(contributions, '\n'))
  }
  g.transcript.detail(entry, { kind: 'clicks', side: 'corp', amount: -1 })
  g.claimPayment(entry)
  return yield* payTrashCost({ g, p, remaining: hq.paid, owner: entry })
}, (child, state) =>
  state.kind === 'advance' ? child.pays('corp', state.p, 1, 'advance') :
  state.kind === 'remove-tag' ? child.pays('runner', undefined, state.price ?? 2) :
  state.remaining !== undefined ? child.trash : child.pays('corp', undefined, state.price ?? trashResourceCredits), undefined, (data, event) => {
  if (data.kind === 'advance' && event.kind === 'advance-payer') data.payer = event.payer
})

function* payTrashCost(data: TrashCost): Flow {
  const { g, p, remaining, owner } = data
  if (remaining <= 0) return yield* g.trash(p, false, owner && { owner, role: 'result' })
  return yield* chooseTrash(data)
}

const selectedTrash = reply(function* (data: TrashCost, card?: Piece): Flow {
  const { g, owner } = data
  data.remaining--
  return yield* basicCost.resolve({ ...data, kind: 'trash-resource' }, g.trash(card!, false, owner && { owner, role: 'cost' }))
})

const chooseTrash = ask({ choose: 'trash-from-hq' },
  ({ g, p }: TrashCost) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }), selectedTrash)

export function windowRez(g: Match, p: Piece, { phase, rez }: CardWindow) {
  const ice = p.card.type === 'ice'
  const asNonIce = ice && !!def(p).rezAsNonIce?.(g, p)
  const approach = phase === 'approach-ice'
  const sameIce = g.run?.ice === p
  const blocked = nativeActions ? nativeRez(ice, asNonIce, approach, sameIce, !!rez)
    : ice && !asNonIce && !(approach && sameIce) ? 'ice' : !rez ? 'outsideRezWindow' : undefined
  if (blocked === 'ice') return { reason: msg('Only when the Runner approaches this ice.') }
  if (blocked === 'outsideRezWindow') return { reason: msg('Requires a rez window.') }
  const quote = rezQuote(g, p)
  return { quote, reason: rezReason(g, p, 0, quote) }
}

export const windowScoreReason = (g: Match, p: Piece, { score }: CardWindow) =>
  score ? scoreReason(g, p) : msg('Requires a scoring window.')

export function cardAbilities(g: Match, side: Side, window: CardWindow): Option[] {
  const { phase } = window
  const all: Option[] = []
  if (side === 'corp' && (window.rez || window.score))
    for (const p of g.installed('corp')) {
      if (rezCandidate(p)) {
        const { quote, reason } = windowRez(g, p, window)
        if (quote && !reason) {
          const rez = priced(action('rez', msg('Rez {0}', cardName(p)), p, () => g.rez(p)), quote.cost)
          if (quote.added) rez.costExplanation = addedCost(quote.parts)
          rez[sourcePiece] = p
          all.push(rez)
        }
      }
      if (scoreCandidate(p) && !windowScoreReason(g, p, window))
        all.push(action('score', msg('Score {0}', cardName(p)), p, () => g.agenda(p, 'corp')))
    }
  for (const p of g.activeCards()) {
    const d = def(p)
    if (programLocked(g, p)) continue
    let breakIndex = 0
    const granted = p.owner === 'runner' && p.card.type === 'program'
      ? g.rig.flatMap(t => t.host === p
        ? (g.abilitiesOf(t).grantHost?.(g, p, side, phase) ?? []).map(o => grantAbility(g, t, o))
        : []) : []
    const abilities = [...d.abilities?.(g, p, side, phase) ?? [], ...granted]
    for (const a of abilities) {
      const option = { id: p.id, card: p.uid, ...a, [sourcePiece]: p }
      if (option.breakCount && g.run?.flags.breakTax) {
        const position = breakIndex++
        if (!option[includesBreakFees] && !taxedInterface(g, p, option, position)) continue
      }
      delete option[includesBreakFees]
      if (option.playWarningMessage) warn(option, option.playWarningMessage)
      // A shortcut promises a specific printed ability and local spend.
      // A grant or a live shared virus pool needs its own payment review.
      const price = a.terms?.boardPrice
      const shortcut = d.quickAbility?.mode === a.abilityMode ? d.quickAbility : undefined
      const spend = price?.counter ?? shortcut?.spend
      if (price || shortcut) {
        const granted = !!a[grantedAbility]
        const shared = !granted && spend?.type === 'virus' && !!sharedVirusPool(g, p)
        const kind = boardShortcut(option, abilities.length, granted, shared, !!shortcut)
        if (kind === 'printed' && shortcut) {
          const { mode, badge, whenBlockedAtIce, ...quick } = shortcut
          option.quickAbility = quick
          if (badge) {
            option.pickVerb = english(badge)
            option.pickVerbMessage = badge
          }
        } else if (kind === 'single') option.quickAbility = {}
      }
      all.push(option)
    }
  }
  if (side === 'runner') {
    const encounter = phase === 'encounter-ice'
    if (encounter) all.push(...breakers(g, all))
    rankPumps(g, all, encounter)
    // Older tables did not name the source of a copied ability. Keep
    // unambiguous answers intact and repair all colliding grants together.
    if (g.cardPoolVersion < 5 && all.some(o => o[grantedAbility])) {
      const ids = all.map(o => semanticId({ side, phase, options: all }, o))
      all.forEach((o, i) => {
        if (o[grantedAbility] && ids.indexOf(ids[i]) !== ids.lastIndexOf(ids[i]))
          o[choiceValue] = o[grantedAbility].value
      })
    }
  }
  return all
}

export const clickWindow: CardWindow = { phase: 'action-only' }
export const responseWindow: CardWindow = { phase: 'response', rez: true }

export function priorityCardWindow(g: Match, window: Stop, displaced = false): CardWindow {
  if (nativeActions) return nativePriority(window, g.active === 'corp', displaced)
  return {
    phase: displaced ? 'movement' : priorityPhase(window),
    rez: window !== 'movement' && window !== 'encounter-ice',
    score: g.active === 'corp' && (window === 'response' || window === 'start-window'),
  }
}

// The shortcut preview and the real priority decision must include the
// same pumps, including boosts GameDragon Pro retains for the whole run.
export function windowAbilities(
  g: Match, side: Side, window: Stop, allPumps = false, displaced = false,
) {
  const timing = priorityCardWindow(g, window, displaced)
  const options = cardAbilities(g, side, timing)
  if (side === 'runner' && timing.phase !== 'encounter-ice' &&
      (allPumps || (g.run && (g.flags.boostGranted || g.mod('firstBoostLasts'))) || (g.run && g.rig.some(p => def(p).mod?.retainBoost || def(p).breaker?.pumpRun))))
    options.push(...outsidePumps(g, allPumps ? 'all' : 'retained'))
  return options
}

// Extra plays on a window that already opened. Don't prompt for an
// expiring boost, change an approach quote, or take over a quick action.
export function addExpiringPumps(g: Match, side: Side, options: Option[]) {
  if (!g.openWindowOptions || side !== 'runner') return
  for (const pump of outsidePumps(g, 'expiring')) {
    pump.secondary = true
    options.push(pump)
  }
}

import { installedCard, pickGroup } from './selection.ts'
import { reply, after, ask, domainQuestion, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { english, joinMessages, labeled, msg, named, type Message } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { centralIds as central, other } from '../../state.ts'
import type { Side } from '../../../types.ts'
import { amounts, choiceValue, choosePrints, orderAs, promptFields, registry } from '../../api.ts'
import type { Decision, Definition, Effect, Flow, Game, PickDetails, Piece, Site } from '../../api.ts'

export const C = 'corp'

export const R = 'runner'

export { central }

export const centralSite = (s: Site) => central.includes(s.id)

export const remote = (s: Site) => !centralSite(s)

export const iced = (s: Site) => s.ice.length > 0

export const site = (g: Game) => g.servers.find((s) => s.id === g.run?.server)

export const advanceable = (q: Piece) => q.card.type === 'agenda' || !!registry[q.id].advanceable

export const counter = (p: Piece, n: number, key: string) => {
  p.counters[key] = (p.counters[key] || 0) + n
}

export const remove = (g: Game, p: Piece) => {
  g.removeFromGame(p, L.line(p.owner, 'other', L.text('{card} leaves the game', { card: L.card(p.card.title) })))
}

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const allCentrals = (g: Game) => central.every((id) => g.flags['success:' + id])

export const hasTag = (g: Game) => g.runner.tags > 0

export const defended = (g: Game) => g.servers.filter((s) => remote(s) && iced(s) && s.root.length).length

export const types = ['event', 'hardware', 'program', 'resource']

export const hwProg = (p: Piece) => ['program', 'hardware'].includes(printed(p)?.type ?? '')

export const prog = (p: Piece) => p.card.type === 'program'

export const agenda = (p: Piece) => p.card.type === 'agenda'

const root = (p: Piece) => ['asset', 'upgrade', 'agenda'].includes(p.card.type)

export const ice = (p: Piece) => p.card.type === 'ice'

export const bottom = (g: Game, q: Piece) => {
  g.move(q, 'deck')
  const deck = g[q.owner].deck
  deck.push(deck.shift()!)
}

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
  card: 'federal_fundraising' | 'cataloguer' | 'knowledge_seeker' | 'cultivate',
  side: Side, rule: ArrangementRule = {},
) {
  const unplaced = ({ top, order }: Arrangement) => top.filter(p => !order.includes(p))

  const selectPosition = ask<Arrangement, Piece | number | undefined, Piece[]>({ card, choose: 'arrange-rd' },
    (data) => {
      const { g, top, source, order } = data
      const remaining = unplaced(data)
      const prompt = order.length ? msg('Which card goes in position {0}?', order.length + 1) : msg('Which card goes on top of R&D?')
      const details = {
        group: pickGroup(data, 'Apply order'),
        hint: rule.hint?.(data),
        steps: rule.steps?.(data),
        fromTop: rule.inPlace ? order.concat(remaining) : top,
        progress: { picked: side === C ? order.map(p => p.uid) : [], limit: top.length, orderedPrints: order.map(p => p.id) },
      }
      // Keep copy handles private when the Runner arranges the Corp's deck.
      return side === C
        ? g.pick(side, prompt, remaining, false, source, { ...details, purpose: 'order' })
        : choosePrints(side, prompt, remaining, source, undefined, details)
    },
    function* (data, choice): Flow<Piece[]> {
      const { g, top, order } = data
      order.push(typeof choice === 'number' ? unplaced(data)[choice] : choice!)
      if (rule.inPlace) g.corp.deck.splice(0, top.length, ...order, ...unplaced(data))
      return yield* nextPosition(data)
    })

  function* nextPosition(data: Arrangement): Flow<Piece[]> {
    if (data.top.length - data.order.length <= (rule.includeLast ? 0 : 1)) return data.order.concat(unplaced(data))
    return yield* selectPosition(data)
  }
  return (data: RDOrder) => nextPosition({ ...data, order: [] })
}

export { amounts }

// A copied ability uses the original print's rules but the current source
// for attribution. Most abilities need only the source.
type Source = { g: Game; p: Piece; copiedFrom?: string }
type PsiRule = { match: Message; differ: Message; resolve: (source: Source, different: boolean) => Flow }
const psiRules = new Map<string, PsiRule>()
type Psi = { g: Game; p?: Piece; copiedFrom?: string; outerBids?: Game['sealedBids'] }
type Settlement = Source & { bids: NonNullable<Game['sealedBids']>; outerBids?: Game['sealedBids'] }

export function psi(id: string, stakes: Omit<PsiRule, 'resolve'>, resolve: PsiRule['resolve']): Effect {
  if (psiRules.has(id)) throw Error('Duplicate psi game for ' + id)
  psiRules.set(id, { ...stakes, resolve })
  return function* (g, p) {
    return yield* askPsi({ g, p: p === g.effectSource ? undefined : p, copiedFrom: p.id !== id ? id : undefined, outerBids: g.sealedBids })
  }
}

// An off-source effect must identify its card. The active ability
// already owns the source for an ordinary contest.
function psiSource({ g, p }: Psi) {
  const card = p ?? g.effectSource
  if (!card) throw Error('Missing psi source')
  return card
}

// An outer contest retains its own bids until the new Corp commits.
// Compare the records themselves so that a bid of zero counts too.
function bidder({ g, outerBids }: Psi) { return g.sealedBids === outerBids ? C : R }

const onPsiBid = reply(commitPsi)
const psiBid = domainQuestion({ choose: 'bid', contest: 'psi' }, (data: Psi) => {
  const { g, copiedFrom } = data, p = psiSource(data), side = bidder(data)
  const stakes = psiRules.get(copiedFrom ?? p.id)!
  const psiBid = { id: p.id, uid: p.uid, match: english(stakes.match), differ: english(stakes.differ),
    matchMessage: stakes.match, differMessage: stakes.differ }
  const prompt = msg('Psi game · Matching bids · {0} · Different bids · {1}', stakes.match, stakes.differ)
  // Keep the original source and amount identities in saved choices.
  const agenda = p.card.type === 'agenda'
  const focus = agenda || p.card.type === 'ice' ? p : undefined
  const choices = amounts(Math.min(g.money(side), 2), '₡')
  return g.choiceMenu(side, prompt, agenda ? choices.map(c => ({ ...c, value: c.mode })) : choices,
    focus, 'psiBid', { psiBid })
}, onPsiBid)

function* askPsi(data: Psi): Flow {
  if (psiSource(data).card.type === 'operation' && !data.g.money(bidder(data))) return yield* commitPsi(data, 0)
  return yield* psiBid(data)
}

// The private state digest owns the bid. No public credit total changes until
// both players have committed. Restore an outer contest even on a payment halt.
function* commitPsi(data: Psi, bid: number): Flow {
  const { g, copiedFrom, outerBids } = data
  if (bidder(data) === C) {
    g.sealedBids = { corp: bid }
    return yield* askPsi(data)
  }
  const bids = g.sealedBids!
  bids.runner = bid
  g.disclose()
  return yield* follow(g.fund(C, bids.corp, { receipt: 'included' }), corpPsiPaid, {
    g, p: psiSource(data), copiedFrom, bids, outerBids,
  })
}

function releaseBids({ g, outerBids }: Settlement) { g.sealedBids = outerBids }

const corpPsiPaid = after({ contest: 'psi', payer: 'corp' }, function* (data: Settlement): Flow {
  const { g, bids } = data
  g.sealedBids = bids
  return yield* follow(g.fund(R, bids.runner!, { receipt: 'included' }), runnerPsiPaid, data)
}, releaseBids)

const runnerPsiPaid = after({ contest: 'psi', payer: 'runner' }, function* (data: Settlement): Flow {
  const { g, p, copiedFrom, bids: { corp, runner } } = data
  const rule = psiRules.get(copiedFrom ?? p.id)!
  const effectMessage = corp === runner ? rule.match : rule.differ
  g.report(
    { kind: 'psi', id: p.id, uid: p.uid, corp, runner: runner!, effect: english(effectMessage), effectMessage },
    L.source(p.card.title, L.msg(corp === runner ? 'Psi bids match' : 'Psi bids differ'),
      L.text('Corp {credits} / Runner {credits2}', { credits: L.credits(corp), credits2: L.credits(runner!) })),
  )
  return yield* rule.resolve({ g, p }, corp !== runner)
}, releaseBids)

type InstallOffer = {
  cards: Piece[]; discount?: number; optional?: boolean; server?: string; source?: Piece
  prompt?: Message; hint?: Message; declineLabel?: PickDetails['declineLabel']
}

// The eligible pool and quoted costs come from the ability, including on a
// cold resume. Persist only its inputs, e.g. the set trashed by The Price.
type InstallRule = string | { card: string; cardType: 'resource' | 'program' } | { mechanic: 'install'; from: 'hq' }
export function defineInstall<D extends { g: Game }>(
  rule: InstallRule, side: Side, build: (data: D) => InstallOffer, search = false,
) {
  const source = typeof rule === 'string' ? { card: rule } : rule
  const install = reply(function* (data: D, q?: Piece): Flow<Piece | undefined> {
    const { g } = data
    const { server, discount = 0 } = build(data)
    // CR 8.7.2–3. Set aside the found card and shuffle before install costs
    // or reactions (including draws) can see the stack.
    if (search) {
      if (q) g.move(q, 'other')
      g.shuffle(side)
    }
    if (q) return yield* follow(g.install(q, server, discount), installedCard, { installed: q })
  })
  return ask({ ...source, choose: 'install-card', side }, (data: D) => {
    const { g } = data
    const { cards, discount = 0, optional = true, server, source, prompt, hint, declineLabel } = build(data)
    const eligible = cards.filter(t => g.canInstall(t, discount) && (!server || g.destinations(t).some(s => s.id === server)))
    return g.pick(side, prompt ?? msg('Choose a card to install'), eligible, optional, source, {
      installDiscount: discount, server,
      declineLabel: declineLabel ?? (search ? 'Shuffle only' : 'Skip install'),
      hint: hint ?? (!search && side === R && discount > 0 && Number.isFinite(discount)
        ? msg('Costs shown include the {0}₡ discount.', discount) : undefined),
    })
  }, install)
}

export const installHQ = defineInstall({ mechanic: 'install', from: 'hq' }, C, ({ g }) => ({ cards: g.corp.hand }))

export function searchAndInstall<D extends { g: Game }>(id: string, build: (data: D) => InstallOffer) {
  return defineInstall(id, R, build, true)
}

// Moving an installed program preserves counters and transfers its static effect.
export function rehostTrojan(p: Piece, host: Piece) {
  if (registry[p.id].suppressHost) {
    if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
    host.marks.suppressHost = (host.marks.suppressHost ?? 0) + 1
  }
  p.host = host
}

type RemoteInstall = { g: Game; zone: 'hand' | 'discard' }
export function* installRemote(g: Game, zone: RemoteInstall['zone'] = 'hand'): Flow<Piece | undefined> {
  const data = { g, zone }
  return yield* chooseRemoteCard(data)
}

const chooseRemoteCard = ask({ choose: 'install-in-remote' }, ({ g, zone }: RemoteInstall) => {
  const list = g.corp[zone].filter(t => root(t) && g.canInstall(t) && g.destinations(t).some(s => !central.includes(s.id)))
  const hint = zone === 'discard' ? msg('The card gets 2 advancement counters. Then Kakurenbo leaves the game.') : undefined
  return g.pick(C, msg('Install in the root of a remote server?'), list, true, undefined,
    { installDiscount: 0, hint, declineLabel: 'Skip install' })
},
  function* ({ g }, q?: Piece): Flow<Piece | undefined> {
    if (!q) return
    const data = { g, q }
    return yield* chooseRemote(data)
  })

const chooseRemote = ask({ choose: 'remote-destination' }, ({ g, q }: { g: Game; q: Piece }) =>
  g.installDestination(q, msg('Choose a remote'), g.destinations(q).filter(s => !central.includes(s.id))),
  function* ({ g, q }, server): Flow<Piece> {
    return yield* follow(g.install(q, server), installedCard, { installed: q })
  })

export const drawWarning = (g: Game, count: number) => () =>
  g.corp.deck.length < count ? msg('{0} left in R&D · drawing {1} risks defeat', g.corp.deck.length, count) : undefined

type Modes = Record<string, { label: string; labelMessage: Message; effect: Effect; warning?: () => Message | undefined }>
type ModeSet = {
  build: (g: Game, p: Piece) => Modes
  first?: (count: number) => Message
  optional?: (count: number) => boolean
  repeatAfterFirst?: (g: Game) => number
}
const modeSets = new Map<string, ModeSet>()
type ModeOrder = Source & { count: number; taken: string[] }

export function defineModes(id: string, build: ModeSet['build'], options: Omit<ModeSet, 'build'> = {}) {
  if (modeSets.has(id)) throw Error('Duplicate modes for ' + id)
  modeSets.set(id, { build, ...options })
  function* start(g: Game, p: Piece, count: number): Flow {
    return yield* chooseMode({ g, p, ...(id !== p.id && { copiedFrom: id }), count, taken: [] })
  }
  return Object.assign(start, { build })
}

function modeChoices({ g, p, copiedFrom, taken, count }: ModeOrder) {
  const { build, repeatAfterFirst, first, optional } = modeSets.get(copiedFrom ?? p.id)!
  const choices = build(g, p)
  const modes = Object.keys(choices)
  const available = modes.filter(mode => repeatAfterFirst || !taken.includes(mode))
  const limit = repeatAfterFirst ? count : Math.min(count, modes.length)
  return { choices, modes, available, limit, step: taken.length + 1, repeatAfterFirst, first, optional: optional?.(count) }
}

function modeMenu(order: ModeOrder): Decision {
  const { p, taken, count } = order
  const { choices, modes, available, limit, step, first, optional, repeatAfterFirst } = modeChoices(order)
  const rows = modes.map(mode => {
    const { label, labelMessage, warning } = choices[mode]
    const warningMessage = taken.includes(mode) && !repeatAfterFirst ? undefined : warning?.()
    return { mode, label, labelMessage, taken: taken.filter(name => name === mode).length, warningMessage,
      warning: warningMessage && english(warningMessage) }
  })
  const options = available.map(mode => ({
    kind: 'choice' as const, pickPurpose: 'mode' as const, mode, [choiceValue]: mode,
    label: choices[mode].label, labelMessage: choices[mode].labelMessage,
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

const selectedMode = reply(takeMode)
const modeQuestion = domainQuestion({ choose: 'card-mode' }, modeMenu, selectedMode)

function* chooseMode(order: ModeOrder): Flow {
  const { g, p } = order
  const { step, limit, optional, available } = modeChoices(order)
  if (step > limit) return
  if (step > 1 && !optional && available.length === 1) {
    const forced = g.effectOrder(p.owner, () => 0, () => modeMenu(order))
    if (forced !== undefined) return yield* takeMode(order, forced, true)
  }
  return yield* modeQuestion(order)
}

function* takeMode(order: ModeOrder, selected: number, automatic = false): Flow {
  const { g, p, taken } = order
  const { choices, available, limit, step, repeatAfterFirst } = modeChoices(order)
  const mode = available[selected]
  if (!mode) return
  const choice = choices[mode]
  if (automatic) g.logSelection(p.owner, L.source(p.card.title, choice.labelMessage))
  if (step === limit && !(repeatAfterFirst && step === 1)) return yield* choice.effect(g, p)
  taken.push(mode)
  return yield* follow(choice.effect(g, p), nextMode, order)
}

const nextMode = after({ do: 'choose-remaining-modes' }, function* (order: ModeOrder): Flow {
  const { repeatAfterFirst } = modeSets.get(order.copiedFrom ?? order.p.id)!
  if (repeatAfterFirst && order.taken.length === 1) order.count += repeatAfterFirst(order.g)
  return yield* chooseMode(order)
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
  g.pick(R, msg('Trash an installed {0}', msg(type)), g.rig.filter(t => printed(t)?.type === type), false, p, { purpose: 'trash' }),
  function* ({ g }, q?: Piece): Flow {
    if (q) return yield* g.trash(q)
  })

export const additionalCost = (type: string, payout: number, draws: number): Definition => ({
  canPlay: (g) => g.rig.some((q) => printed(q)?.type === type),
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
  g.log(L.lower(L.line(other(g.active), 'economy', L.changeClicks(other(g.active), n, true), L.card(p.card.title))))
}

export function* sabotage(g: Game, amount: number, detonating?: Piece): Flow {
  return yield* chooseSabotage({ g, amount, detonating, selectedHQ: [] })
}

type Sabotage = { g: Game; amount: number; detonating?: Piece; selectedHQ: Piece[] }
function* chooseSabotage(data: Sabotage): Flow {
  if (data.selectedHQ.length >= data.amount || data.selectedHQ.length === data.g.corp.hand.length) return yield* trashSabotage(data)
  return yield* sabotageTarget(data)
}

const sabotageTarget = ask({ choose: 'sabotage-hq' }, ({ g, amount, selectedHQ }: Sabotage) => {
  const i = selectedHQ.length
  const rest = g.corp.hand.filter(t => !selectedHQ.includes(t))
  const remaining = amount - i
  const needHQ = Math.min(rest.length, remaining - g.corp.deck.length)
  return g.pick(
    C,
    msg('Sabotage {0} · Choose cards to trash', amount),
    rest,
    needHQ <= 0,
    undefined,
    {
      purpose: 'trash',
      progress: { picked: selectedHQ.map(t => t.uid), limit: Math.min(amount, g.corp.hand.length + g.corp.deck.length) },
      hint: needHQ <= 0 ? msg('Pick from HQ. Any remaining cards come from the top of R&D, unseen.')
        : i ? msg('R&D has too few cards. Choose at least {0} more from HQ.', needHQ)
          : msg('R&D has too few cards. Choose at least {0} from HQ.', needHQ),
      declineLabel: i ? msg('Trash {0} from HQ + {1} from R&D', i, remaining) : msg('Trash {0} from R&D', remaining),
    },
  )
},
  function* (data, q?: Piece): Flow {
    if (!q) return yield* trashSabotage(data)
    data.selectedHQ.push(q)
    return yield* chooseSabotage(data)
  })

function* trashSabotage({ g, amount, selectedHQ, detonating }: Sabotage): Flow {
  const trash = [...selectedHQ, ...g.corp.deck.slice(0, amount - selectedHQ.length)]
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
  return ask({ card: id, choose: 'search-deck', side }, (data: D) => {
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
  if (set.length) g.report({ kind: 'aside', side: set[0].owner, from: 'deck' }, L.event(L.msg('Set aside faceup'), L.list(set.map(q => q.card.title))))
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
    return yield* follow(data.g.access(q), afterFirstAccess, { ...data, first: q })
  })

const afterFirstAccess = after({ do: 'offer-second-access' }, offerSecond)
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
    return yield* follow(data.g.access(extra), afterSecondAccess, data)
  })

const afterSecondAccess = after({ do: 'return-set-aside' }, shuffleBack)
function* shuffleBack({ g, set }: SetAside): Flow {
  const rest = set.filter((t) => t.zone === 'other')
  if (rest.length) {
    for (const t of rest) g.move(t, 'deck')
    g.shuffle(C)
  }
}

export const stolen = (g: Game) => !!g.flags.lastSteal

type TrashPayout = { type: 'gain' | 'draw'; amount: number }
export function trashHand(id: string, prompt: Message, payout: TrashPayout): Effect {
  const onReward = reply(function* ({ g }: Source, accepted: boolean): Flow {
    if (!accepted) return
    if (payout.type === 'draw') return yield* g.draw(R, payout.amount)
    g.gain(R, payout.amount)
  })
  const reward = ask({ card: id, choose: 'trash-reward', reward: payout.type, amount: payout.amount }, ({ g, p }: Source) => g.yes(R, prompt, p), onReward)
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
  g.log(L.event(L.msg('Mark'), L.text('{server}', { server: L.server(s) })))
  return s.id
}

export const identifyMark = orderAs(
  g => central.some(id => g.flags['mark:' + id]) ? 'inert' : 'mark',
  function* (g) { mark(g) },
)

export const placePower: Effect = function* (g, p) {
  counter(p, 1, 'power')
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
  g.runner.identity.card.link +
  g.mod('link', undefined, R) +
  (g.runner.identity.id === 'hoshiko_shiro_untold_protagonist' && g.runner.identity.marks.face ? 1 : 0)

// A source can have several traces, including two with the same base.
// The stakes stay fixed even when the Runner encounters a copied subroutine.
export type TraceSuccess = 'trash-program' | 'trash-hardware' | 'end-run' | 'prevent-steal-and-trash' | 'remove-chip-or-virtual'
type TraceSource = { g: Game; p: Piece; onSuccess: TraceSuccess }
type Trace = TraceSource & { base: number; corp?: number }
type TracePayments = Trace & { corp: number; runner: number }
const traces = new Map<TraceSuccess, { consequenceMessage: Message; success: Effect }>()

export function resolveTrace(onSuccess: TraceSuccess, printed: number, consequenceMessage: Message, success: Effect): Effect {
  if (traces.has(onSuccess)) throw Error('Duplicate trace consequence ' + onSuccess)
  traces.set(onSuccess, { consequenceMessage, success })
  return function* (g, p) {
    g.flags.trace = printed
    return yield* follow(g.emit('beforeTrace', p), beforeTrace, { g, p, onSuccess })
  }
}

const beforeTrace = after({ event: 'beforeTrace' }, function* (source: TraceSource): Flow {
  return yield* spendTrace({ ...source, base: source.g.flags.trace })
})

function traceInfo({ p, onSuccess, base }: Trace) {
  const { consequenceMessage } = traces.get(onSuccess)!
  return { id: p.id, uid: p.uid, base, consequence: english(consequenceMessage), consequenceMessage }
}

const onTraceBid = reply(commitTrace)
const traceBid = domainQuestion({ choose: 'bid', contest: 'trace' }, (data: Trace) => {
  const { g, p, base, corp } = data
  const side = corp === undefined ? C : R
  const trace = traceInfo(data)
  // Preserve the focus, wording and zero-credit stops of saved decisions.
  const focus = p.card.type === 'ice' ? p : undefined
  const max = g.money(side)
  const info = { ...trace, link: link(g), ...(corp !== undefined && { corp }) }
  const strength = base + (corp ?? 0)
  const contest = side !== R ? msg('Trace {0}', strength) : focus
    ? named('Trace {n} vs link {n2}', { n: strength, n2: info.link })
    : joinMessages([msg('Trace {0}', strength), msg('vs {0} link', info.link)], ' ')
  const prompt = joinMessages([contest, focus ? msg('spend credits') : msg('spend how many credits?')])
  return g.choiceMenu(side, prompt, amounts(max, '₡'), focus, undefined, { traceBid: info })
}, onTraceBid)

function* spendTrace(data: Trace): Flow {
  const side = data.corp === undefined ? C : R
  if (data.p.card.type !== 'ice' && !data.g.money(side)) return yield* commitTrace(data, 0)
  return yield* traceBid(data)
}

function* commitTrace(data: Trace, bid: number): Flow {
  const { g, corp } = data
  if (corp === undefined) return yield* follow(g.fund(C, bid, { receipt: 'included' }), corpTracePaid, { ...data, corp: bid })
  return yield* follow(g.fund(R, bid, { receipt: 'included' }), runnerTracePaid, { ...data, corp, runner: bid })
}

const corpTracePaid = after({ contest: 'trace', payer: 'corp' }, spendTrace)
const runnerTracePaid = after({ contest: 'trace', payer: 'runner' }, function* (data: TracePayments): Flow {
  const { g, p, base, corp, runner } = data
  const trace = traceInfo(data)
  // Payment can trigger reactions. Compare the strengths after they resolve.
  const finalLink = link(g)
  const strength = base + corp
  const resistance = finalLink + runner
  const success = strength > resistance
  const outcome = success ? L.msg('Trace successful') : strength === resistance ? L.join([L.msg('Tie'), L.msg('Runner evades')]) : L.msg('Runner evades')
  g.report(
    { kind: 'trace', ...trace, link: finalLink, corp, runner, success },
    L.source(p.card.title, L.text('Trace {n} vs link {n2}', { n: strength, n2: resistance }), outcome,
      L.text('Corp paid {credits} / Runner paid {credits2}', { credits: L.credits(corp), credits2: L.credits(runner) })),
  )
  if (success) return yield* traces.get(data.onSuccess)!.success(g, p)
})

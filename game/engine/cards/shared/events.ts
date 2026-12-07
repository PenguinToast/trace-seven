import { after, follow, question, request } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { english, joinMessages, labeled, msg, named, type Message } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { centralIds as central, other } from '../../state.ts'
import type { Action, Side } from '../../../types.ts'
import { choiceValue, choosePrints, orderAs, promptFields, registry } from '../../api.ts'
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

// Keep copy handles private when the Runner arranges the Corp's deck.
// Cultivate also selects the last card, allowing a stop in manual timing.
export function* arrangeRD(g: Game, side: Side, top: Piece[], focus?: Piece, mode?: 'pickLast' | 'inPlace', guide?: Pick<PickDetails, 'hint' | 'steps'>): Flow<Piece[]> {
  const group = { commit: 'Apply order', commitMessage: msg('Apply order') }
  return yield* nextPosition({ g, side, top, focus, mode, guide, group, remaining: top.slice(), order: [] })
}

type Arrangement = {
  g: Game; side: Side; top: Piece[]; focus?: Piece; mode?: 'pickLast' | 'inPlace'
  guide?: Pick<PickDetails, 'hint' | 'steps'>; group: NonNullable<PickDetails['group']>; remaining: Piece[]; order: Piece[]
}

function* nextPosition(data: Arrangement): Flow<Piece[]> {
  const { g, side, top, focus, mode, guide, group, remaining, order } = data
  if (remaining.length <= (mode === 'pickLast' ? 0 : 1)) return order.concat(remaining)
  const prompt = order.length ? msg('Which card goes in position {0}?', order.length + 1) : msg('Which card goes on top of R&D?')
  const details = {
    group, ...guide,
    fromTop: mode === 'inPlace' ? order.concat(remaining) : top,
    progress: { picked: side === 'corp' ? order.map(p => p.uid) : [], limit: top.length, orderedPrints: order.map(p => p.id) },
  }
  const choice = side === 'corp'
    ? g.pick(side, prompt, remaining, false, focus, { ...details, purpose: 'order' })
    : choosePrints(side, prompt, remaining, focus, undefined, details)
  return yield* follow(choice, onPosition, data)
}

const onPosition = after('arrangeRD', 'position', function* (data: Arrangement, choice: Piece | number | undefined): Flow<Piece[]> {
  const { g, top, mode, remaining, order } = data
  const piece = typeof choice === 'number' ? remaining[choice] : choice!
  order.push(piece)
  remaining.splice(remaining.indexOf(piece), 1)
  if (mode === 'inPlace') g.corp.deck.splice(0, top.length, ...order, ...remaining)
  return yield* nextPosition(data)
})

// The decimal string is the original replay identity. Keep the numeric
// amount available in the deciding player's menu even if the label changes.
export const amounts = (max: number, unit = '') =>
  Array.from({ length: max + 1 }, (_, n) => ({ value: String(n), ...labeled(msg('{0}', n + unit)), mode: n }))

const quantity = (unit: string) =>
  function* (g: Game, side: Side, question: Message, max: number, purpose?: Action['pickPurpose']): Flow<number> {
    if (max <= 0) return 0
    return yield* g.choose(side, question, amounts(max, unit), undefined, purpose)
  }

export const number = quantity('')
export const bid = quantity('₡')
// Nothing public (even credit totals) changes until both bids are locked.
type Stakes = { match: Message; differ: Message }
type Psi = { g: Game; p: Piece; stakes: Stakes }
export function* psi(g: Game, p: Piece, stakes: Stakes): Flow<boolean> {
  const game = { g, p, stakes }
  return yield* follow(psiBid(game, C), onCorpPsi, game)
}

function* psiBid({ g, p, stakes }: Psi, side: Side): Flow<number> {
  const psiBid = { id: p.id, uid: p.uid, match: english(stakes.match), differ: english(stakes.differ),
    matchMessage: stakes.match, differMessage: stakes.differ }
  const prompt = msg('Psi game · Matching bids · {0} · Different bids · {1}', stakes.match, stakes.differ)
  // Keep the original source and amount identities in saved choices.
  const agenda = p.card.type === 'agenda'
  const focus = agenda || p.card.type === 'ice' ? p : undefined
  const max = Math.min(g.money(side), 2)
  if (!max && p.card.type === 'operation') return 0
  const choices = amounts(max, '₡')
  return yield* g.choose(side, prompt, agenda ? choices.map(c => ({ ...c, value: c.mode })) : choices,
    focus, 'psiBid', { psiBid })
}

// Pending bids are part of the private state digest until payment resolves.
// A nested psi game restores the outer sealed bids, even after a halt.
const onCorpPsi = after('psi', 'corpBid', function* (game: Psi, corp: number): Flow<boolean> {
  const { g } = game
  const previous = g.sealedBids
  g.sealedBids = { corp }
  const bidding = follow(psiBid(game, R), onRunnerPsi, game)
  return yield* follow(bidding, closePsi, { g, previous })
})

const closePsi = after('psi', 'sealedBids', function* (
  _: { g: Game; previous?: Game['sealedBids'] }, different: boolean,
): Flow<boolean> {
  return different
}, ({ g, previous }) => { g.sealedBids = previous })

const onRunnerPsi = after('psi', 'runnerBid', function* (game: Psi, runner: number): Flow<boolean> {
  const { g } = game
  g.sealedBids!.runner = runner
  g.disclose()
  return yield* follow(g.fund(C, g.sealedBids!.corp, { receipt: 'included' }), corpPsiPaid, game)
})

const corpPsiPaid = after('psi', 'corpPayment', function* (game: Psi): Flow<boolean> {
  const { g } = game
  return yield* follow(g.fund(R, g.sealedBids!.runner!, { receipt: 'included' }), runnerPsiPaid, game)
})

const runnerPsiPaid = after('psi', 'runnerPayment', function* ({ g, p, stakes }: Psi): Flow<boolean> {
  const { corp, runner } = g.sealedBids!
  const effectMessage = corp === runner ? stakes.match : stakes.differ
  g.report(
    { kind: 'psi', id: p.id, uid: p.uid, corp, runner: runner!, effect: english(effectMessage), effectMessage },
    L.source(p.card.title, L.msg(corp === runner ? 'Psi bids match' : 'Psi bids differ'),
      L.text('Corp {credits} / Runner {credits2}', { credits: L.credits(corp), credits2: L.credits(runner!) })),
  )
  return corp !== runner
})

type PickCopy = Pick<PickDetails, 'hint' | 'verb' | 'declineLabel'> & { prompt?: Message }

export function* install(
  g: Game,
  side: Side,
  list: Piece[],
  discount = 0,
  optional = true,
  server?: string,
  source?: Piece,
  copy?: PickCopy,
): Flow<Piece | undefined> {
  const choice = g.pick(
    side,
    copy?.prompt ?? msg('Choose a card to install'),
    list.filter(
      (t) => g.canInstall(t, discount) && (!server || g.destinations(t).some((s) => s.id === server)),
    ),
    optional,
    source,
    {
      installDiscount: discount, server,
      declineLabel: 'Skip install',
      hint: side === R && discount > 0 && Number.isFinite(discount) ? msg('Costs shown include the {0}₡ discount.', discount) : undefined,
      ...copy,
    },
  )
  return yield* follow(choice, installChoice, { g, server, discount })
}

type InstallChoice = { g: Game; server?: string; discount: number }
const installChoice = after('cardInstall', 'choice', installChosen)
function* installChosen({ g, server, discount }: InstallChoice, q?: Piece): Flow<Piece | undefined> {
  if (q) return yield* follow(g.install(q, server, discount), installedCard, { q })
}

const installedCard = after('cardInstall', 'installed', function* ({ q }: { q: Piece }): Flow<Piece> {
  return q
})

// Moving an installed program preserves counters and transfers its static effect.
export function rehostTrojan(p: Piece, host: Piece) {
  if (registry[p.id].suppressHost) {
    if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
    host.marks.suppressHost = (host.marks.suppressHost ?? 0) + 1
  }
  p.host = host
}

export function* installRemote(g: Game, list: Piece[], hint?: Message): Flow<Piece | undefined> {
  const destinations = (t: Piece) => g.destinations(t).filter((s) => !central.includes(s.id))
  const choice = g.pick(
    C,
    msg('Install in the root of a remote server?'),
    list.filter((t) => root(t) && g.canInstall(t) && destinations(t).length),
    true,
    undefined,
    { installDiscount: 0, hint, declineLabel: 'Skip install' },
  )
  return yield* follow(choice, remoteCard, { g })
}

const remoteCard = after('cardInstall', 'remoteCard', function* ({ g }: { g: Game }, q?: Piece): Flow<Piece | undefined> {
  if (!q) return
  const sites = g.destinations(q).filter(s => !central.includes(s.id))
  return yield* follow(g.installDestination(q, msg('Choose a remote'), sites), remoteServer, { g, q })
})

const remoteServer = after('cardInstall', 'remoteServer', function* ({ g, q }: { g: Game; q: Piece }, server: string): Flow<Piece> {
  return yield* follow(g.install(q, server), installedCard, { q })
})

export const drawWarning = (g: Game, count: number) => () =>
  g.corp.deck.length < count ? msg('{0} left in R&D · drawing {1} risks defeat', g.corp.deck.length, count) : undefined

type ModeOptions = { first?: Message; optional?: boolean }
type Modes = Record<string, { label: string; labelMessage: Message; effect: Effect; warning?: () => Message | undefined }>
type ModeSet = { build: (g: Game, p: Piece) => Modes; repeatAfterFirst?: (g: Game) => number }
const modeSets = new Map<string, ModeSet>()
type ModeOrder = ModeOptions & {
  g: Game; p: Piece; id: string; modes: string[]; taken: Map<string, number>; limit: number; step: number
}

// Freeze the eligible modes for this resolution. Labels, warnings and effects
// come from the card definition, including after a cold resume.
export function defineModes(id: string, build: ModeSet['build'], repeatAfterFirst?: ModeSet['repeatAfterFirst']) {
  if (modeSets.has(id)) throw Error('Duplicate modes for ' + id)
  modeSets.set(id, { build, repeatAfterFirst })
  function* start(g: Game, p: Piece, count: number, options: ModeOptions = {}): Flow {
    const modes = Object.keys(build(g, p))
    return yield* chooseMode({ g, p, id, modes, taken: new Map(), step: 1, limit: Math.min(count, modes.length), ...options })
  }
  return Object.assign(start, { build })
}

function availableModes({ id, modes, taken }: ModeOrder) {
  return modes.filter(mode => modeSets.get(id)!.repeatAfterFirst || !taken.has(mode))
}

const modeQuestion = question('modes', 'order', (order: ModeOrder): Decision => {
  const { g, p, id, modes, taken, step, limit, first, optional } = order
  const { build, repeatAfterFirst } = modeSets.get(id)!
  const choices = build(g, p)
  const available = availableModes(order)
  const rows = modes.map(mode => {
    const { label, labelMessage, warning } = choices[mode]
    const warningMessage = taken.has(mode) && !repeatAfterFirst ? undefined : warning?.()
    return { mode, label, labelMessage, taken: taken.get(mode) ?? 0, warningMessage,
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
    ? first ?? (limit === 1 ? msg('Choose one effect') : msg('Choose what happens first'))
    : repeatAfterFirst ? msg('Repeat or switch effects')
    : options.length === 1 ? msg('Resolve the last effect') : msg('Choose a different effect')
  return {
    side: p.owner, phase: 'choice', ...promptFields(prompt), focus: p, options,
    effectChoices: { step, limit: repeatAfterFirst && step === 1 ? undefined : limit, rows },
  }
})

function* chooseMode(order: ModeOrder): Flow {
  const { g, p, step, limit, optional } = order
  if (step > limit) return
  if (step > 1 && !optional && availableModes(order).length === 1) {
    const forced = g.effectOrder(p.owner, () => 0, () => modeQuestion.open(order))
    if (forced !== undefined) return yield* takeMode(order, forced, true)
  }
  return yield* follow(request(modeQuestion, order), selectedMode, order)
}

const selectedMode = after('modes', 'resolve', takeMode)
function* takeMode(order: ModeOrder, selected: number, automatic = false): Flow {
  const { g, p, id, taken } = order
  const mode = availableModes(order)[selected]
  if (!mode) return
  const choice = modeSets.get(id)!.build(g, p)[mode]
  if (automatic) g.logSelection(p.owner, L.source(p.card.title, choice.labelMessage))
  taken.set(mode, (taken.get(mode) ?? 0) + 1)
  return yield* follow(choice.effect(g, p), nextMode, order)
}

const nextMode = after('modes', 'next', function* (order: ModeOrder): Flow {
  const { repeatAfterFirst } = modeSets.get(order.id)!
  if (repeatAfterFirst && order.step === 1) order.limit += repeatAfterFirst(order.g)
  order.step++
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

export const additionalCost = (type: string, payout: number, draws: number): Definition => ({
  canPlay: (g) => g.rig.some((q) => printed(q)?.type === type),
  payExtra: function* (g, p) {
    const target = g.pick(
      R,
      msg('Trash an installed {0}', msg(type)),
      g.rig.filter((t) => printed(t)?.type === type),
      false,
      p,
      { purpose: 'trash' },
    )
    return yield* follow(target, payAdditional, { g })
  },
  play: function* (g) {
    g.gain(R, payout)
    if (draws) return yield* g.draw(R, draws)
  },
})

const payAdditional = after('additionalCost', 'trash', function* ({ g }: { g: Game }, q?: Piece): Flow {
  if (q) return yield* g.trash(q)
})

export const advance = (n: number, details?: { prompt: Message; hint: Message }): Effect =>
  function* (g, p) {
    const target = g.pick(
      C,
      details?.prompt ?? (n === 1 ? msg('Place {0} advancement counter', n) : msg('Place {0} advancement counters', n)),
      g.installed(C).filter(advanceable),
      false,
      p,
      { purpose: 'advance', hint: details?.hint },
    )
    return yield* follow(target, placeAdvancement, { g, p, n })
  }

const placeAdvancement = after('advance', 'placeCounters', function* ({ g, p, n }: { g: Game; p: Piece; n: number }, q?: Piece): Flow {
  if (q) g.placeAdvancement(q, n, p)
})

export const actionChange = (g: Game, p: Piece, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
  g.log(L.lower(L.line(other(g.active), 'economy', L.changeClicks(other(g.active), n, true), L.card(p.card.title))))
}

export function* sabotage(g: Game, n: number, detonating?: Piece): Flow {
  return yield* chooseSabotage({ g, n, detonating, hand: [] })
}

type Sabotage = { g: Game; n: number; detonating?: Piece; hand: Piece[] }
function* chooseSabotage(data: Sabotage): Flow {
  const { g, n, hand } = data
  const i = hand.length
  if (i >= n) return yield* trashSabotage(data)
  const rest = g.corp.hand.filter((t) => !hand.includes(t))
  if (!rest.length) return yield* trashSabotage(data)
  const remaining = n - i
  const needHQ = Math.min(rest.length, remaining - g.corp.deck.length)
  const target = g.pick(
    C,
    msg('Sabotage {0} · Choose cards to trash', n),
    rest,
    needHQ <= 0,
    undefined,
    {
      purpose: 'trash',
      progress: { picked: hand.map(t => t.uid), limit: Math.min(n, g.corp.hand.length + g.corp.deck.length) },
      hint: needHQ <= 0 ? msg('Pick from HQ. Any remaining cards come from the top of R&D, unseen.')
        : i ? msg('R&D has too few cards. Choose at least {0} more from HQ.', needHQ)
        : msg('R&D has too few cards. Choose at least {0} from HQ.', needHQ),
      declineLabel: i ? msg('Trash {0} from HQ + {1} from R&D', i, remaining) : msg('Trash {0} from R&D', remaining),
    },
  )
  return yield* follow(target, onSabotage, data)
}

const onSabotage = after('sabotage', 'selectHQ', function* (data: Sabotage, q?: Piece): Flow {
  if (!q) return yield* trashSabotage(data)
  data.hand.push(q)
  return yield* chooseSabotage(data)
})

function* trashSabotage({ g, n, hand, detonating }: Sabotage): Flow {
  const trash = [...hand, ...g.corp.deck.slice(0, n - hand.length)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) trash.unshift(detonating)
  return yield* g.trashMany(trash, detonating ? (t) => t === detonating ? R : C : C, 'sabotage')
}

export function* search(g: Game, side: Side, matches: (p: Piece) => boolean, copy?: PickCopy): Flow<Piece | undefined> {
  const choice = g.pick(side, copy?.prompt ?? msg('Search for a card to reveal'), g[side].deck.filter(matches), true, undefined, {
    purpose: 'recover', verb: 'Reveal', declineLabel: 'Shuffle only',
    hint: msg('Reveal one and add it to {0}.', side === R ? msg('your grip') : msg('HQ')),
    ...copy,
  })
  return yield* follow(choice, onSearch, { g, side })
}

const onSearch = after('search', 'reveal', function* ({ g, side }: { g: Game; side: Side }, card?: Piece): Flow<Piece | undefined> {
  if (card) g.move(card, 'other')
  g.shuffle(side)
  if (card) {
    g.revealCards(side, [card])
    g.move(card, 'hand')
  }
  return card
})

// CR 8.7.2–3. The found card is set aside. Install costs and reactions
// (including any draws) must see the already shuffled stack.
export function* searchAndInstall(
  g: Game,
  list: Piece[],
  discount = 0,
  source?: Piece,
  question = msg('Choose a card to install'),
): Flow<Piece | undefined> {
  const choice = g.pick(
    R,
    question,
    list.filter((t) => g.canInstall(t, discount)),
    true,
    source,
    { installDiscount: discount, declineLabel: 'Shuffle only' },
  )
  return yield* follow(choice, onSearchInstall, { g, discount })
}

const onSearchInstall = after('search', 'install', function* (data: InstallChoice, q?: Piece): Flow<Piece | undefined> {
  if (q) data.g.move(q, 'other')
  data.g.shuffle(R)
  return yield* installChosen(data, q)
})

export function* setAsideAccess(g: Game, n: number, secondAccess?: Piece): Flow {
  const set = g.corp.deck.slice(0, n)
  for (const q of set) {
    g.move(q, 'other')
    q.marks.setAsideRD = 1
  }
  if (set.length) g.report({ kind: 'aside', side: set[0].owner, from: 'deck' }, L.event(L.msg('Set aside faceup'), L.list(set.map(q => q.card.title))))
  const data = { g, set, secondAccess }
  if (g.run?.flags.onlyAccess) return yield* offerSecond(data)
  const choice = g.pick(R, msg('Access one of the set-aside cards'), set, false, undefined, {
    verb: 'Access',
    hint: secondAccess && set.length > 1 ? msg('A second access costs {0} click. Cards left here shuffle back into R&D.', 1) : msg('Cards left here shuffle back into R&D.'),
  })
  return yield* follow(choice, onSetAside, data)
}

type SetAside = { g: Game; set: Piece[]; secondAccess?: Piece; first?: Piece }
const onSetAside = after('setAside', 'firstCard', function* (data: SetAside, q?: Piece): Flow {
  if (!q) return yield* offerSecond(data)
  return yield* follow(data.g.access(q), afterFirstAccess, { ...data, first: q })
})

const afterFirstAccess = after('setAside', 'firstAccess', offerSecond)
function* offerSecond(data: SetAside): Flow {
  const { g, set, secondAccess, first } = data
  if (secondAccess && g.runner.clicks > 0) {
    const choice = g.pick(
      R,
      msg('Spend one click to access a second card?'),
      set.filter((t) => t !== first && t.zone === 'other'),
      true,
      undefined,
      { verb: 'Access', declineLabel: 'Keep click', hint: msg('Cards left here shuffle back into R&D.') },
    )
    return yield* follow(choice, onSecondCard, { g, set, secondAccess })
  }
  return yield* shuffleBack(data)
}

const onSecondCard = after('setAside', 'secondCard', function* (data: SetAside, extra?: Piece): Flow {
  if (!extra) return yield* shuffleBack(data)
  data.g.spendClicks(R, 1, data.secondAccess!)
  return yield* follow(data.g.access(extra), afterSecondAccess, data)
})

const afterSecondAccess = after('setAside', 'secondAccess', shuffleBack)
function* shuffleBack({ g, set }: SetAside): Flow {
  const rest = set.filter((t) => t.zone === 'other')
  if (rest.length) {
    for (const t of rest) g.move(t, 'deck')
    g.shuffle(C)
  }
}

export const stolen = (g: Game) => !!g.flags.lastSteal

type TrashPayout = { type: 'gain' | 'draw'; amount: number }
export const trashHand = (prompt: Message, payout: TrashPayout): Effect =>
  function* (g, p) {
    if (!p.marks.trashedFromHandOrDeck) return
    return yield* follow(g.yes(R, prompt, p), onTrashReward, { g, payout })
  }

const onTrashReward = after('trashHand', 'reward', function* ({ g, payout }: { g: Game; payout: TrashPayout }, accepted: boolean): Flow {
  if (!accepted) return
  if (payout.type === 'draw') return yield* g.draw(R, payout.amount)
  g.gain(R, payout.amount)
})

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

const chargeCard = (optional: boolean): Effect =>
  orderAs((g) => g.rig.some(c => c.counters.power > 0) ? undefined : optional ? 'unavailable' : 'dormant', function* (g, p) {
    const choice = g.pick(
      R,
      msg('Charge an installed card'),
      g.rig.filter((c) => c.counters.power > 0),
      optional,
      p,
    )
    return yield* follow(choice, onCharge, { g })
  })

const onCharge = after('charge', 'card', function* ({ g }: { g: Game }, q?: Piece): Flow {
  if (q) return yield* placePower(g, q)
})

export const charge = chargeCard(true)
export const chargeOne = chargeCard(false)

export const link = (g: Game) =>
  g.runner.identity.card.link +
  g.mod('link', undefined, R) +
  (g.runner.identity.id === 'hoshiko_shiro_untold_protagonist' && g.runner.identity.marks.face ? 1 : 0)

export function* resolveTrace(g: Game, p: Piece, printed: number, consequenceMessage: Message): Flow<boolean> {
  g.flags.trace = printed
  return yield* follow(g.emit('beforeTrace', p), beforeTrace, { g, p, consequenceMessage })
}

type TraceSource = { g: Game; p: Piece; consequenceMessage: Message }
type Trace = TraceSource & { base: number }
type TraceBid = Trace & { corp: number }
type TracePayments = TraceBid & { runner: number }

const beforeTrace = after('trace', 'beforeTrace', function* (source: TraceSource): Flow<boolean> {
  const trace = { ...source, base: source.g.flags.trace }
  return yield* follow(spendTrace(trace, C), onCorpTrace, trace)
})

function traceInfo({ p, base, consequenceMessage }: Trace) {
  return { id: p.id, uid: p.uid, base, consequence: english(consequenceMessage), consequenceMessage }
}

function* spendTrace(data: Trace, side: Side, corp?: number): Flow<number> {
  const { g, p, base } = data
  const trace = traceInfo(data)
  // Preserve the focus, wording and zero-credit stops of saved decisions.
  const focus = p.card.type === 'ice' ? p : undefined
  const max = g.money(side)
  if (!focus && max <= 0) return 0
  const info = { ...trace, link: link(g), ...(corp !== undefined && { corp }) }
  const strength = base + (corp ?? 0)
  const contest = side !== R ? msg('Trace {0}', strength) : focus
    ? named('Trace {n} vs link {n2}', { n: strength, n2: info.link })
    : joinMessages([msg('Trace {0}', strength), msg('vs {0} link', info.link)], ' ')
  const prompt = joinMessages([contest, focus ? msg('spend credits') : msg('spend how many credits?')])
  return yield* g.choose(side, prompt, amounts(max, '₡'), focus, undefined, { traceBid: info })
}

const onCorpTrace = after('trace', 'corpBid', function* (trace: Trace, corp: number): Flow<boolean> {
  return yield* follow(trace.g.fund(C, corp, { receipt: 'included' }), corpTracePaid, { ...trace, corp })
})

const corpTracePaid = after('trace', 'corpPayment', function* (trace: TraceBid): Flow<boolean> {
  return yield* follow(spendTrace(trace, R, trace.corp), onRunnerTrace, trace)
})

const onRunnerTrace = after('trace', 'runnerBid', function* (trace: TraceBid, runner: number): Flow<boolean> {
  return yield* follow(trace.g.fund(R, runner, { receipt: 'included' }), runnerTracePaid, { ...trace, runner })
})

const runnerTracePaid = after('trace', 'runnerPayment', function* (data: TracePayments): Flow<boolean> {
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
  return success
})

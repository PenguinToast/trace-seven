import { clickText, creditText, printed } from '../../pieces.ts'
import { centralIds as central, other } from '../../state.ts'
import type { Action, PsiBid, Side } from '../../../types.ts'
import type { Definition, Effect, Flow, Game, PickDetails, Piece, Site } from '../../api.ts'
import { choiceValue, choosePrints, orderAs, registry } from '../../api.ts'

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
  g.removeFromGame(p, p.card.title + ' leaves the game')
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
  const group = { commit: 'Apply order' }
  const remaining = top.slice(), order: Piece[] = []
  while (remaining.length > (mode === 'pickLast' ? 0 : 1)) {
    const prompt = order.length ? 'Which card goes in position ' + (order.length + 1) + '?' : 'Which card goes on top of R&D?'
    const details = {
      group, ...guide,
      fromTop: mode === 'inPlace' ? order.concat(remaining) : top,
      progress: { picked: side === 'corp' ? order.map(p => p.uid) : [], limit: top.length, orderedPrints: order.map(p => p.id) },
    }
    const piece = side === 'corp'
      ? (yield* g.pick(side, prompt, remaining, false, focus, { ...details, purpose: 'order' }))!
      : remaining[yield* choosePrints(side, prompt, remaining, focus, undefined, details)]
    order.push(piece)
    remaining.splice(remaining.indexOf(piece), 1)
    if (mode === 'inPlace') g.corp.deck.splice(0, top.length, ...order, ...remaining)
  }
  return order.concat(remaining)
}

// The decimal string is the original replay identity. Keep the numeric
// amount available in the deciding player's menu even if the label changes.
export const amounts = (max: number, unit = '') =>
  Array.from({ length: max + 1 }, (_, n) => ({ value: String(n), label: n + unit, mode: n }))

const quantity = (unit: string) =>
  function* (g: Game, side: Side, msg: string, max: number, purpose?: Action['pickPurpose']): Flow<number> {
    if (max <= 0) return 0
    return yield* g.choose(side, msg, amounts(max, unit), undefined, purpose)
  }

export const number = quantity('')
export const bid = quantity('₡')
// Nothing public (even credit totals) changes until both bids are locked.
export function* psi(g: Game, p: Piece, stakes: Pick<PsiBid, 'match' | 'differ'>): Flow<boolean> {
  const psiBid = { id: p.id, uid: p.uid, ...stakes }
  const prompt = 'Psi game · Matching bids · ' + stakes.match + ' · Different bids · ' + stakes.differ
  // Keep the original source and amount identities in saved choices.
  const agenda = p.card.type === 'agenda'
  const focus = agenda || p.card.type === 'ice' ? p : undefined
  function* spend(side: Side): Flow<number> {
    const max = Math.min(g.money(side), 2)
    if (!max && p.card.type === 'operation') return 0
    const choices = amounts(max, '₡')
    return yield* g.choose(side, prompt, agenda ? choices.map(c => ({ ...c, value: c.mode })) : choices,
      focus, 'psiBid', { psiBid })
  }
  // Pending bids are part of the private state digest until payment resolves.
  const previous = g.sealedBids
  g.sealedBids = { corp: yield* spend(C) }
  try {
    g.sealedBids.runner = yield* spend(R)
    const { corp, runner } = g.sealedBids
    g.disclose()
    yield* g.fund(C, corp, { receipt: 'included' })
    yield* g.fund(R, runner, { receipt: 'included' })
    const outcome = corp === runner ? 'match' : 'differ'
    g.report(
      { kind: 'psi', id: p.id, uid: p.uid, corp, runner, effect: stakes[outcome] },
      p.card.title + ' · Psi bids ' + outcome + ' · Corp ' + creditText(corp) + ' / Runner ' + creditText(runner),
    )
    return corp !== runner
  } finally {
    g.sealedBids = previous
  }
}

type PickCopy = Pick<PickDetails, 'hint' | 'verb' | 'declineLabel'> & { prompt?: string }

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
  const q = yield* g.pick(
    side,
    copy?.prompt ?? 'Choose a card to install',
    list.filter(
      (t) => g.canInstall(t, discount) && (!server || g.destinations(t).some((s) => s.id === server)),
    ),
    optional,
    source,
    {
      installDiscount: discount, server,
      declineLabel: 'Skip install',
      hint: side === R && discount > 0 && Number.isFinite(discount)
        ? 'Costs shown include the ' + discount + '₡ discount.' : undefined,
      ...copy,
    },
  )
  if (q) yield* g.install(q, server, discount)
  return q
}

// Moving an installed program preserves counters and transfers its static effect.
export function rehostTrojan(p: Piece, host: Piece) {
  if (registry[p.id].suppressHost) {
    if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
    host.marks.suppressHost = (host.marks.suppressHost ?? 0) + 1
  }
  p.host = host
}

export function* installRemote(g: Game, list: Piece[], hint?: string): Flow<Piece | undefined> {
  const destinations = (t: Piece) => g.destinations(t).filter((s) => !central.includes(s.id))
  const q = yield* g.pick(
    C,
    'Install in the root of a remote server?',
    list.filter((t) => root(t) && g.canInstall(t) && destinations(t).length),
    true,
    undefined,
    { installDiscount: 0, hint, declineLabel: 'Skip install' },
  )
  if (!q) return
  yield* g.install(q, yield* g.installDestination(q, 'Choose a remote', destinations(q)))
  return q
}

export const drawWarning = (g: Game, count: number) => () =>
  g.corp.deck.length < count ? g.corp.deck.length + ' left in R&D · drawing ' + count + ' risks defeat' : undefined

export function* modes(
  g: Game,
  p: Piece,
  count: number,
  choices: Record<string, { label: string; effect: Effect; warning?: () => string | undefined }>,
  { first, optional, repeatAfterFirst }: { first?: string; optional?: boolean; repeatAfterFirst?: () => number } = {},
): Flow {
  const entries = Object.entries(choices)
  const taken = new Map<string, number>()
  let limit = Math.min(count, entries.length)
  for (let step = 1; step <= limit; step++) {
    // Draws, installs and their reactions can change the next selection's
    // targets. Recompute warnings without changing legal options or IDs.
    const rows = entries.map(([mode, { label, warning }]) => ({
      mode, label, taken: taken.get(mode) ?? 0,
      warning: taken.has(mode) && !repeatAfterFirst ? undefined : warning?.(),
    }))
    const available = rows.filter(row => repeatAfterFirst || !row.taken)
    const options = available.map(({ mode, label }) => ({
      kind: 'choice' as const, pickPurpose: 'mode' as const, label, mode, [choiceValue]: mode,
    }))
    if (optional) options.push({
      kind: 'choice', pickPurpose: 'mode', label: step === 1 ? 'Skip all' : 'Done', mode: 'done', [choiceValue]: 'done',
    })
    const prompt = step === 1
      ? first ?? (limit === 1 ? 'Choose one effect' : 'Choose what happens first')
      : repeatAfterFirst ? 'Repeat or switch effects'
      : options.length === 1 ? 'Resolve the last effect' : 'Choose a different effect'
    const menu = {
      side: p.owner, phase: 'choice', prompt, focus: p, options,
      effectChoices: { step, limit: repeatAfterFirst && step === 1 ? undefined : limit, rows },
    }
    // No remaining order to decide. Smart advances to the effect itself,
    // preserving optional targets, manual stops and recorded order choices.
    const forced = step > 1 && !optional && options.length === 1
    const next = forced ? g.effectOrder(p.owner, () => 0, () => menu) : undefined
    if (next !== undefined) g.logSelection(p.owner, p.card.title + ' · ' + options[next].label)
    const selected = next ?? (yield menu)
    if (selected === available.length) break
    const row = available[selected]
    taken.set(row.mode, row.taken + 1)
    yield* choices[row.mode].effect(g, p)
    if (repeatAfterFirst && step === 1) limit += repeatAfterFirst()
  }
}

export const draw = (side: Side, n: number): Effect =>
  function* (g) {
    yield* g.draw(side, n)
  }

export const gain = (side: Side, n: number): Effect =>
  function* (g, p) {
    if (side === C && side === p.owner) yield* g.gainFrom(p, n)
    else g.gain(side, n)
  }

export { run, freeRun, runOn, runAt } from './runs.ts'

export const additionalCost = (type: string, payout: number, draws: number): Definition => ({
  canPlay: (g) => g.rig.some((q) => printed(q)?.type === type),
  payExtra: function* (g, p) {
    const q = yield* g.pick(
      R,
      'Trash an installed ' + type,
      g.rig.filter((t) => printed(t)?.type === type),
      false,
      p,
      { purpose: 'trash' },
    )
    if (q) yield* g.trash(q)
  },
  play: function* (g) {
    g.gain(R, payout)
    if (draws) yield* g.draw(R, draws)
  },
})

export const advance = (n: number, details?: { prompt: string; hint: string }): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      C,
      details?.prompt ?? 'Place ' + n + ' advancement counter' + (n === 1 ? '' : 's'),
      g.installed(C).filter(advanceable),
      false,
      p,
      { purpose: 'advance', hint: details?.hint },
    )
    if (q) g.placeAdvancement(q, n, p)
  }

export const actionChange = (g: Game, p: Piece, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
  g.log(other(g.active) + (n > 0 ? ' gains ' : ' loses ') + clickText(Math.abs(n)) + ' next turn · ' + p.card.title)
}

export function* sabotage(g: Game, n: number, detonating?: Piece): Flow {
  const hand: Piece[] = []
  for (let i = 0; i < n; i++) {
    const rest = g.corp.hand.filter((t) => !hand.includes(t))
    if (!rest.length) break
    const remaining = n - i
    const needHQ = Math.min(rest.length, remaining - g.corp.deck.length)
    const q = yield* g.pick(
      C,
      'Sabotage ' + n + ' · Choose cards to trash',
      rest,
      needHQ <= 0,
      undefined,
      {
        purpose: 'trash',
        progress: { picked: hand.map(t => t.uid), limit: Math.min(n, g.corp.hand.length + g.corp.deck.length) },
        hint: needHQ > 0
          ? 'R&D has too few cards. Choose at least ' + needHQ + (i ? ' more' : '') + ' from HQ.'
          : 'Pick from HQ. Any remaining cards come from the top of R&D, unseen.',
        declineLabel: (i ? 'Trash ' + i + ' from HQ + ' : 'Trash ') + remaining + ' from R&D',
      },
    )
    if (!q) break
    hand.push(q)
  }
  const trash = [...hand, ...g.corp.deck.slice(0, n - hand.length)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) trash.unshift(detonating)
  yield* g.trashMany(trash, detonating ? (t) => t === detonating ? R : C : C, 'sabotage')
}

export function* search(g: Game, side: Side, matches: (p: Piece) => boolean, copy?: PickCopy) {
  const card = yield* g.pick(side, copy?.prompt ?? 'Search for a card to reveal', g[side].deck.filter(matches), true, undefined, {
    purpose: 'recover', verb: 'Reveal', declineLabel: 'Shuffle only',
    hint: 'Reveal one and add it to ' + (side === R ? 'your grip' : 'HQ') + '.',
    ...copy,
  })
  if (card) g.move(card, 'other')
  g.shuffle(side)
  if (card) {
    g.revealCards(side, [card])
    g.move(card, 'hand')
  }
  return card
}

// CR 8.7.2–3. The found card is set aside. Install costs and reactions
// (including any draws) must see the already shuffled stack.
export function* searchAndInstall(
  g: Game,
  list: Piece[],
  discount = 0,
  source?: Piece,
  msg = 'Choose a card to install',
): Flow<Piece | undefined> {
  const q = yield* g.pick(
    R,
    msg,
    list.filter((t) => g.canInstall(t, discount)),
    true,
    source,
    { installDiscount: discount, declineLabel: 'Shuffle only' },
  )
  if (q) g.move(q, 'other')
  g.shuffle(R)
  if (q) yield* g.install(q, undefined, discount)
  return q
}

export function* setAsideAccess(g: Game, n: number, secondAccess?: Piece) {
  const set = g.corp.deck.slice(0, n)
  for (const q of set) {
    g.move(q, 'other')
    q.marks.setAsideRD = 1
  }
  if (set.length) g.report({ kind: 'aside', side: set[0].owner, from: 'deck' }, 'Set aside faceup · ' + set.map((q) => q.card.title).join(', '))
  const q = g.run?.flags.onlyAccess ? undefined : yield* g.pick(R, 'Access one of the set-aside cards', set, false, undefined, {
    verb: 'Access',
    hint: secondAccess && set.length > 1
      ? 'A second access costs 1 click. Cards left here shuffle back into R&D.'
      : 'Cards left here shuffle back into R&D.',
  })
  if (q) yield* g.access(q)
  if (secondAccess && g.runner.clicks > 0) {
    const extra = yield* g.pick(
      R,
      'Spend one click to access a second card?',
      set.filter((t) => t !== q && t.zone === 'other'),
      true,
      undefined,
      { verb: 'Access', declineLabel: 'Keep click', hint: 'Cards left here shuffle back into R&D.' },
    )
    if (extra) {
      g.spendClicks(R, 1, secondAccess)
      yield* g.access(extra)
    }
  }
  const rest = set.filter((t) => t.zone === 'other')
  if (rest.length) {
    for (const t of rest) g.move(t, 'deck')
    g.shuffle(C)
  }
}

export const stolen = (g: Game) => !!g.flags.lastSteal

export const trashHand = (prompt: string, payout: Effect): Effect =>
  function* (g, p) {
    if (p.marks.trashedFromHandOrDeck && (yield* g.yes(R, prompt, p)))
      yield* payout(g, p)
  }

export function mark(g: Game) {
  const existing = central.find((id) => g.flags['mark:' + id])
  if (existing) return existing
  const s = g.servers[g.random(3)]
  g.flags['mark:' + s.id] = 1
  g.log('Mark · ' + s.label)
  return s.id
}

export const identifyMark = orderAs(
  g => central.some(id => g.flags['mark:' + id]) ? 'inert' : 'mark',
  function* (g) { mark(g) },
)

export const placePower: Effect = function* (g, p) {
  counter(p, 1, 'power')
  if (registry[p.id].on?.powerAdded) yield* g.emit('powerAdded', p)
}

const chargeCard = (optional: boolean): Effect =>
  orderAs((g) => g.rig.some(c => c.counters.power > 0) ? undefined : optional ? 'unavailable' : 'dormant', function* (g, p) {
    const q = yield* g.pick(
      R,
      'Charge an installed card',
      g.rig.filter((c) => c.counters.power > 0),
      optional,
      p,
    )
    if (q) yield* placePower(g, q)
  })

export const charge = chargeCard(true)
export const chargeOne = chargeCard(false)

export const link = (g: Game) =>
  g.runner.identity.card.link +
  g.mod('link', undefined, R) +
  (g.runner.identity.id === 'hoshiko_shiro_untold_protagonist' && g.runner.identity.marks.face ? 1 : 0)

export function* resolveTrace(g: Game, p: Piece, printed: number, consequence: string): Flow<boolean> {
  g.flags.trace = printed
  yield* g.emit('beforeTrace', p)
  const base = g.flags.trace
  const trace = { id: p.id, uid: p.uid, base, consequence }

  // Preserve the focus, wording and zero-credit stops of saved decisions.
  const focus = p.card.type === 'ice' ? p : undefined
  function* spend(side: Side, corp?: number): Flow<number> {
    const max = g.money(side)
    if (!focus && max <= 0) return 0
    const info = { ...trace, link: link(g), ...(corp !== undefined && { corp }) }
    let prompt = 'Trace ' + (base + (corp ?? 0))
    if (side === R) prompt += focus ? ' vs link ' + info.link : ' vs ' + info.link + ' link'
    prompt += focus ? ' · spend credits' : ' · spend how many credits?'
    return yield* g.choose(side, prompt, amounts(max, '₡'), focus, undefined, { traceBid: info })
  }

  const corp = yield* spend(C)
  yield* g.fund(C, corp, { receipt: 'included' })
  const runner = yield* spend(R, corp)
  yield* g.fund(R, runner, { receipt: 'included' })
  // Payment can trigger reactions. Compare the strengths after they resolve.
  const finalLink = link(g)
  const strength = base + corp
  const resistance = finalLink + runner
  const success = strength > resistance
  const outcome = success ? 'Trace successful' : strength === resistance ? 'Tie · Runner evades' : 'Runner evades'
  g.report(
    { kind: 'trace', ...trace, link: finalLink, corp, runner, success },
    p.card.title + ' · Trace ' + strength + ' vs link ' + resistance + ' · ' + outcome +
      ' · Corp paid ' + creditText(corp) + ' / Runner paid ' + creditText(runner),
  )
  return success
}

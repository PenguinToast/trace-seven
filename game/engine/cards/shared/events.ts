import { creditText } from '../../pieces.ts'
import { centralIds as central } from '../../state.ts'
import type { Action, Side } from '../../../types.ts'
import type { Definition, Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { choosePrints, orderAs, registry } from '../../api.ts'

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

export const hwProg = (p: Piece) => ['program', 'hardware'].includes(p.card.type)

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

export function* select(
  g: Game,
  side: Side,
  msg: string,
  pieces: Piece[],
  n: number,
  optional = true,
  distinct = false,
  purpose?: Action['pickPurpose'],
): Flow<Piece[]> {
  const out: Piece[] = []
  const limit = Math.min(n, distinct ? new Set(pieces.map((t) => t.id)).size : pieces.length)
  while (out.length < n) {
    const q = yield* g.pick(
      side,
      msg,
      pieces.filter((c) => !out.some((o) => (distinct ? o.id === c.id : o === c))),
      optional,
      undefined,
      { purpose, progress: { picked: out.map((t) => t.uid), limit } },
    )
    if (!q) break
    out.push(q)
  }
  return out
}

// Keep copy handles private when the Runner arranges the Corp's deck.
// Cultivate also selects the last card, allowing a stop in manual timing.
export function* arrangeRD(g: Game, side: Side, top: Piece[], focus?: Piece, mode?: 'pickLast' | 'inPlace'): Flow<Piece[]> {
  const remaining = top.slice(), order: Piece[] = []
  while (remaining.length > (mode === 'pickLast' ? 0 : 1)) {
    const prompt = order.length ? 'Which card goes in position ' + (order.length + 1) + '?' : 'Which card goes on top of R&D?'
    const details = {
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
export const psiResult = (corp: number, runner: number) =>
  'Psi bids · Corp ' + creditText(corp) + ' / Runner ' + creditText(runner)

export function* install(
  g: Game,
  side: Side,
  list: Piece[],
  discount = 0,
  optional = true,
  server?: string,
  source?: Piece,
): Flow<Piece | undefined> {
  const q = yield* g.pick(
    side,
    'Choose a card to install',
    list.filter(
      (t) => g.canInstall(t, discount) && (!server || g.destinations(t).some((s) => s.id === server)),
    ),
    optional,
    source,
    { installDiscount: discount, server },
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

export function* installRemote(g: Game, list: Piece[]): Flow<Piece | undefined> {
  const destinations = (t: Piece) => g.destinations(t).filter((s) => !central.includes(s.id))
  const q = yield* g.pick(
    C,
    'Install in the root of a remote server?',
    list.filter((t) => root(t) && g.canInstall(t) && destinations(t).length),
    true,
    undefined,
    { installDiscount: 0 },
  )
  if (!q) return
  yield* g.install(q, yield* g.installDestination(q, 'Choose a remote', destinations(q)))
  return q
}

export function* modes(
  g: Game,
  p: Piece,
  count: number,
  choices: Record<string, { label: string; effect: Effect }>,
): Flow {
  const options = Object.entries(choices).map(([value, mode]) => ({ value, label: mode.label }))
  for (let i = 0; i < count && options.length; i++) {
    const { value } = options.splice(yield* g.choose(p.owner, p.card.title, options, p, 'mode'), 1)[0]
    yield* choices[value].effect(g, p)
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
  canPlay: (g) => g.rig.some((q) => q.card.type === type),
  payExtra: function* (g, p) {
    const q = yield* g.pick(
      R,
      'Trash an installed ' + type,
      g.rig.filter((t) => t.card.type === type),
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

export const advance = (n: number): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      C,
      'Place ' + n + ' advancement counters',
      g.installed(C).filter(advanceable),
      false,
      p,
      { purpose: 'advance' },
    )
    if (q) g.placeAdvancement(q, n, p)
  }

export const actionChange = (g: Game, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
}

export function* sabotage(g: Game, n: number, detonating?: Piece): Flow {
  const hand: Piece[] = []
  for (let i = 0; i < n; i++) {
    const rest = g.corp.hand.filter((t) => !hand.includes(t))
    if (!rest.length) break
    const q = yield* g.pick(
      C,
      'Sabotage · trash from HQ or decline to trash the rest from R&D',
      rest,
      g.corp.deck.length >= n - i,
      undefined,
      { purpose: 'trash' },
    )
    if (!q) break
    hand.push(q)
  }
  const trash = [...hand, ...g.corp.deck.slice(0, n - hand.length)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) trash.unshift(detonating)
  yield* g.trashMany(trash, detonating ? (t) => t === detonating ? R : C : C)
}

export function* search(g: Game, side: Side, matches: (p: Piece) => boolean) {
  const card = yield* g.pick(side, 'Search for a card to reveal', g[side].deck.filter(matches), true, undefined, { purpose: 'recover' })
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
    { installDiscount: discount },
  )
  if (q) g.move(q, 'other')
  g.shuffle(R)
  if (q) yield* g.install(q, undefined, discount)
  return q
}

export function* setAsideAccess(g: Game, n: number, twice = false) {
  const set = g.corp.deck.slice(0, n)
  for (const q of set) {
    g.move(q, 'other')
    q.marks.setAsideRD = 1
  }
  if (set.length) g.report({ kind: 'aside', side: set[0].owner }, 'Set aside faceup · ' + set.map((q) => q.card.title).join(', '))
  const q = g.run?.flags.onlyAccess ? undefined : yield* g.pick(R, 'Access one of the set-aside cards', set)
  if (q) yield* g.access(q)
  if (twice && g.runner.clicks > 0) {
    const extra = yield* g.pick(
      R,
      'Spend one click to access a second card?',
      set.filter((t) => t !== q && t.zone === 'other'),
      true,
    )
    if (extra) {
      g.runner.clicks--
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

export const trashHand = (payout: Effect): Effect =>
  function* (g, p) {
    if (p.marks.trashedFromHandOrDeck && (yield* g.yes(R, 'Use ' + p.card.title + '?', p)))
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
  orderAs((g) => g.rig.some(c => c.counters.power > 0) ? undefined : 'dormant', function* (g, p) {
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
    return yield* g.choose(side, prompt, amounts(max, '₡'), focus, undefined, info)
  }

  const corp = yield* spend(C)
  yield* g.fund(C, corp)
  const runner = yield* spend(R, corp)
  yield* g.fund(R, runner)
  // Payment can trigger reactions. Compare the strengths after they resolve.
  const finalLink = link(g)
  const strength = base + corp
  const resistance = finalLink + runner
  const success = strength > resistance
  const outcome = success ? 'Trace successful' : strength === resistance ? 'Tie · Runner evades' : 'Runner evades'
  g.report(
    { kind: 'trace', ...trace, link: finalLink, corp, runner, success },
    p.card.title + ' · Trace ' + strength + ' vs link ' + resistance + ' · ' + outcome,
  )
  return success
}

import { ask } from '../../ask.ts'
import * as L from '../../logMessages.ts'
import { english, joinMessages, labeled, msg, named, type Message } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { centralIds as central, other } from '../../state.ts'
import type { Action, Side } from '../../../types.ts'
import type { Decision, Definition, Effect, Flow, Game, PickDetails, Piece, Site } from '../../api.ts'
import { promptFields, choiceValue, choosePrints, orderAs, registry } from '../../api.ts'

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
  const remaining = top.slice(), order: Piece[] = []
  while (remaining.length > (mode === 'pickLast' ? 0 : 1)) {
    const prompt = order.length ? msg('Which card goes in position {0}?', order.length + 1) : msg('Which card goes on top of R&D?')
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
  Array.from({ length: max + 1 }, (_, n) => ({ value: String(n), ...labeled(msg('{0}', n + unit)), mode: n }))

const quantity = (unit: string) =>
  function* (g: Game, side: Side, question: Message, max: number, purpose?: Action['pickPurpose']): Flow<number> {
    if (max <= 0) return 0
    return yield* g.choose(side, question, amounts(max, unit), undefined, purpose)
  }

export const number = quantity('')
export const bid = quantity('₡')
// Nothing public (even credit totals) changes until both bids are locked.
export function* psi(g: Game, p: Piece, stakes: { match: Message; differ: Message }): Flow<boolean> {
  const psiBid = { id: p.id, uid: p.uid, match: english(stakes.match), differ: english(stakes.differ),
    matchMessage: stakes.match, differMessage: stakes.differ }
  const prompt = msg('Psi game · Matching bids · {0} · Different bids · {1}', stakes.match, stakes.differ)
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
      { kind: 'psi', id: p.id, uid: p.uid, corp, runner, effect: psiBid[outcome], effectMessage: stakes[outcome] },
      L.source(p.card.title, L.msg(corp === runner ? 'Psi bids match' : 'Psi bids differ'),
        L.text('Corp {credits} / Runner {credits2}', { credits: L.credits(corp), credits2: L.credits(runner) })),
    )
    return corp !== runner
  } finally {
    g.sealedBids = previous
  }
}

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
  const q = yield* g.pick(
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

export function* installRemote(g: Game, list: Piece[], hint?: Message): Flow<Piece | undefined> {
  const destinations = (t: Piece) => g.destinations(t).filter((s) => !central.includes(s.id))
  const q = yield* g.pick(
    C,
    msg('Install in the root of a remote server?'),
    list.filter((t) => root(t) && g.canInstall(t) && destinations(t).length),
    true,
    undefined,
    { installDiscount: 0, hint, declineLabel: 'Skip install' },
  )
  if (!q) return
  yield* g.install(q, yield* g.installDestination(q, msg('Choose a remote'), destinations(q)))
  return q
}

export const drawWarning = (g: Game, count: number) => () =>
  g.corp.deck.length < count ? msg('{0} left in R&D · drawing {1} risks defeat', g.corp.deck.length, count) : undefined

export function* modes(
  g: Game,
  p: Piece,
  count: number,
  choices: Record<string, { label: string; labelMessage: Message; effect: Effect; warning?: () => Message | undefined }>,
  { first, optional, repeatAfterFirst }: { first?: Message; optional?: boolean; repeatAfterFirst?: () => number } = {},
): Flow {
  const modes = Object.keys(choices)
  const taken = new Map<string, number>()
  let limit = Math.min(count, modes.length)
  for (let step = 1; step <= limit; step++) {
    // Draws, installs and their reactions can change the next selection's
    // targets. Recompute warnings without changing legal options or IDs.
    const available = modes.filter(mode => repeatAfterFirst || !taken.has(mode))
    const menu = (): Decision => {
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
    }
    // No remaining order to decide. Smart advances to the effect itself,
    // preserving optional targets, manual stops and recorded order choices.
    const forced = step > 1 && !optional && available.length === 1
    const next = forced ? g.effectOrder(p.owner, () => 0, menu) : undefined
    const selected = next ?? (yield* ask(menu))
    if (selected === available.length) break
    const mode = available[selected]
    if (next !== undefined) g.logSelection(p.owner, L.source(p.card.title, choices[mode].labelMessage))
    taken.set(mode, (taken.get(mode) ?? 0) + 1)
    yield* choices[mode].effect(g, p)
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
      msg('Trash an installed {0}', msg(type)),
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

export const advance = (n: number, details?: { prompt: Message; hint: Message }): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      C,
      details?.prompt ?? (n === 1 ? msg('Place {0} advancement counter', n) : msg('Place {0} advancement counters', n)),
      g.installed(C).filter(advanceable),
      false,
      p,
      { purpose: 'advance', hint: details?.hint },
    )
    if (q) g.placeAdvancement(q, n, p)
  }

export const actionChange = (g: Game, p: Piece, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
  g.log(L.lower(L.line(other(g.active), 'economy', L.changeClicks(other(g.active), n, true), L.card(p.card.title))))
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
    if (!q) break
    hand.push(q)
  }
  const trash = [...hand, ...g.corp.deck.slice(0, n - hand.length)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) trash.unshift(detonating)
  yield* g.trashMany(trash, detonating ? (t) => t === detonating ? R : C : C, 'sabotage')
}

export function* search(g: Game, side: Side, matches: (p: Piece) => boolean, copy?: PickCopy) {
  const card = yield* g.pick(side, copy?.prompt ?? msg('Search for a card to reveal'), g[side].deck.filter(matches), true, undefined, {
    purpose: 'recover', verb: 'Reveal', declineLabel: 'Shuffle only',
    hint: msg('Reveal one and add it to {0}.', side === R ? msg('your grip') : msg('HQ')),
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
  question = msg('Choose a card to install'),
): Flow<Piece | undefined> {
  const q = yield* g.pick(
    R,
    question,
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
  if (set.length) g.report({ kind: 'aside', side: set[0].owner, from: 'deck' }, L.event(L.msg('Set aside faceup'), L.list(set.map(q => q.card.title))))
  const q = g.run?.flags.onlyAccess ? undefined : yield* g.pick(R, msg('Access one of the set-aside cards'), set, false, undefined, {
    verb: 'Access',
    hint: secondAccess && set.length > 1 ? msg('A second access costs {0} click. Cards left here shuffle back into R&D.', 1) : msg('Cards left here shuffle back into R&D.'),
  })
  if (q) yield* g.access(q)
  if (secondAccess && g.runner.clicks > 0) {
    const extra = yield* g.pick(
      R,
      msg('Spend one click to access a second card?'),
      set.filter((t) => t !== q && t.zone === 'other'),
      true,
      undefined,
      { verb: 'Access', declineLabel: 'Keep click', hint: msg('Cards left here shuffle back into R&D.') },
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

export const trashHand = (prompt: Message, payout: Effect): Effect =>
  function* (g, p) {
    if (p.marks.trashedFromHandOrDeck && (yield* g.yes(R, prompt, p)))
      yield* payout(g, p)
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
  if (registry[p.id].on?.powerAdded) yield* g.emit('powerAdded', p)
}

const chargeCard = (optional: boolean): Effect =>
  orderAs((g) => g.rig.some(c => c.counters.power > 0) ? undefined : optional ? 'unavailable' : 'dormant', function* (g, p) {
    const q = yield* g.pick(
      R,
      msg('Charge an installed card'),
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

export function* resolveTrace(g: Game, p: Piece, printed: number, consequenceMessage: Message): Flow<boolean> {
  g.flags.trace = printed
  yield* g.emit('beforeTrace', p)
  const base = g.flags.trace
  const trace = { id: p.id, uid: p.uid, base, consequence: english(consequenceMessage), consequenceMessage }

  // Preserve the focus, wording and zero-credit stops of saved decisions.
  const focus = p.card.type === 'ice' ? p : undefined
  function* spend(side: Side, corp?: number): Flow<number> {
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

  const corp = yield* spend(C)
  yield* g.fund(C, corp, { receipt: 'included' })
  const runner = yield* spend(R, corp)
  yield* g.fund(R, runner, { receipt: 'included' })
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
}

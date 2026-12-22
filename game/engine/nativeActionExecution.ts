import { duringRun, type Option, type Piece } from './api.ts'
import type { Match } from './match.ts'
import type { Side, VirusRemoval } from '../types.ts'
import { def } from './pieces.ts'
import { InvalidPick } from './errors.ts'
import { nativeActions } from './native.ts'
import { buffer, decide } from './nativeActions.ts'

// A selected action first spends its own clicks. The next step is either
// an immediate effect, a play/run, or a resumable payment. Never retain
// the shared buffer across a card callback or a nested transaction.
const basicKinds = { credit: 1, draw: 2, play: 3, run: 4, 'remove-tag': 5, advance: 6, 'trash-resource': 7, purge: 8 }
const steps = ['gain', 'draw', 'play', 'run', 'payTag', 'payAdvance', 'payTrash', 'purge'] as const
export function startBasic(g: Match, side: Side, option: Option) {
  if (!Object.hasOwn(basicKinds, option.kind)) throw Error('Unknown basic action')
  const kind = option.kind as keyof typeof basicKinds
  const pl = g[side]
  const runner = side === 'runner'
  const quoted = option.clickCost ?? 1
  const price = option.creditCost ?? 0
  const draw = kind === 'draw'
  const limit = draw && runner ? g.runnerDrawLimit() : Infinity
  const bonus = draw ? g.mod('basicDraw', pl.identity, side) : 0
  const track = draw && !runner && g.rig.some(p => g.abilitiesOf(p).tracksBasicDraw)
  const draws = g.flags.basicDraw || 0, corpDraws = g.flags['draw:corp'] || 0
  if (!nativeActions) {
    const spend = kind === 'purge' ? 3 : kind === 'play' ? quoted : 1
    const amount = draw ? 1 + bonus : kind === 'credit' || kind === 'advance' ? 1
      : kind === 'remove-tag' || kind === 'trash-resource' ? price : 0
    if (!Number.isInteger(quoted) || quoted > pl.clicks || quoted < 1 || kind !== 'run' && quoted !== spend ||
        !Number.isInteger(amount) || amount < 0 || draw && (!pl.deck.length || limit <= 0) ||
        kind === 'remove-tag' && (!runner || pl.tags <= 0) || kind === 'run' && !runner ||
        runner && (kind === 'advance' || kind === 'purge' || kind === 'trash-resource'))
      throw new InvalidPick('That action is unavailable')
    return { spend, effect: steps[basicKinds[kind] - 1], amount, draws: draws + 1, corpDraws: track ? corpDraws + 1 : 0 }
  }
  const words = buffer(14)
  words[0] = basicKinds[kind]
  words[1] = +runner
  words[2] = pl.clicks
  words[3] = quoted
  words[4] = price
  words[5] = pl.deck.length
  words[6] = limit
  words[7] = pl.tags
  words[8] = bonus
  words[9] = draws
  words[10] = corpDraws
  words[11] = +track
  decide('start', words, 14)
  if (words[12] < 0) throw new InvalidPick('That action is unavailable')
  return { spend: words[3], effect: steps[words[12]], amount: words[13], draws: words[9], corpDraws: words[10] }
}

// A click spent as part of a payment and a click lost to an effect trigger
// different reactions. A multi-click loss is one occurrence for Genetics.
export function clickChange(g: Match, side: Side, amount: number, paid: boolean) {
  const runner = side === 'runner', own = g.active === side, loss = runner && amount < 0
  const running = runner && duringRun(g)
  const trackRun = loss && running && (g.deckIncludes('corp', d => !!d.tracksRunClickLoss) ||
    g.deckIncludes('runner', d => !!d.tracksRunClickLoss) || g.rig.some(t => def(t).tracksRunClickLoss))
  const trackSpend = loss && own && paid && !g.flags.firstClickSpent && g.deckIncludes('corp', d => !!d.onFirstRunnerSpend)
  const eligible = loss && !paid && (!!g.mod('refundLostClick') || g.deckIncludes('runner', d => !!d.mod?.refundLostClick))
  const before = g.flags.actionPhase === 0, balance = g[side].clicks
  const runLoss = g.run?.flags.clickLost || 0, gained = g.flags.gainedRunClick || 0
  const losses = g.flags.clickLoss || 0, repeat = eligible && losses === 1 && !!g.mod('repeatGenetics')
  if (!nativeActions) return {
    balance: balance + amount, early: own && before && paid && amount < 0,
    inRun: loss && !!g.run, runLoss: trackRun ? runLoss - amount : 0,
    firstLoss: loss && running && !g.flags.firstRunClickLost, firstSpend: trackSpend,
    losses: eligible ? losses + 1 : 0, refund: eligible && (!losses || repeat),
    gained: running && amount > 0 ? gained + 1 : 0,
  }
  const words = buffer(18)
  words[0] = balance
  words[1] = amount
  words[2] = +runner
  words[3] = +own
  words[4] = +paid
  words[5] = +before
  words[6] = Number(!!g.run)
  words[7] = +running
  words[8] = +trackRun
  words[9] = runLoss
  words[10] = g.flags.firstRunClickLost || 0
  words[11] = g.flags.firstClickSpent || 0
  words[12] = +trackSpend
  words[13] = +eligible
  words[14] = losses
  words[15] = +repeat
  words[16] = gained
  decide('clicks', words, 18)
  const flags = words[17]
  return {
    balance: words[0], early: !!(flags & 1), inRun: !!(flags & 2), runLoss: flags & 4 ? words[9] : 0,
    firstLoss: !!(flags & 8), firstSpend: !!(flags & 16), losses: flags & 32 ? words[14] : 0,
    refund: !!(flags & 64), gained: flags & 128 ? words[16] : 0,
  }
}

export function poolChange(g: Match, side: Side, amount: number, causedBy?: Side, source?: Piece | string) {
  const previous = g[side].credits, runner = side === 'runner'
  const card = !runner && amount > 0 ? typeof source === 'object' ? source : g.effectSource : undefined
  const self = !!(card && def(card).on?.cardIncome)
  if (!nativeActions) {
    if (runner && amount < 0 && g.flags.freezePool) return
    const balance = Math.max(0, previous + amount)
    const change = balance - previous
    return {
      balance, change, demand: runner && change < 0 && causedBy === 'corp',
      empty: runner && change < 0 && !balance, corpLoss: !runner && change < 0,
      firstIncome: !!card && !g.flags.firstCorpIncome, cardIncome: !!card && !self,
    }
  }
  const words = buffer(9)
  words[0] = previous
  words[1] = amount
  words[2] = +runner
  words[3] = g.flags.freezePool || 0
  words[4] = Number(causedBy === 'corp')
  words[5] = Number(!!card)
  words[6] = g.flags.firstCorpIncome || 0
  words[7] = +self
  decide('pool', words, 9)
  const flags = words[8]
  if (flags < 0) return
  return {
    balance: words[0], change: words[1], demand: !!(flags & 1), empty: !!(flags & 2),
    corpLoss: !!(flags & 4), firstIncome: !!(flags & 8), cardIncome: !!(flags & 16),
  }
}

export function placeCounters(g: Match, target: Piece, amount: number) {
  const value = target.counters.advancement || 0
  const installed = target.zone === 'installed'
  const root = target.server && !target.host && target.card.type !== 'ice'
  const key = 'advancedRoot:' + target.server
  const tracks = !!root && !g.flags[key] && g.deckIncludes('corp', d => !!d.firstRootAdvanceIncome)
  if (!nativeActions) {
    target.counters.advancement = value + amount
    const placement = amount > 0 && installed
    return { placement, reward: placement && tracks }
  }
  const words = buffer(10)
  words[0] = value
  words[1] = amount
  words[2] = +installed
  words[3] = Number(!!target.server)
  words[4] = Number(!!target.host)
  words[5] = Number(target.card.type === 'ice')
  words[6] = g.flags[key] || 0
  words[7] = +tracks
  decide('advancement', words, 10)
  target.counters.advancement = words[0]
  return { placement: !!words[8], reward: !!words[9] }
}

export function virusRemoval(cards: Piece[]) {
  const removed: VirusRemoval[] = []
  const length = 1 + cards.length * 2
  const words = buffer(length)
  for (let i = 0; i < cards.length; i++) {
    const p = cards[i]
    words[1 + i * 2] = p.counters.virus || 0
    words[2 + i * 2] = Number(!!(p.host?.faceup && def(p.host).protectsVirus))
  }
  decide('purge', words, length)
  for (let i = 0; i < cards.length; i++) {
    const amount = words[2 + i * 2]
    if (!amount) continue
    const card = cards[i]
    removed.push({ uid: card.uid, amount })
    card.counters.virus = words[1 + i * 2]
  }
  return { removed, total: words[0] }
}

// Every active copy observes only the clicks spent while it was in play.
// Apply each refund before beginning the transaction it may help pay for.
export function actionRefunds(g: Match, side: Side, kind: string, cost: number) {
  const rows = []
  for (const card of g.activeCards(side)) {
    const refund = def(card).repeatActionRefund
    if (!refund || card.marks.actionRefundTurn === g.serial) continue
    const key = 'clicksSpent:' + card.uid + ':' + kind
    rows.push({ card, key, spent: g.flags[key] || 0, ...refund })
  }
  if (!rows.length) return
  if (nativeActions) {
    const length = 1 + 3 * rows.length
    const words = buffer(length)
    words[0] = cost
    for (let i = 0; i < rows.length; i++) {
      words[1 + i * 3] = rows[i].spent
      words[2 + i * 3] = rows[i].threshold
      words[3 + i * 3] = rows[i].clicks
    }
    decide('refunds', words, length)
    for (let i = 0; i < rows.length; i++) {
      rows[i].spent = words[1 + i * 3]
      rows[i].clicks = words[3 + i * 3]
    }
  } else for (const row of rows) {
    row.spent += cost
    if (row.spent < row.threshold) row.clicks = 0
  }
  for (const { card, key, spent, clicks } of rows) {
    g.flags[key] = spent
    if (!clicks) continue
    card.marks.actionRefundTurn = g.serial
    g.changeClicks(side, clicks, card)
  }
}

export function recordAction(g: Match, kind: string, target?: Piece) {
  const f = g.flags, key = 'action:' + kind
  let repeat = f[key] || 0, count = f.actions || 0, distinct = f.distinct || 0
  const ability = kind.startsWith('ability:')
  let expend = Number(kind === 'expend'), resource = Number(target?.card.type === 'resource')
  if (nativeActions) {
    const words = buffer(6)
    words[0] = repeat
    words[1] = count
    words[2] = distinct
    words[3] = expend
    words[4] = +ability
    words[5] = resource
    decide('finish', words, 6)
    repeat = words[0]
    count = words[1]
    distinct = words[2]
    expend = words[3]
    resource = words[5]
  } else {
    if (++repeat === 1) distinct++
    count++
    resource = ability ? resource : 0
  }
  f.acted = 1
  g.distinctAction = undefined
  f.actionRepeat = f[key] = repeat
  f.actions = count
  if (repeat === 1) f.distinct = distinct
  f.expend = expend
  f.resourceAction = resource
}

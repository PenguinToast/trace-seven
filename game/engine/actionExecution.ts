import { duringRun, type Option, type Piece } from './api.ts'
import type { Match } from './match.ts'
import type { Side } from '../types.ts'
import { def } from './pieces.ts'
import { InvalidPick } from './errors.ts'

// A selected action first spends its own clicks. The next step is either
// an immediate effect, a play/run, or a resumable payment.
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
  return {
    balance: balance + amount, early: own && before && paid && amount < 0,
    inRun: loss && !!g.run, runLoss: trackRun ? runLoss - amount : 0,
    firstLoss: loss && running && !g.flags.firstRunClickLost, firstSpend: trackSpend,
    losses: eligible ? losses + 1 : 0, refund: eligible && (!losses || repeat),
    gained: running && amount > 0 ? gained + 1 : 0,
  }
}

export function poolChange(g: Match, side: Side, amount: number, causedBy?: Side, source?: Piece | string) {
  const previous = g[side].credits, runner = side === 'runner'
  const card = !runner && amount > 0 ? typeof source === 'object' ? source : g.effectSource : undefined
  const self = !!(card && def(card).on?.cardIncome)
  if (runner && amount < 0 && g.flags.freezePool) return
  const balance = Math.max(0, previous + amount)
  const change = balance - previous
  return {
    balance, change, demand: runner && change < 0 && causedBy === 'corp',
    empty: runner && change < 0 && !balance, corpLoss: !runner && change < 0,
    firstIncome: !!card && !g.flags.firstCorpIncome, cardIncome: !!card && !self,
  }
}

export function placeCounters(g: Match, target: Piece, amount: number) {
  const value = target.counters.advancement || 0
  const installed = target.zone === 'installed'
  const root = target.server && !target.host && target.card.type !== 'ice'
  const key = 'advancedRoot:' + target.server
  const tracks = !!root && !g.flags[key] && g.deckIncludes('corp', d => !!d.firstRootAdvanceIncome)
  target.counters.advancement = value + amount
  const placement = amount > 0 && installed
  return { placement, reward: placement && tracks }
}

export function actionRefunds(g: Match, side: Side, kind: string, cost: number) {
  const rows = []
  for (const card of g.activeCards(side)) {
    const refund = def(card).repeatActionRefund
    if (!refund || card.marks.actionRefundTurn === g.serial) continue
    const key = 'clicksSpent:' + card.uid + ':' + kind
    rows.push({ card, key, spent: g.flags[key] || 0, ...refund })
  }
  if (!rows.length) return
  for (const row of rows) {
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
  if (++repeat === 1) distinct++
  count++
  resource = ability ? resource : 0
  f.acted = 1
  g.distinctAction = undefined
  f.actionRepeat = f[key] = repeat
  f.actions = count
  if (repeat === 1) f.distinct = distinct
  f.expend = expend
  f.resourceAction = resource
}

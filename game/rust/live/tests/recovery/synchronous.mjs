// Inline settlement probes are real positions, but never reached a menu.
// Use the original private-board links and verify every full TS receipt
// before retaining compact, independently reproducible consequences.
import assert from 'node:assert/strict'
import { position } from '../../../../tests/recovery/continuation.mjs'
import { settleActivity } from '../../../../engine/effects.ts'
import { restoreBoard } from '../../../../engine/restore/engineState.ts'
import { PositionLinks } from '../../../../engine/restore/positionLinks.ts'
import { projectFacts } from '../../../../engine/observables.ts'
import { validateProgress } from '../../../../engine/restore/progressSchema.ts'

// Bind each TS continuation to the corresponding native instruction.
// The listed offsets are after the side effects already committed in the
// archived board (e.g. drawing from Wyldside, scoring Hostile Takeover).
const ability = (id, completed, indices) => indices.map(index => [index, { ability: id, completed }])
const after = (event, ...indices) => indices.map(index => [index, { event, completed: 1 }])
export const continuations = [
  ...ability(0, 0, [
    487, 494, 512, 514, 517, 717, 721, 768, 1028, 1030, 1038,
    1087, 1090, 1606, 1622, 1638, 1657, 1671, 1690, 1709,
  ]),
  ...ability(1, 0, [557, 1676, 1682]),
  ...ability(0, 1, [740, 1623]),
  ...[564, 760, 1079, 1092, 1624, 1711].map(index => [index, { play: true, completed: 1 }]),
  ...[571, 1611, 1677].map(index => [index, { event: 'Activated', completed: 0 }]),
  [1052, { event: 'FirstPlayOfTitle', completed: 0 }],
  ...after('Purged', 502),
  ...after('PowerAdded', 525),
  ...after('Scored', 558, 735),
  ...after('TurnStarted', 728, 1027, 1102),
  ...after('Installed', 1569),
  ...after('DiscardEnded', 1574),
  ...after('Played', 1604, 1813),
  ...after('RunnerPoolEmptied', 1609),
  ...after('Accessed', 1617),
  ...after('FirstCentralSuccess', 1626),
  ...after('Emptied', 1662, 1710),
  ...after('TurnEnded', 1814),
].sort(([left], [right]) => left - right)

// The payment already removed the source and reset its counters. Bind
// the original pre-trash amount from the continuation, never the oracle
// balance delta (which may be capped by the opponent's remaining credits).
export const cashouts = [
  [1106, 'advancement'], [1108, 'advancement'],
  [1596, 'credits'], [1598, 'credits'], [1599, 'power'],
  [1684, 'power'], [1696, 'credits'],
].map(([i, counter]) => [i, { counter, completed: 0 }])

// A trigger, payment or prior selection may have left a single primitive
// or a continuation with references into the recorded inventory. Use the
// original TS activity's next instruction, without replaying the cost.
const pending = (...Pending) => ({ committed: { Pending } })
const corp = Corp => ({ Corp })
const order = Orders => corp({ Orders })
export const interruptedSettlements = [
  [485, pending(order('ShuffleOneFromHq'))],
  [490, pending({ Tag: 1 })],
  [498, pending({ Runner: 'JackOut' })],
  [500, pending(corp({ ToHq: 'Recover' }))],
  [529, pending(corp('EndRun'))],
  [535, { ...pending({ Gain: 2 }, { Draw: 1 }), sources: 2 }],
  [536, pending(order({ RevealToStack: { count: 1, shuffle: true } }))],
  [537, { committed: 'AdvanceLocal' }],
  [540, pending({ Tag: 2 })],
  [541, { committed: { Encounter: 't' }, run: true }],
  [542, { instruction: { Ability: 0 }, completed: 0, run: true }],
  [549, pending(order('PreventBreaking'))],
  [554, pending(corp('EndRun'))],
  [576, pending(corp('EndRun'))],
  [741, { committed: 'AttachAfterRez' }],
  [747, { committed: 'AttachAfterRez' }],
  [749, pending({ UnpreventableDamage: ['Meat', 2] }, corp('EndRun'))],
  [751, pending(corp('EndRun'))],
  [757, pending({ Tag: 1 })],
  [762, pending(corp('EndRun'))],
  [766, { committed: 'Credit' }],
  [1025, pending({ Resolve: 'Activated' }, 'LoseAllCredits', 'RemoveAllTags')],
  [1035, { counter: 'virus', completed: 0 }],
  [1048, { committed: 'QuotedAmount' }],
  [1064, { committed: 'InstallBenefit' }],
  [1067, { counter: 'advancement', completed: 0 }],
  [1075, { committed: { Encounter: 't' }, run: true }],
  [1076, pending('DiscardExcessGrip')],
  [1082, pending({ Tag: 1 })],
  [1112, pending(order('ChooseAmount'))],
  [1115, pending(corp('EndRun'))],
  [1116, pending({ OptionalDraw: 1 })],
  [1571, { committed: 'Trace' }],
  [1591, { committed: 'TrashInspected' }],
  [1593, pending(corp('EndRun'))],
  [1618, { committed: 'TrashTarget' }],
  [1620, { committed: 'BreakerSearch' }],
  [1625, pending('MarkUsed', 'DelayUntilTurnEnd', { GainClicks: 1 })],
  [1639, pending({ ShuffleDeck: 'corp' })],
  [1641, pending({ ShuffleDeck: 'corp' })],
  [1642, { counter: 'advancement', completed: 0 }],
  [1656, { committed: 'CashOut' }],
  [1658, pending(corp({ TrashHost: 'runner' }))],
  [1659, pending(corp({ BottomFromArchives: { count: 1, optional: false } }))],
  [1668, { committed: 'InstallSeveral' }],
  [1673, pending(corp('EndRun'))],
  [1687, pending({ Runner: 'InstallProgramFromHeap' })],
  [1695, pending(corp({ Batch: { RecycleAgendas: 3 } }))],
  [1705, pending(corp('EndRun'))],
  [1708, pending(corp({ SelectCards: 'BottomHq' }))],
  [1713, { committed: 'InstallBenefit' }],
  [1812, { committed: 'AttachInstalled' }],
  [1815, { committed: { AfterSubject: { event: 'IceRezzed', target: 'ice', completed: 1 } } }],
  [1823, pending({ Gain: 2 })],
  [1836, pending(corp('EndRun'))],
]

export function synchronous(item, index, expected, material, hash, resume, menu) {
  const { owner, progress, image, facts } = item.settlement
  const links = new PositionLinks()
  links.index(progress)
  const game = restoreBoard(image, projectFacts(facts), item.match, links)
  const state = links.read(progress)
  validateProgress(owner, state)
  const before = material(game)
  const activeRun = game.run && !game.run.ended
  let turn
  try {
    turn = settleActivity({ owner, state }).next()
  } catch (error) {
    if (!game.winner || typeof error !== 'symbol') throw error
    turn = { done: true }
  }
  if (turn.done) assert.equal(turn.value, undefined)
  const next = turn.done ? null : turn.value
  if (next) game.current = next
  const receipt = position(game, next)
  assert.deepEqual(expected, { settled: receipt })
  const delta = Object.fromEntries(Object.entries(material(game)).filter(
    ([key, value]) => JSON.stringify(before[key]) !== JSON.stringify(value)
  ))
  let stop
  if (activeRun && game.run?.ended && resume.committed) {
    const outcomes = game.transcript.project('runner').events.filter(e => e.kind === 'run' && e.outcome)
    assert.equal(outcomes.length, 1, String(index))
    stop = outcomes[0].outcome
    assert.equal(stop.server, game.run.server)
  }
  assert.ok(Object.keys(delta).length || next || stop)
  const initial = hash(Object.entries(before).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
  const actions = next && menu(next)
  if (index === 1048) {
    assert.deepEqual(actions.map(a => a.value), ['damage', 'agenda'])
    for (const a of actions) a.value = a.value === 'damage'
  }
  if (index === 1687) {
    // CR 1.15.2e and 1.16.4b. Installing an eligible card from the heap
    // is mandatory under current rules even on a resumed pre-pool-6 game.
    assert.equal(actions.at(-1).mode, 'decline')
    actions.pop()
    assert.ok(actions.length && actions.every(a => a.kind === 'select'))
  }
  if ([1639, 1641, 1823].includes(index)) {
    // TS isolated settlement stops before the checkpoint for deleting
    // empty remotes. Native settlement performs that checkpoint as well.
    assert.ok(!next && !delta.servers)
    assert.deepEqual(before.servers.slice(3), [['remote1', [], []]])
    delta.servers = before.servers.slice(0, 3)
  }
  return { index, owner: owner.card ?? '@' + owner.mechanic, resume, receipt, initial, delta, stop,
    next: next ? [next.side, next.phase, actions] : undefined,
  }
}

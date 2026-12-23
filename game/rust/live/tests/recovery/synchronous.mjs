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

export function synchronous(item, index, expected, material, hash, resume) {
  const { owner, progress, image, facts } = item.settlement
  const links = new PositionLinks()
  links.index(progress)
  const game = restoreBoard(image, projectFacts(facts), item.match, links)
  const state = links.read(progress)
  validateProgress(owner, state)
  const before = material(game)
  const turn = settleActivity({ owner, state }).next()
  assert.ok(turn.done && turn.value === undefined)
  const receipt = position(game, null)
  assert.deepEqual(expected, { settled: receipt })
  const delta = Object.fromEntries(Object.entries(material(game)).filter(
    ([key, value]) => JSON.stringify(before[key]) !== JSON.stringify(value)
  ))
  assert.ok(Object.keys(delta).length)
  const initial = hash(Object.entries(before).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
  return { index, owner: owner.card, resume, receipt, initial, delta }
}

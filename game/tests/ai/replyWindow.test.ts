import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { drawSlot, pileValues, reply, windowExposure } from '../../ai/corp/replyWindow.ts'
import { add, fixture } from '../rulings/rigCases.ts'

function board(top: string[]) {
  const g = fixture()
  g.active = 'corp'
  g.corp.deck.length = 0
  for (const zone of ['hand', 'deck'] as const) {
    add(g, 'offworld_office', zone)
    for (let i = 0; i < 3; i++) add(g, 'hedge_fund', zone)
  }
  const v = g.project('corp')
  v.decklist = { offworld_office: 2, hedge_fund: 6 }
  return { ...context(v, 'hard', {}, {}), rd: top }
}

test('Split the first turn and resample HQ after a known R&D prize moves into the hand', () => {
  const x = board(['offworld_office', 'hedge_fund'])
  const corp = { ...x.v.corp, hand: [...x.v.corp.hand, drawSlot(x, 0)], deck: x.v.corp.deck - 1 }
  const next = { ...x, v: { ...x.v, corp }, rd: x.rd.slice(1) }
  const result = windowExposure([reply(x, 0), reply(next, 1)], pileValues(x)!)
  // One R&D run and three HQ runs, then four runs on the larger HQ.
  // Only the original HQ prize can add points on the second turn.
  const first = 1 - (3 / 4) ** 3, second = 1 - (4 / 5) ** 4
  assert.deepEqual(result.route.map(r => r.rd), [1, 0])
  assert.ok(Math.abs(result.hq - 4 * (first + (1 - first) * second)) < 1e-10)
  assert.ok(Math.abs(result.points - 2 * (1 + first + 0.8 * (1 - first) * second)) < 1e-10)
})

test('An overlapping R&D breach adds only the previously unseen fraction after the mandatory draw', () => {
  const x = board(['hedge_fund'])
  const turns = [2.5, 2, 2].map((rd, top) => ({
    top, hand: [], cash: 0, win: 0, attacks: [{ hq: 0, rd }],
  }))
  const result = windowExposure(turns, pileValues(x)!)
  // Beyond the known miss, two points are spread across three slots.
  // The middle turn adds half a slot. The final turn uncovers the last.
  assert.equal(result.rd, 4)
  assert.ok(Math.abs(result.points - (1.5 + 0.8 * 0.5 + 0.8 ** 2) * 2 / 3) < 1e-10)
})

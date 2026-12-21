import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { accessObservations, type Observation } from '../../ai/runner/accessObservations.ts'
import { unknownAgendaHit } from '../../ai/runner/closing.ts'
import { accessDamage } from '../../ai/runner/targets.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

const prize = 'project_atlas', risk = 'snare', blank = 'hedge_fund'
const copies = (id: string, n = 1) => ({ id, n })
const blind = (p: number) => ({ id: prize, blind: true, p })
function complete(rows: Iterable<Observation | undefined>) {
  return Array.from(rows, row => { assert.ok(row); return row })
}
const names = (r: Observation) => r.cards.map(f => f.id)

test('R&D preserves known depths. One surprise cannot strike twice or move ahead of the known top', () => {
  const g = fixture()
  g.corp.deck.length = 0
  for (const id of [risk, blank, prize, blank]) add(g, id, 'deck')
  const x = { ...context(g.project('runner'), 'hard', {}, { [prize]: 1, [risk]: 1, [blank]: 2 }),
    rd: [blank, '', blank] }
  const rows = complete(accessObservations(x, x.server('rd')!, 4, [], [copies(prize)], [copies(risk)]))
  assert.deepEqual(rows.map(r => [r.probability, names(r)]), [
    [0.5, [blank, prize, blank, risk]], [0.5, [blank, risk, blank, prize]],
  ])
})

test('Knowing an HQ card does not let the Runner choose it. Identical prints reveal no source slot', () => {
  const g = fixture()
  g.corp.deck.length = 0
  for (const id of [prize, prize, risk]) add(g, id)
  const initial = context(g.project('runner'), 'hard', {}, { [prize]: 2, [risk]: 1 })
  const x = { ...initial, opponent: { ...initial.opponent!, held: [prize] } }
  const rows = complete(accessObservations(x, x.server('hq')!, 2, [blind(1 / 3)], [copies(prize)], [copies(risk)]))
  const both = rows.filter(r => r.cards.every(t => t.id === prize))
  assert.equal(both.reduce((a, r) => a + r.probability, 0), 1 / 3)
  assert.deepEqual(both[0].cards, both[1].cards)
  assert.equal(rows.filter(r => r.cards[0].id === risk).reduce((a, r) => a + r.probability, 0), 1 / 3)
})

test('The only concealed ice cannot also be in R&D. A likely remote score reduces multiaccess odds', () => {
  const g = fixture()
  const f = put(g, prize, 'new')
  put(g, 'ice_wall', f.server)
  add(g, prize, 'deck')
  add(g, 'urtica_cipher', 'deck')
  const x = context(g.project('runner'), 'hard', {}, { [prize]: 2, ice_wall: 1, urtica_cipher: 1, [blank]: 8 })
  const s = x.server('rd')!, hit = unknownAgendaHit(x, s)
  const rows = complete(accessObservations(x, s, 3, [blind(hit(1))], [copies(prize, 2)],
    [copies('ice_wall'), copies('urtica_cipher'), copies(blank, 8)]))
  assert.ok(rows.every(r => !names(r).includes('ice_wall')))
  const p = rows.reduce((sum, r) => sum + Number(names(r).includes(prize)) * r.probability, 0)
  assert.ok(Math.abs(p - hit(3)) < 1e-12)
})

test('The same advanced slot can pay points or deal damage. Exposure settles which', () => {
  const g = fixture()
  const trap = 'project_junebug'
  const f = put(g, trap, 'new')
  f.counters.advancement = 2
  const x = context(g.project('runner'), 'hard', {})
  const site = x.server(f.server!)!
  const read = () => complete(accessObservations(x, site, 1, [blind(0.75)], [copies(prize)], [copies(trap)]))
  assert.deepEqual(read().map(r => [r.probability, accessDamage(x, r.cards[0].id!, r.cards[0])]),
    [[0.75, 0], [0.25, 4]])
  site.root[0].seenId = trap
  assert.deepEqual(read().map(names), [[trap]])
})

test('Archives reveals every card before access. Hidden discards are legal multiset replies regardless of their odds', () => {
  const g = fixture()
  for (let i = 0; i < 12; i++) add(g, blank, 'discard').faceup = true
  for (const id of [blank, prize, 'shock']) add(g, id, 'discard').faceup = false
  const x = context(g.project('runner'), 'hard', {})
  x.v.corp.discard[2].seenId = blank
  const rows = complete(accessObservations(x, x.server('archives')!, 15, [], [copies(prize)], [copies('shock', 2)]))
  assert.ok(rows.every(r => r.probability === 1 && r.cards.length === 15))
  assert.deepEqual(rows.map(r => names(r).slice(13)), [[prize, 'shock'], ['shock', 'shock']])
})

test('An incomplete title inventory or oversized blind breach cannot certify an uneventful access', () => {
  const g = fixture()
  const f = put(g, prize, 'new')
  const x = context(g.project('runner'), 'hard', {})
  assert.equal([...accessObservations(x, x.server(f.server!)!, 1, [blind(0.9)], [copies(prize)], [])].at(-1), undefined)
  assert.deepEqual([...accessObservations(x, x.server('rd')!, 6, [], [], [copies(blank, 8)])], [undefined])
})

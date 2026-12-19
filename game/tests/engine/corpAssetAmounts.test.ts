import assert from 'node:assert/strict'
import test from 'node:test'
import type { Decision } from '../../engine/api.ts'
import { english } from '../../engine/messages.ts'
import { add, exercise, fixture, install, live, pick, use } from '../rulings/corpRulingsHelpers.ts'

function suggested(d: Decision, expected: number, preview?: string) {
  const selected = d.options.filter(o => o.amountOffer?.preferred)
  assert.deepEqual(selected.map(o => o.mode), [expected])
  if (preview) assert.equal(english(selected[0].amountOffer!.preview!), preview)
  return d.options.indexOf(selected[0])
}

test('Shi.Kyū suggests just over the public grip count when affordable and keeps both Runner answers', () => {
  for (const credits of [5, 9]) {
    const g = fixture(), p = add(g, 'shi_kyu', 'discard')
    g.corp.credits = credits
    const n = credits === 5 ? 1 : 6
    exercise(g.access(p), d => d.side === 'corp'
      ? suggested(d, n, 'Pay ' + n + '₡ · ' + n + ' net damage / −1 agenda point')
      : pick(d, n === 1 ? /net damage/ : /score area/))
    assert.equal(g.corp.credits, credits - n)
    assert.equal(g.runner.points, n === 1 ? 0 : -1)
    assert.equal(g.runner.hand.length, n === 1 ? 4 : 5)
  }
})

test('Alexa Belsky counts protected cards in HQ without wasting an odd or excess credit', () => {
  for (const [size, preferred, paid] of [[0, 0, 0], [2, 4, 4], [5, 6, 3]]) {
    const g = fixture(), p = live(g, 'alexa_belsky')
    g.corp.hand.length = size
    g.runner.credits = 7
    use(g, p, d => {
      suggested(d, preferred, 'Pay ' + preferred + '₡ · HQ · Keep ' + preferred / 2)
      return pick(d, String(paid))
    })
    assert.equal(g.corp.hand.length, Math.floor(paid / 2))
    assert.equal(g.runner.credits, 7 - paid)
    assert.equal(p.zone, 'discard')
  }
})

test('Sealed Vault can store the pool remaining after the one-credit activation fee', () => {
  const g = fixture(), p = live(g, 'sealed_vault')
  g.corp.credits = 9
  use(g, p, d => suggested(d, 8, 'Place 8₡'))
  assert.equal(p.counters.credit, 8)
  assert.equal(g.corp.credits, 0)
})

test('Reconstruction Contract offers all the counters set aside when trashed', () => {
  const g = fixture(), p = live(g, 'reconstruction_contract')
  const target = install(g, 'project_atlas', 'new')
  p.counters.advancement = 5
  use(g, p, d => d.prompt === 'Advancement counters' ? suggested(d, 5) : pick(d, target))
  assert.equal(p.zone, 'discard')
  assert.equal(target.counters.advancement, 5)
})

test('Anson Rose meets the break restriction on Akhet and conserves counters for future rezzes', () => {
  for (const [id, start, boost, transfer] of [
    ['akhet', 1, false, 2], ['akhet', 3, false, 0], ['ice_wall', 0, false, 1],
    ['asteroid_belt', 0, false, 0], ['vanilla', 0, false, 0], ['vanilla', 0, true, 1],
  ] as const) {
    const g = fixture(), p = live(g, 'anson_rose'), ice = install(g, id, 'rd')
    if (boost) live(g, 'isaac_liberdade', 'rd')
    p.counters.advancement = 6
    ice.counters.advancement = start
    exercise(g.rez(ice, Infinity), d => suggested(d, transfer))
    assert.equal(p.counters.advancement, 6 - transfer)
    assert.equal(ice.counters.advancement, start + transfer)
  }
})

test('Reduced Service counts existing power when suggesting a tax above the visible Runner pool', () => {
  for (const cold of [false, true]) {
    const g = fixture(), p = install(g, 'reduced_service', 'rd')
    if (cold) live(g, 'cold_site_server', 'rd').counters.power = 1
    g.runner.credits = 4
    g.corp.credits = 5
    p.counters.power = 1
    const n = cold ? 1 : 2
    exercise(g.rez(p, Infinity), d => suggested(d, n, 'Pay ' + n + '₡ · Run cost +' + (cold ? 5 : 6) + '₡'))
    assert.equal(g.corp.credits, 5 - n)
    assert.equal(p.counters.power, 1 + n)
    assert.equal(g.runFee('rd'), cold ? 5 : 6)
  }
})

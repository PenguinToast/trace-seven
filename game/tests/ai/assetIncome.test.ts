import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

function advance(credits: number, clicks = 3, active = false) {
  const g = fixture()
  const agenda = put(g, 'stoke_the_embers', 'new')
  const workers = (active ? rez : put)(g, 'wage_workers', 'new')
  const prototype = rez(g, 'working_prototype', 'new')
  prototype.counters.power = 4
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  const memory: Memory = {}
  const keys: string[] = []
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    const key = choose(v, 'hard', memory, { sure_gamble: 3 })
    const i = v.actions.findIndex(a => a.key === key)
    keys.push(v.actions[i].kind)
    return i
  })
  return { scored: agenda.zone === 'scored', rezzed: workers.rezzed, keys }
}

test('A funded third advance refunds the fourth click instead of cashing out an asset', () => {
  const result = advance(6)
  assert.equal(result.scored, true)
  assert.deepEqual(result.keys.slice(0, 6), ['rez', 'advance', 'advance', 'advance', 'advance', 'score'])
  assert.equal(advance(4, 3, true).scored, true)
  assert.equal(advance(5).keys[0], 'ability')
  assert.equal(advance(6, 2).rezzed, false)
})

test('Optional start draws share the space left in HQ after reserving the mandatory draw', () => {
  function openTurn(level: 'easy' | 'medium' | 'hard', hand: number, ...assets: string[]) {
    const g = fixture()
    g.active = 'corp'
    for (let i = 0; i < hand; i++) add(g, 'hedge_fund')
    for (const id of assets) rez(g, id, 'new')
    const m: Memory = {}
    play(g['beginTurn']('corp', g.corp), d => {
      if (d.side !== 'corp') return next(d)
      const previous = g['current']
      g['current'] = d
      const v = g.project('corp')
      g['current'] = previous
      const key = choose(v, level, m, level === 'hard' ? { sure_gamble: 3 } : undefined)
      return v.actions.findIndex(a => a.key === key)
    })
    return g.corp.hand.length
  }
  for (const level of ['easy', 'medium', 'hard'] as const) {
    assert.equal(openTurn(level, 3, 'federal_fundraising', 'csr_campaign'), 5)
    assert.equal(openTurn(level, 4, 'federal_fundraising'), 5)
    assert.equal(openTurn(level, 4, 'csr_campaign'), 5)
    assert.equal(openTurn(level, 2, 'federal_fundraising', 'csr_campaign'), 5)
  }
})

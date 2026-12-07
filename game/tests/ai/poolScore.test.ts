import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

function attempt(credits: number, facedown = true, clicks = 3) {
  const g = fixture()
  const engine = put(g, 'phat_gioan_baotixita', 'new')
  const target = add(g, 'longevity_serum')
  add(g, 'moon_pool')
  add(g, 'fujii_asset_retrieval')
  add(g, 'fujii_asset_retrieval', 'discard').faceup = !facedown
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  const m: Memory = {}
  const actions: string[] = []
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    const key = choose(v, 'hard', m, { sure_gamble: 3 })
    const i = v.actions.findIndex(a => a.key === key)
    actions.push(v.actions[i].kind)
    return i
  })
  return { agenda: target.zone, engine: engine.zone, actions }
}

test('Hard installs a recycling asset from HQ to finish an agenda without replacing another asset', () => {
  const result = attempt(4)
  assert.equal(result.agenda, 'scored')
  assert.equal(result.engine, 'installed')
  assert.deepEqual(result.actions.slice(0, 4), ['play', 'play', 'rez', 'ability'])
  assert.equal(attempt(3).agenda, 'hand')
  assert.equal(attempt(4, false).agenda, 'hand')
  assert.equal(attempt(4, true, 2).agenda, 'hand')
})

import test from 'node:test'
import assert from 'node:assert/strict'
import { add, board, exercise, install, live, pass, pick, scored, step, yes } from '../rulings/legacyBoardHelpers.ts'
import { reopen } from './restore.ts'

test('Overseer Matrix can skip the remaining Clan Vengeance tags after paying for one, even after a restore', () => {
  const g = board(), clan = install(g, 'clan_vengeance')
  live(g, 'overseer_matrix', 'hq')
  clan.counters.power = 3
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
  step(g, 'keep')
  step(g, 'keep')
  step(g, 'continue')
  step(g, 'ability', clan)
  assert.equal(g.corp.hand.length, 0)
  g.apply('corp', g.project('corp').actions.find(o => o.answer)!.key)
  assert.equal(g.runner.tags, 1)
  const skip = g.project('corp').actions.find(o => o.mode === 'skip-trashes')!
  const copy = reopen(g)
  for (const game of [g, copy]) {
    game.apply('corp', skip.key)
    assert.equal(game.project('runner').phase, 'action')
    assert.equal(game.runner.tags, 1)
    assert.equal(game.corp.credits, 29)
    exercise(game.trashMany([add(game, 'ice_wall')], 'runner'), yes)
    assert.equal(game.runner.tags, 2)
    assert.equal(game.corp.credits, 28)
  }
})

test('Declining or exhausting the available credits stops the tag offers for just that trash batch', () => {
  for (const pay of [0, 1, 3]) {
    const g = board()
    live(g, 'overseer_matrix', 'hq')
    g.corp.credits = pay || 2
    let offers = 0
    exercise(g.trashMany(Array.from({ length: 3 }, () => add(g, 'ice_wall')), 'runner'), d => {
      offers++
      return pay ? yes(d) : d.options.findIndex(o => o.mode === 'skip-trashes')
    })
    assert.equal(offers, pay || 1)
    assert.equal(g.runner.tags, pay)
    assert.equal(g.corp.credits, pay ? 0 : 2)
  }
})

test('Only identical remaining reactions can share an Overseer decline', () => {
  const g = board(), matrix = live(g, 'overseer_matrix', 'hq')
  const security = scored(g, 'ar_enhanced_security')
  let offer = 0
  exercise(g.trashMany(Array.from({ length: 3 }, () => add(g, 'ice_wall')), 'runner'), d => {
    if (d.focus !== matrix) return pick(d, offer ? security : matrix)
    const skip = d.options.findIndex(o => o.mode === 'skip-trashes')
    if (++offer === 1) {
      assert.equal(skip, -1)
      return pick(d, 'No')
    }
    assert.equal(g.runner.tags, 1)
    return skip
  })
  assert.equal(offer, 2)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 30)
})

test('Decoy can avoid one paid tag before the Corp decides whether to buy another', () => {
  const g = board(), decoy = install(g, 'decoy')
  live(g, 'overseer_matrix', 'hq')
  exercise(g.trashMany(Array.from({ length: 4 }, () => add(g, 'hedge_fund')), 'runner'), d =>
    d.side === 'corp' && g.runner.tags ? d.options.findIndex(o => o.mode === 'skip-trashes') : yes(d))
  assert.equal(decoy.zone, 'discard')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 28)
})

test('Trashing Nanoetching Matrix can fund Overseer Matrix after the same Singularity empties their root', () => {
  const g = board(), matrix = live(g, 'overseer_matrix')
  const income = live(g, 'nanoetching_matrix', matrix.server)
  const event = add(g, 'singularity')
  g.corp.credits = 0
  exercise(g.play(event), d => d.side === 'corp' ? yes(d) : pass(d))
  assert.equal(income.zone, 'discard')
  assert.equal(matrix.zone, 'discard')
  assert.equal(g.runner.tags, 2)
  assert.equal(g.corp.credits, 0)
})

test('Manual timing and earlier pools retain individual declines, including between paid tags', () => {
  for (const manual of [false, true]) {
    const g = board(), matrix = live(g, 'overseer_matrix', 'hq')
    if (manual) g.manualWindows.corp = true
    else Object.assign(g, { cardPoolVersion: 5 })
    let offers = 0
    exercise(g.trashMany(Array.from({ length: 3 }, () => add(g, 'ice_wall')), 'runner'), d => {
      assert.ok(d.options.every(o => o.mode !== 'skip-trashes'))
      if (d.focus !== matrix) return 0
      return ++offers === 2 ? pick(d, 'No') : yes(d)
    })
    assert.equal(offers, 3)
    assert.equal(g.runner.tags, 2)
    assert.equal(g.corp.credits, 28)
  }
})

test('Wanton Destruction forces the Corp to trash HQ cards and cannot trigger Overseer Matrix', () => {
  const g = board(), matrix = live(g, 'overseer_matrix', 'hq')
  for (let i = 0; i < 3; i++) add(g, 'ice_wall')
  exercise(g.play(add(g, 'wanton_destruction')), d => {
    assert.notEqual(d.focus, matrix)
    return d.options.some(o => o.label === '3 clicks') ? pick(d, '3 clicks') : pass(d)
  })
  assert.equal(g.corp.hand.length, 0)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.credits, 30)
})

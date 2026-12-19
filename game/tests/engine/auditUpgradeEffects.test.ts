import test from 'node:test'
import assert from 'node:assert/strict'
import { add, board, exercise, install, live, pass, run, use, yes } from '../rulings/legacyBoardHelpers.ts'

test('Self-Destruct counts only cards it trashes, excluding its cost and protected ice', () => {
  const g = board()
  const bomb = live(g, 'self_destruct')
  const safe = live(g, 'architect', bomb.server)
  const wall = live(g, 'ice_wall', bomb.server)
  run(g).server = bomb.server!
  let traced = false
  use(g, bomb, d => {
    if (!d.traceBid) return pass(d)
    assert.equal(d.traceBid.base, 1)
    traced = true
    return d.side === 'runner' ? 1 : 0
  })
  assert.ok(traced)
  assert.equal(bomb.zone, 'discard')
  assert.equal(wall.zone, 'discard')
  assert.equal(safe.zone, 'installed')
  assert.equal(g.runner.credits, 29)
})

for (const id of [
  'ganked', 'increased_drop_rates', 'mavirus', 'cyberdex_virus_suite',
  'disposable_hq', 'forced_connection', 'intake', 'product_placement', 'tempus',
  'award_bait', 'explode_a_palooza', 'fetal_ai', 'quantum_predictive_model', 'tgtbt', 'the_future_perfect',
  'breaker_bay_grid',
]) {
  test('R&D discloses ' + id + ' to the Corp only when the reveal is mandatory', () => {
    const g = board()
    for (let n = 0; n < 3; ++n) add(g, 'sure_gamble')
    const top = add(g, id, 'deck')
    exercise(g.makeRun('rd'), pass)
    const saw = (side: 'corp' | 'runner') => g.project(side).log.some(line => line.includes('Access ' + top.card.title))
    assert.ok(saw('runner'))
    assert.equal(saw('corp'), id !== 'breaker_bay_grid')
  })
}

test('Will-o’-the-Wisp can deny a Friday Chip counter even without a used breaker', () => {
  for (const selfTrash of [true, false]) {
    const g = board(), wisp = live(g, 'will_o_the_wisp', 'rd')
    const chip = install(g, 'friday_chip')
    const unused = install(g, 'corroder')
    exercise(g.makeRun('rd'), d => {
      if (d.focus === wisp && d.side === 'corp') return selfTrash ? yes(d) : pass(d)
      if (d.focus === chip) return yes(d)
      const trash = d.options.findIndex(o => o.access === 'trash')
      return trash >= 0 ? trash : pass(d)
    })
    assert.equal(wisp.zone, 'discard')
    assert.equal(unused.zone, 'installed')
    assert.equal(chip.counters.virus || 0, selfTrash ? 0 : 1)
  }
})

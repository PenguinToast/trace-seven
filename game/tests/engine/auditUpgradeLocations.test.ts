import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { add, board, exercise, live, pass, run, install, yes, pick, scored } from '../rulings/legacyBoardHelpers.ts'
import { basics } from '../../engine/actions.ts'
import { canRez } from '../../engine/rez.ts'
import { runCosts } from '../../engine/run.ts'
import { needsAccessCredits } from '../../engine/cards/shared/accessTiming.ts'

for (const c of Object.values(cards)) {
  if (c.type !== 'upgrade' || !/Limit 1 region per server/i.test(c.text)) continue
  test(c.title + ' replaces the old region in the same root and leaves other upgrades intact', () => {
    const g = board(), next = add(g, c.id)
    const root = g.installServers(next)[0].id
    const old = install(g, 'crisium_grid', root)
    const other = install(g, 'red_herrings', old.server)
    exercise(g.install(next, old.server), pass)
    assert.equal(next.zone, 'installed')
    assert.equal(old.zone, 'discard')
    assert.equal(other.zone, 'installed')
  })
}

test('An upgrade install offers the right central roots and both existing and new remotes', () => {
  const g = board()
  const remote = install(g, 'pad_campaign', 'new')
  for (const [id, servers] of Object.entries({
    bio_vault: ['new', remote.server],
    off_the_grid: ['new', remote.server],
    self_destruct: ['new', remote.server],
    mwanza_city_grid: ['hq', 'rd'],
    panic_button: ['hq'],
    crisium_grid: ['hq', 'rd', 'archives', 'new', remote.server],
  })) {
    assert.deepEqual(new Set(g.installServers(add(g, id)).map(s => s.id)), new Set(servers), id)
  }
})

test('Bernice Mai tags only on a successful trace at her server', () => {
  const g = board(), p = live(g, 'bernice_mai', 'hq')
  exercise(g.makeRun('rd'), pass)
  assert.equal(g.runner.tags, 0)
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.tags, 1)
  assert.equal(p.zone, 'installed')
})

test('Forced Connection traces with base three on R&D access, but not in Archives', () => {
  const g = board(), p = add(g, 'forced_connection', 'deck')
  exercise(g.makeRun('rd'), d => {
    if (d.traceBid) assert.equal(d.traceBid.base, 3)
    return pass(d)
  })
  assert.equal(g.runner.tags, 2)
  g.move(p, 'discard')
  exercise(g.makeRun('archives'), d => {
    assert.ok(!d.traceBid)
    return pass(d)
  })
  assert.equal(g.runner.tags, 2)
})

test('Successful runs elsewhere deplete Embolus, one power counter at a time', () => {
  const g = board(), p = live(g, 'embolus', 'hq')
  p.counters.power = 2
  for (let n = 1; n >= 0; n--) {
    exercise(g.makeRun('rd'), pass)
    assert.equal(p.counters.power || 0, n)
  }
})

test('Even an unrezzed Defense Construct can take a normal advancement', () => {
  const g = board(), p = install(g, 'defense_construct', 'archives')
  g.active = 'corp'
  const advance = basics(g, 'corp', []).find(o => o.card === p.uid && o.kind === 'advance')
  assert.ok(advance?.exec)
  exercise(advance.exec())
  assert.equal(p.counters.advancement, 1)
  assert.equal(g.corp.credits, 29)
})

test('Hired Help prohibits a run without an agenda until the first success on HQ', () => {
  const g = board(), p = live(g, 'hired_help', 'rd')
  assert.equal(runCosts(g, 'rd').blocker, p)
  assert.ok(!runCosts(g, 'hq').restriction)
  exercise(g.makeRun('hq'), pass)
  assert.ok(!runCosts(g, 'rd').restriction)
  assert.ok(!runCosts(g, 'rd').agenda)
})

test('Ruhr Valley adds exactly one click even to a run created by a card effect', () => {
  const g = board()
  live(g, 'ruhr_valley', 'rd')
  assert.equal(runCosts(g, 'rd').clicks, 1)
  assert.equal(runCosts(g, 'hq').clicks, 0)
  exercise(g.play(add(g, 'the_makers_eye')), yes)
  assert.ok(g.flags['success:rd'])
  assert.equal(g.runner.clicks, 3)
})

test('Oberth Protocol cannot be rezzed normally until the Corp can forfeit an agenda', () => {
  const g = board(), p = install(g, 'oberth_protocol', 'hq')
  assert.ok(!canRez(g, p))
  const lost = scored(g, 'hostile_takeover'), keep = scored(g, 'project_beale')
  assert.ok(canRez(g, p))
  exercise(g.rez(p), d => pick(d, lost))
  assert.ok(p.rezzed)
  assert.deepEqual(g.corp.scored, [keep])
})

test('Old Hollywood Grid still blocks theft after being trashed until the run ends', () => {
  const g = board(), grid = live(g, 'old_hollywood_grid', 'rd')
  const p = add(g, 'hostile_takeover', 'deck')
  exercise(g.makeRun('rd'), d => {
    const first = d.options.findIndex(o => o.card === grid.uid || o.access === 'trash')
    return first >= 0 ? first : pass(d)
  })
  assert.equal(grid.zone, 'discard')
  assert.equal(p.zone, 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.ok(g.runner.scored.includes(p))
})

test('Overseer Matrix tags for trashing itself and a later card in the same breach', () => {
  const g = board(), matrix = live(g, 'overseer_matrix', 'rd')
  const p = add(g, 'pad_campaign', 'deck')
  exercise(g.makeRun('rd'), d => {
    const first = d.options.findIndex(o => o.card === matrix.uid || o.access === 'trash')
    return first >= 0 ? first : d.side === 'corp' ? yes(d) : pass(d)
  })
  assert.equal(matrix.zone, 'discard')
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 2)
  assert.equal(g.corp.credits, 28)
})

test('Credit abilities stay available when the approach cost would leave too little to trash the upgrade', () => {
  for (const id of ['manegarm_skunkworks', 'cayambe_grid']) {
    const g = board(), root = live(g, id)
    live(g, 'ice_wall', root.server).counters.advancement = 3
    const r = run(g)
    r.server = root.server!
    g.runner.clicks = 0
    g.runner.credits = root.card.trash! + (id === 'cayambe_grid' ? 2 : 5)
    assert.equal(needsAccessCredits(g), false)
    g.runner.credits--
    assert.equal(needsAccessCredits(g), true)
  }
})
